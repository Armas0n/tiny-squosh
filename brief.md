# You are building a production-ready software product named “TinySquosh”, a deliberately focused alternative to TinyPNG Pro and Squoosh. We need to use Squoosh open-source compression algorithms and add tinyPNG-like batch processing.

**PRODUCT BRIEF**
Primary user: a designer compressing batches of web images.
Primary outcome: compress common image formats locally and make the savings obvious.
Product principle: optimize the exact workflow below instead of copying the full breadth of TinyPNG Pro. A first-time user should understand what to do from the interface itself, without a tour or documentation.

**END-TO-END USER JOURNEYS**
Implement all of these flows through the real interface and persistent data layer:

1. The user drops a mixed batch of images, watches each file validate and compress locally, then compares original and result sizes.
2. The user selects one image, adjusts output format and quality, examines a split preview, and applies those settings to selected files.
3. The user downloads one optimized image or a ZIP with predictable names, while unsupported and failed files remain clearly identified.
4. User asks their agent to compress images via MCP server tools we will provide via our app.

**SCREENS AND INFORMATION ARCHITECTURE**

Build these as coherent responsive views. Each screen must specify its primary action, secondary actions, visible status, validation feedback, empty state, loading or pending state, success confirmation, and recoverable failure state.

1. Workspace: prominent drop zone, file picker, privacy statement, batch list, overall bytes saved, clear-all, and download-all controls.
2. Image row: thumbnail, source and output format, dimensions, original bytes, result bytes, savings percentage, state, and remove action.
3. Inspector: zoomable before-and-after split view, format, quality, resize controls, metadata policy, and live recompression indicator.
4. Completion state: summary by success and failure, ZIP size, filenames, and a reminder that refreshing discards all local work.

**CORE CAPABILITIES**

1. drag-and-drop or file picker for multiple images
2. quality controls with sensible per-format defaults
3. before and after dimensions, bytes, and percentage saved
4. side-by-side preview for the selected image
5. download one file or all results as a ZIP

DETAILED BEHAVIOR AND BUSINESS RULES
Treat these as server-enforced product requirements, not interface suggestions:

1. Process files entirely on user's hardware/PC.
2. Preserve aspect ratio by default, prevent accidental upscaling, enforce pixel and memory limits.
3. Never replace the original file in place; produce a deterministic suffix and resolve duplicate output names inside ZIP downloads.
4. Run a bounded number of compression jobs concurrently so a large batch keeps the interface responsive and can be canceled.

DATA MODEL AND LIFECYCLE
Design a small relational schema centered on local ProcessingJob and ImageResult objects only. Before implementing it, document:

1. Each table’s purpose, primary key, ownership or tenant boundary, timestamps, status fields, and important attributes.
2. Foreign keys, uniqueness constraints, check constraints, indexes needed by the named screens, and transaction boundaries for multi-record changes.
3. The allowed lifecycle or state transitions, who may trigger each transition, which transitions are terminal or reversible, and what audit history must remain immutable.
4. Archive, retention, and deletion behavior, including what happens to dependent records and external files.
5. Idempotency strategy for submissions, jobs, imports, notifications, webhooks, or retries where applicable.
   Use migrations rather than ad-hoc schema creation. Store time instants consistently and retain named timezone context whenever local schedules or dates matter. Never rely on a counter, disabled button, or client-side check to preserve a business invariant.

INTERACTION AND VISUAL DIRECTION
The product should feel fast, calm, focused, and credible rather than like a generic admin template. Use a clear visual hierarchy, restrained color, readable typography, generous hit targets, and consistent placement for primary actions.

Support keyboard navigation, visible focus, semantic landmarks, explicit labels, useful page titles, reduced-motion preferences, and screen-reader announcements for asynchronous results. Never use color alone to communicate state. Destructive actions require clear scope and confirmation; safe repeated actions should be idempotent.

TECHNICAL DIRECTION
Build this version with latest Tauri release. We need to support mac OS/windows/linux and provide installers for all three platforms. Use any language/frameworks you would like to achieve our task.

SECURITY AND PRIVACY
Process images locally so originals never leave the device.

ACCEPTANCE SCENARIOS
Automate these app-specific scenarios at the most appropriate level:

1. A valid JPEG batch finishes without network requests and download-all returns a ZIP containing one result for each successful source.
2. An oversized or unsupported image fails independently with a clear reason while the rest of the batch continues processing.
3. Changing quality updates the selected preview and byte estimate, but does not affect other files until apply-to-selected is confirmed.

TESTING
Add focused unit tests for state transitions, authorization predicates, normalization, date or money calculations, and other risky domain rules. Add integration tests for persistence constraints and each external adapter’s success, timeout, retry, and rejection paths. Add at least one browser-level test for every end-to-end journey above, including one small-screen viewport. Tests must use isolated data and run through a documented single command.

DELIVERABLES
Ship the working application, migrations, representative seed data, tests, and a concise README. The README must cover prerequisites, local setup, environment variables, migrations, seed and test commands, deployment, integration setup, backup and restore, security decisions, and known limitations. Seed data should exercise the happy path plus at least one empty, failed, overdue, expired, archived, or permission-restricted state relevant to the product.

DEFINITION OF DONE
The app is complete when a fresh developer can follow the README, create and migrate the database, run the app, complete every named journey using real persisted data, refresh without losing state, recover from common failures, and use the core interface on desktop. All acceptance scenarios pass, permission boundaries are covered by tests, and no core screen is left as a placeholder.

NON-GOALS
Do not add accounts, auth, cloud storage, billing, or an image CDN.
