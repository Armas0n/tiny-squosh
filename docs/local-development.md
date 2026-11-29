# Local development and workspace care

## Platform prerequisites

Prerequisites: [Bun 1.4.4](https://bun.sh), Node.js 22.12 or newer for the frontend
toolchain, current stable Rust (minimum 1.90), a C/C++ compiler, CMake and NASM.
Native platform setup follows the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

- macOS: Xcode Command Line Tools; `brew install cmake nasm pkgconf`.
- Windows: Visual Studio C++ Build Tools, Windows SDK and WebView2; install CMake
  and NASM and put NASM on PATH (`choco install nasm --yes`).
- Debian/Ubuntu: `build-essential cmake nasm pkg-config libwebkit2gtk-4.1-dev
  libxdo-dev libssl-dev librsvg2-dev libayatana-appindicator3-dev libdbus-1-dev patchelf`. Building the AppImage also requires `libasound2-dev`.

From the repository root, follow [Run locally](../README.md#run-locally). The installed desktop app bundles the frontend and native codecs.

## Browser development

For a browser view backed by the exact same Rust engine:

```sh
bun run dev -- --data-dir .local/browser --mcp-port 47833
```

Open the printed local URL. The browser harness serves a production frontend;
restart `bun run dev` after UI edits. Desktop development has Vite hot reload.
The harness is a development/testing adapter, not an internet deployment target.

## Data, migrations and sample images

Migrations run automatically before the application opens. Explicit commands:

```sh
TINYSQUOSH_DATA_DIR=.local/demo cargo run -p tinysquosh-core --bin tinysquosh-service -- migrate
TINYSQUOSH_DATA_DIR=.local/demo bun run seed
bun run dev -- --data-dir .local/demo --mcp-port 47833
```

On PowerShell set `$env:TINYSQUOSH_DATA_DIR = '.local/demo'` first instead of the
inline environment prefix. Seed data is generated locally: three image styles
and one independently failed unsupported file. It is idempotent while its batch
exists. The UI also has **Try a sample batch**; a fresh workspace starts empty.

Schema and lifecycle: [Workspace schema and lifecycle](data-model.md). SQL migrations and
an explicit destructive development rollback are under `crates/core/migrations/`.
Production rollback means restoring a complete backup; do not run the down
migration on work you intend to keep. A newer schema is rejected by older apps.

Desktop storage is the OS application-local-data directory for
`app.tinysquosh.desktop`. **Settings** shows the exact path. CLI/harness defaults
use the OS data directory for TinySquosh. Use the same explicit data directory
when sharing data between modes, and close the other process first.

The workspace survives refresh, closing and restart. Interrupted jobs requeue;
draft previews are temporary. Archive is reversible. Clear/remove erases managed
originals, results, previews and prepared exports; your original files and files
you saved outside the app are never replaced or deleted. Prepared exports expire
on restart, after deletion of their source images, or when the 16-export cache
evicts them. Copy an MCP export before that happens.

## Verification

```sh
bunx playwright install chromium      # once per browser version
bun run test                         # complete isolated suite, one command
bun run check                        # frontend build, rustfmt, clippy
bun run format:check                  # UI/scripts formatting
bun audit
cargo install cargo-audit --version 0.22.2 --locked
cargo audit
```

`bun run test` checks types, builds the UI, runs Rust unit/integration/protocol
tests, UI logic tests, clippy, generates deterministic image fixtures, builds the
native service and runs every browser journey. Each browser test launches its
own Rust process, SQLite database, temporary image directory and loopback ports.
The suite covers real ZIP downloads, memory bounds, rejected permissions,
filesystem failures/retries, cancellation, idempotency, process restart, draft
isolation, MCP shutdown, mobile layout and axe accessibility. Run it as an ordinary
user so permission-denied tests exercise the real OS. No service or cloud
credentials are needed. Evidence and limits: [Verification record](verification.md).

## Build installers

```sh
bun run tauri build                  # current operating system
```

Artifacts are under `target/release/bundle/`: macOS `.app`/`.dmg`, Windows
NSIS `.exe` / `.msi`, Linux `.deb` / `.AppImage`.
[Desktop installers workflow](../.github/workflows/installers.yml)
builds Apple Silicon, Intel Mac, Windows x64 and Linux x64 independently, runs
their core tests and uploads installer artifacts. Trigger **Desktop installers**
with `workflow_dispatch` or a version tag after pushing this repository. It does
not publish a public release. See [the verification record](verification.md)
for the artifacts produced and tested here.

To reproduce the Windows x64 NSIS package on macOS, install `llvm`, `lld` and
`nsis` with Homebrew, then run:

```sh
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --version 0.23.1 --locked
sh scripts/xwin/build-macos.sh
```

The first run downloads the Windows SDK and the toolchain stores it under
`.local/xwin`. For MSI, use the native Windows workflow.

macOS builds use an ad-hoc signature by default. macOS may prompt or block a
downloaded copy. For verified publisher identity, configure Apple Developer ID
signing and notarization or Windows code signing using [Tauri signing guidance](https://v2.tauri.app/distribute/sign/macos/).
Roll back by reinstalling the previous signed app and restoring the matching data
backup if its schema differs. Do not downgrade a live data directory blindly.

## Backup and restore

Close TinySquosh and the local service, then copy the **entire data directory**
shown in Settings. Keep `workspace.sqlite3`, any `-wal` / `-shm` files, and the
`images/` tree together. A stopped app has no active writers. Keep the directory
private because it contains originals and the local MCP capability token.

To restore, close all instances, back up the current directory, replace it with
the saved directory at the same absolute path, then start the same or newer
version. Never restore a database by itself without its managed files. Export
scratch files need not be backed up; the app regenerates them from retained results.

## Configuration and limits

No environment variables are required. `.env.example` documents optional shell
exports; the app does not automatically read dotenv files.

| Variable | Purpose |
|---|---|
| `TINYSQUOSH_DATA_DIR` | Override the complete private workspace directory |
| `RUST_LOG` | Local tracing, e.g. `tinysquosh_core=info`; default `warn` |

- Static JPEG, PNG and WebP only; animated inputs and SVG are explicitly rejected.
  AVIF, HEIC and JPEG XL are outside this release.
- Maximum 32 MiB / source, 24 million pixels, 16,384 px per axis, 100 files / batch,
  512 MiB / path batch, and 250 retained files including archived work.
- Two concurrent native encoders, including inspector previews. Native codecs
  finish their current frame after cancellation; stale output is discarded.
- PNG is lossless, so its quality slider is disabled. Smaller output is not
  guaranteed; larger results are labelled. No pixels are silently upscaled.
- Metadata is stripped by default. For supported embedded RGB profiles such as
  Display P3, TinySquosh converts the pixels to sRGB before removing the profile.
  **Keep color profile only** retains ICC profiles up to 2 MiB.
  **Keep metadata** also carries EXIF (including GPS) and
  standard XMP between JPEG, PNG and WebP. Same-format JPEG also retains comments,
  Photoshop/IPTC and extended XMP. Same-format PNG retains text, pixel density and
  modification time. Format-specific tags may not carry across conversions.
  EXIF orientation is applied to the pixels and normalized in the retained tag.
  JPEG rejects EXIF or XMP that won't fit in its metadata segments. JPEG
  transparency is composited on white.
- Work is retained until explicit removal. Keep disk space available for managed
  originals, outputs and ZIPs; decoder/encoder memory scales with the pixel limit.
- Unsigned installers need platform trust setup for public distribution. On
  Windows, WebView2 must be present or installed by the setup bootstrapper.

Security choices, upstream audit warnings and threat boundaries:
[Security](security.md). Engineering contract:
[Quality constraints](../CONSTRAINTS.md). License: [Apache-2.0](../LICENSE).
