# Local security and privacy

The app has no accounts, cloud upload, telemetry, remote fonts or image URL import.
Originals and outputs can contain sensitive content. They stay in OS-user-owned
application storage until explicitly removed. Disk encryption is provided by the
OS, not by TinySquosh. Backups are copies under your own control and must also be
deleted when erasing sensitive work.

Trust boundaries are desktop IPC, local browser-harness HTTP, MCP, filesystem
paths, encoded image bytes, and the SQLite state machine. All invariants live in
Rust and SQL constraints, not just disabled controls.

- Private data directories are created with mode 0700 on Unix; private files use
  mode 0600. A workspace lock prevents competing processes from recovering it.
- Native IPC belongs to the main window. Only image assets in the private data
  directory are exposed through Tauri's asset scope. No general filesystem or
  shell plugin is exposed to the frontend. Native save uses create-new semantics.
- The desktop does not expose the browser harness. The harness binds to loopback,
  validates Host and Origin, requires an HttpOnly SameSite=Strict session cookie
  on every API, and applies CSP/nosniff/frame/referrer headers.
- MCP binds only to 127.0.0.1, validates Host, rejects any browser Origin, and
  compares its 256-bit bearer token in constant time. No wildcard CORS exists.
  The token is generated locally, stored privately, and shown only in Settings.
- MCP path grants start empty. Grants store canonical folder paths. Replacing a
  granted root with a symlink does not grant the new target. Before any bytes are
  read, authorization also checks the **opened file handle's** actual path (macOS
  F_GETPATH, Linux /proc/self/fd, Windows GetFinalPathNameByHandleW). A renamed or
  replaced path cannot redirect a prevalidated open outside the grant.
- Imports and decoders enforce byte/pixel/dimension limits. Batch metadata is
  checked before allocating source buffers. Imports have admission control; MCP
  handles at most two simultaneous requests and enforces a 48 MiB JSON body cap.
- A shared two-slot semaphore covers native workers and previews. The blocking
  encoder owns its slot, including when an HTTP request is cancelled. Revision
  predicates prevent cancelled or superseded work from publishing.
- File deletion retains database ownership until filesystem removal succeeds.
  It erases managed originals, outputs, previews and prepared export copies.
  Previously saved user-owned files are not touched.
- ZIPs are created, never extracted. Names remove path separators and control
  characters, handle Windows reserved names, and resolve Unicode-normalization
  and full case-fold collisions. SQL statements use bound parameters.

## Dependency audit, 2026-11-29

`bun audit` reported zero vulnerabilities across 164 packages. `cargo audit`
reported zero vulnerability errors after updates to cookie, rmcp and url.
Six upstream warnings remain in the locked dependency graph. RustSec lists
chrono (RUSTSEC-2026-0543), proc-macro-error (RUSTSEC-2024-0370), zbus_names
(RUSTSEC-2026-0371), zvariant (RUSTSEC-2026-0370) and zvariant_derive
(RUSTSEC-2026-0372) as unmaintained. The sixth concerns glib's VariantStrIter
(RUSTSEC-2024-0429). TinySquosh does not use that iterator API. No advisory is
suppressed. Recheck upstream dependencies for each release.

## Threat-model limit

The token is a capability for the same local OS user, not an account or a network
identity system. Processes already able to read that user's private memory/data
can obtain it. Do not publish the listener through a tunnel or reverse proxy.
Local permission changes and disk exhaustion are surfaced as recoverable errors.
