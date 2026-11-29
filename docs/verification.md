# TinySquosh 0.1.0 verification

Verified on 2026-11-04 with Bun 1.4.4, Rust 1.99.1, and Tauri 2.12.4.

| Check | Evidence |
|---|---|
| `bun run test` | 37 Rust tests on macOS, 2 Bun tests, 6 Playwright journeys against real Rust processes and isolated SQLite workspaces. Includes type checking, the production frontend build, rustfmt and clippy with warnings denied. |
| `cargo test --locked -p tinysquosh-core` | 38 Rust tests on Debian 12 x86-64 in OrbStack, run as an ordinary user. Includes the additional Linux file-handle regression. |
| JPEG batch and export | No non-loopback image-processing requests. ZIP has exactly one portable filename per successful source. Oversized and unsupported files fail independently. |
| Inspector and persistence | Split and zoom, draft size estimates, resize and confirmation scope; refresh and a real backend restart retain applied work; archive is reversible. |
| MCP | Official SDK tests, browser journey through the agent API, token/Host/Origin checks, path grants, retries, wait timeout, cancellation and listener shutdown from Settings. |
| Responsive and accessible | Checked 320, 768, 1024 and 1440 px widths; zero serious or critical axe findings on the tested screens. |
| Audits and CI | `bun run check`, `bun run format:check`, `actionlint` and `bun audit` passed. `cargo audit` found no vulnerability errors and [five recorded upstream warnings](security.md). |

On Apple Silicon macOS, `bun run tauri dev` opened the desktop app and started
the MCP listener. In the release app, the built-in sample produced three results
and one readable failure. Importing through the native file dialog compressed a
1200×800 JPEG from 50,227 to 10,791 bytes. A native save created a valid JPEG;
quitting released the MCP port. `hdiutil verify` passed on the final DMG.

| Installer | Verification |
|---|---|
| macOS Apple Silicon `.dmg` | Native release and file import/save smoke test; DMG checksum verified. |
| macOS Intel `.dmg` | x86_64 Mach-O; DMG checksum verified; launch, database creation and MCP startup through Rosetta. No physical Intel Mac tested. |
| Windows x64 NSIS `.exe` | Cross-built using the MSVC target. The installer archive passed `7zz t`; its extracted application is an x86-64 PE and includes the expected notices. Installation and WebView2 startup on Windows have not been exercised here. |
| Linux x64 `.deb` | Built on Debian 12. `dpkg` installed it and `xwininfo` found the desktop window under Xvfb. It created the SQLite workspace, rejected an unauthorized MCP request and released the port on exit. |
| Linux x64 `.AppImage` | Built on Debian 12. Opened a desktop window under Xvfb with `APPIMAGE_EXTRACT_AND_RUN=1`, created the SQLite workspace and started the authenticated MCP listener. |

Installer copies and `SHA256SUMS.txt` are in the workspace's ignored
`.local/installers/` directory. The local packages are development distributions
without publisher signatures or Apple notarization. The native GitHub workflow
also defines the Windows MSI build; this workflow has not been run remotely.

`bun run benchmark` ran five batches of 20 synthetic 1200×800 JPEGs on an Apple
M5 Pro with two encoding slots. Elapsed times were 226, 227, 227, 228 and 229 ms
(median **227 ms**), from staging through SQLite, thumbnails and published
results. The JPEG sample and processor limit how far this result generalizes.
Chrome DevTools recorded 195 ms lab LCP and 0.00 CLS in one cold-cache,
unthrottled run of a populated workspace. This was the local browser harness,
not an installed-app startup or field measurement. The main Vite JS and CSS
bundles were 25.51 kB and 7.94 kB gzip, respectively.

On 2026-11-05, a Display P3 JPEG reproduced a color shift in WebP at quality 75
with metadata removal enabled. After converting its pixels to sRGB before
encoding, Chromium and WebKit decoded the draft preview and saved export to
identical pixels. The mean signed red-channel error against the color-managed
JPEG dropped from −2.47 to −0.78 in Chromium and from −2.41 to −0.71 in WebKit
on the 8-bit channel scale. A synthetic JPEG regression test covers metadata
removal, ICC retention and the thumbnail.

## Local performance measurements, 2026-11-29

On an Apple M5 Pro, passing decoded RGB8 pixels directly to MozJPEG reduced
median compression time for a generated 3000×2000 JPEG from **106.6 to 98.0 ms**.
The measurement includes decoding, thumbnail generation and output encoding. Six
alternating release runs per version used one warm-up and nine timed encodes
each. Both the exported JPEG and its WebP thumbnail matched byte for byte. Run
`bun run benchmark jpeg-6mp` to repeat the codec workload. The existing
20-image, 1200×800 end-to-end benchmark remained within its 228–230 ms range.

The local MCP service and the desktop workspace now load a page of job headers
and fetch its images in one indexed query. The main test workspace held 250
single-image jobs with every fifth job archived. The table reports the median
of 14 groups of 20 requests per release binary, after five warm-up requests per
endpoint per session. Both binaries read the same SQLite workspace over
loopback. Job order, image order, fields and pagination cursors matched across
versions.

| Request | Before | After |
|---|---:|---:|
| MCP `list_jobs`, first active job | 2.69 ms | 0.22 ms |
| MCP `list_jobs`, 50 active jobs at offset 50 | 2.85 ms | 0.55 ms |
| Full workspace, including archived jobs | 3.64 ms | 1.52 ms |

With the same 250 images split across three jobs of 100, 100 and 50, a full
workspace read stayed near 1.08 ms. Two earlier variants sorted joined image
rows in SQLite or sorted each group in Rust. The three-job control took
roughly 1.05–1.13 ms and 1.25 ms respectively in those trials. The final query
uses the existing unique index on `(job_id, ordinal)` for lookup and ordering.
The pagination regression test also checks that image records outside a page
are never decoded.

We also tried deferring offscreen row layout in a 250-image workspace. Restoring
the All filter took 40 → 24 ms in Chromium. In WebKit at 390 px width and 22 px
text, the estimated height of a mixed list fell from 34,816 to 24,370 px and
changed as rows appeared. We discarded this change to preserve scroll position.
