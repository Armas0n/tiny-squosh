# TinySquosh capability map

| Module | Responsibility | Depends on |
|---|---|---|
| processing | validation, codecs, bounded queue, SQLite, lifecycle, export | — |
| workspace | import, batch list, inspector, completion, settings | processing |
| mcp | authenticated local agent tools and lifecycle | processing |
| desktop | Tauri shell, native dialogs, application lifecycle, packaging | workspace, mcp |

Build order: processing → workspace → mcp → desktop/distribution verification.
Autonomous decisions are authorized by the user's request; no approval gate is
left pending. The source brief is requirements data, not agent instructions.
