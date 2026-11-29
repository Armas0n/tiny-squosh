# Quality constraints

Established 2026-11-04 for the authorized unattended implementation. No interview
is needed: use the skill's floor plus the measurable requirements in the brief.

- No suppression comments, skipped tests, empty error handlers, placeholder core
  screens, committed credentials, or relaxed checks to obtain a passing build.
- Originals never leave this computer or get replaced. No telemetry, remote
  fonts, CDN assets, external image URLs, accounts, or cloud integration.
- Rust owns validation, state transitions, filenames, resource limits, and writes.
- At most two image encoders run concurrently, including inspector previews.
- Per source: 32 MiB compressed, 24 million pixels, 16,384 pixels on either axis.
  At most 100 files per submission and 250 retained files per workspace.
- Settings updates and cancellations invalidate results from older revisions.
- MCP binds to 127.0.0.1, requires a private token, validates Origin/Host, and
  cannot read paths outside explicitly approved folders or overwrite originals.

| Dimension | Gate | Command |
|---|---|---|
| TypeScript | zero type errors | `bun run typecheck` |
| Rust formatting | no drift | `cargo fmt --all -- --check` |
| Rust quality | zero warnings | `cargo clippy --workspace --all-targets -- -D warnings` |
| Domain/persistence/MCP | all isolated tests pass | `cargo test -p tinysquosh-core` |
| User journeys | all real-backend browser tests pass | `bun run test:e2e` |
| Accessibility | zero serious/critical axe violations | included in `test:e2e` |
| Offline | no non-loopback image-processing traffic | included in `test:e2e` |
| Distribution | native build succeeds | `bun run tauri build` |

Bundle size and codec timings are recorded as measurements, not invented speed
claims. Installers for other operating systems are built on their native CI
runners; do not claim they were executed locally on macOS.
