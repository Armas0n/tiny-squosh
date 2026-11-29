# Implementation tasks

- [x] 1. Rules and codec proof (core manifest, domain, codec, tests).
  Acceptance: real JPEG/PNG/WebP, bounds, orientation and safe names.
  Verify: focused Rust tests; native compilation. Depends: none.
- [x] 2. Persistent processing slice (migration, database, engine, integration tests).
  Acceptance: idempotent imports, bounded workers, independent failures, recovery.
  Verify: isolated SQLite/filesystem tests. Depends: 1.
- [x] 3. Export/lifecycle slice (engine, export, tests).
  Acceptance: deterministic ZIP, cancel/retry/apply/delete/archive invariants.
  Verify: archive contents and transaction/concurrency tests. Depends: 2.
- [x] Checkpoint: processing engine passes tests with real codecs.
- [x] 4. Workspace slice (typed bridge, list, workspace, stylesheet).
  Acceptance: real uploads, status, savings, recoverable errors and downloads.
  Verify: real backend browser journey. Depends: 3.
- [x] 5. Inspector slice (preview, inspector, confirmation, browser tests).
  Acceptance: split/zoom and drafts, selected apply, resize/metadata.
  Verify: other files unchanged until confirmation. Depends: 4.
- [x] 6. MCP slice (protocol, listener, settings, integration tests).
  Acceptance: usable agent tools, auth/grants, enabled-at-start and toggle.
  Verify: official client, rejection/retry/lifecycle tests. Depends: 3.
- [x] Checkpoint: every journey works through real persisted data.
- [x] 7. Desktop integration (Tauri shell, config, dialogs, icons).
  Acceptance: native import/drop/save and managed MCP lifecycle.
  Verify: native app launch and release build. Depends: 4, 5, 6.
- [x] 8. Finish (CI workflows, README, seeds, verification).
  Acceptance: one-command tests, responsive/a11y, installers configured for 3 OSes.
  Verify: complete suite, clippy/typecheck, browser/runtime review, macOS bundle.
- [x] Checkpoint: final review and [documented evidence](../docs/verification.md); no placeholder core flow.
