# TinySquosh 0.1 specification

## Objective

A focused, local desktop image compressor for designers. Import a mixed batch,
see honest savings, inspect one image, apply chosen settings, and export safely.
Agents use the same processing engine through an MCP server that starts with the
app and can be disabled persistently in Settings.

## Stack and boundaries

- Rust stable, native MozJPEG / OxiPNG / libwebp, SQLite with versioned migrations.
- Latest stable Tauri 2 available when initialized; versions committed in locks.
- Bun, Vite, SolidJS, strict TypeScript, local CSS and system fonts.
- Supported static input/output: JPEG, PNG, WebP. Reject animation and unsupported
  types explicitly. No AVIF promise in this release: favor fast, proven codecs.
- No remote processing, accounts, billing, telemetry, plugins, or server hosting.
- Only local application-owned data is deletable. Native exports never overwrite.

## Resolved ambiguity

The brief's refresh-discard reminder conflicts with persistent journeys and its
definition of done. Persist work across refresh and restart. Explain this in
completion copy instead of showing a false discard warning.

## Commands and structure

`bun install`, `bun run dev`, `bun run tauri dev`, `bun run build`,
`bun run check`, `bun run test`, `bun run seed`, `bun run tauri build`.

`crates/core/`: domain, migrations, codecs, worker, HTTP/MCP, CLI, tests.
`src/`: accessible Solid interface and typed native/browser bridge.
`src-tauri/`: application shell, dialogs, managed lifecycle, packaging.
`tests/`: deterministic fixtures and real-backend Playwright journeys.
`docs/`: data model, security, protocol, references, verification evidence.

Use small modules, explicit Result errors, snake_case in Rust and camelCase over
IPC. Example boundary: `apply_settings(ids: &[String], settings: Settings)` must
validate the entire selection and commit the update in one transaction.

## Processing acceptance

- File picker and drag/drop submit multiple files with a stable idempotency key.
- Byte signatures determine formats; validate dimensions before allocating pixels.
- Independently persist unsupported/corrupt/oversized failure reasons.
- Default output retains input format; defaults JPEG 80, WebP 78, PNG lossless.
- Resize preserves aspect ratio by default and never silently upscales.
- Apply orientation. Strip EXIF/location metadata; optionally retain ICC profiles.
- Results use `name-optimized.ext`, with deterministic collision resolution.
- Failures, queued and cancelled sources are excluded from ZIP, with an explicit
  summary of included and excluded files. Larger outputs are labelled honestly.
- Two encoders maximum, including preview; queue cancellation is cooperative at
  codec boundaries and stale results can never overwrite newer settings.
- Persist immutable transition history until the user deletes its owning job.

## Workspace acceptance

- Calm warm-neutral interface, green primary action, clear hierarchy, focused
  batch list and a persistent inspector on wide screens.
- Drop zone: primary choose files; privacy, supported formats, limits, pending
  import, individual failure messages, keyboard access.
- List: thumbnails, names, format, dimensions, bytes, signed savings, text states,
  selection, inspect/remove/download; empty and recoverable error states.
- Inspector: original/result split slider, fit/100%/200% zoom, output format,
  quality, width/height, aspect lock, metadata, debounced live recompression.
- Draft settings affect only the inspector; confirm before applying to selection.
- Completion: success/failure/cancel counts, original/result totals, exact ZIP
  size and filenames when prepared, download confirmation, persistence reminder.
- Confirm destructive clear/remove operations with named scope. Cancel remains
  recoverable by retry. Archive hides a completed batch; restore returns it.
- Responsive at 320, 768, 1024, 1440; native dialog, focus, semantic landmarks,
  reduced motion, explicit field labels, polite asynchronous announcements.

## MCP acceptance

- Start with desktop when enabled (default on); stop listener on disable and
  restore that preference on next launch. Failure to bind is visible and retryable.
- Streamable HTTP at `http://127.0.0.1:47832/mcp` by default; configurable local
  port with visible actual address and private connection credentials.
- Tools: compress images, list/get jobs, cancel, recompress selected revisions,
  export a file or batch ZIP, read export chunks, and delete a terminal job. Return structured data
  and useful tool errors. Exports stay in app-owned storage and never overwrite.
- Folder access is denied until the user grants a canonical directory in
  Settings. Also accept inline base64 image data so clients need no path grant.
- UI and MCP share the database, limits, queue, idempotency and error semantics.
- Test initialization/discovery, success, rejected token/origin/path, retries,
  disabling, restart recovery, and timeout/cancellation where applicable.

## Verification

Rust unit tests for bounds, transitions, normalization, names and path predicates.
Real SQLite/filesystem integration tests for constraints, recovery, atomic edits,
idempotency, image codecs, ZIPs and protocol boundaries. Real native backend plus
Playwright for every user journey, mobile, accessibility, no external requests.
One `bun run test` runs the complete automated suite using isolated temporary data.

## Scope decisions

Autonomously choose dependencies, schema and build configuration. Always verify
and document changes. Never erase originals, read ungranted MCP paths, upload
images, publish releases, or claim unexecuted OS tests. No unanswered questions.
