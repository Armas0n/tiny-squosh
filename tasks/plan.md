# Implementation plan

The user authorized independent decisions and no questions. Specifications and
quality constraints are recorded before implementation. Work in verified slices.

1. Bootstrap reproducible Rust/Bun/Tauri tools; prove native codecs and rules.
2. Persist real batch submissions, run workers, export predictable results.
3. Ship the native/browser bridge and focused workspace interface.
4. Add isolated inspector preview, selected apply, resize and metadata behavior.
5. Expose authenticated MCP, explicit folder grants, persistent toggle/lifecycle.
6. Verify end-to-end journeys and constraints; harden failure and recovery paths.
7. Package native app, add cross-platform installer CI, write operating docs.

Risks: native codec builds (prove first); malformed image memory (header limits
before decode); stale preview/worker races (revisions and sequence guards); local
MCP file access (canonical grants); conflicting refresh copy (persist by design).

Tasks and live progress: `tasks/todo.md`. Verification evidence: `docs/verification.md`.
