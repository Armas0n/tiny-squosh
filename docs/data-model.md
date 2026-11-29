# Local data model and lifecycle

Documented before the first migration. All records belong to the OS user and this
application data directory; there are no accounts or cross-user tenants. UUIDs
identify jobs and images. All instants are UTC Unix milliseconds. There are no
schedules or local-date calculations, so no named timezone column is needed.

## Tables

`processing_jobs`: one submitted batch. UUID primary key; unique submission key;
SHA-256 intent hash; desktop/MCP/seed origin; created/updated UTC timestamps;
queued/processing/completed/partial/failed/cancelled state; optional archived_at.
The request hash prevents reuse of an idempotency key for different content.

`image_results`: one original and its current applied encoding. UUID primary key;
job_id foreign key ON DELETE CASCADE; unique (job_id, ordinal); safe original name;
source type, width/height/bytes; managed original/thumbnail/output paths; output
format/width/height/bytes; settings JSON; revision; queued/processing/ready/failed/
cancelled state; readable error; attempts; created/updated timestamps. CHECKs guard
states, nonnegative bytes, positive dimensions/revisions and valid JSON. Worker
claims and completions use revision/status predicates in database transactions.

`audit_events`: append-only job/image transition facts, FK to owning job and image
with cascade on explicit deletion. UUID primary key, from/to state, reason,
revision and UTC instant. UPDATE is rejected by a trigger; deleting ownership is
the privacy erasure exception. No image bytes or external paths in audit records.

`app_settings`: singleton configuration (MCP enabled, port, private token, approved
roots). Stored only inside a private application directory. `schema_migrations`
tracks ordered embedded SQL migrations. These are infrastructure, not new domain
entities. No notifications/webhooks/import entities are needed.

## Indexes and transactions

Index jobs by archive state/created time, images by (status,created_at) for claiming
and (job_id,ordinal) for display, audit by (job_id,at). All foreign keys are on.
WAL and a busy timeout allow bounded readers with serialized short writes.

Submission first validates count/options and stages private source files; one
IMMEDIATE transaction inserts the job and all images, or replays the existing
matching submission. A failed transaction removes staged files. Apply, cancel,
retry, archive and delete affect their selected rows and parent status atomically.
Encoding occurs outside transactions. Publish uses atomic file rename followed
by a conditional status/revision update; a stale encode is discarded. Recovery
removes temporary/unreferenced artifacts and requeues interrupted processing.

## Allowed transitions

| From | To | Trigger |
|---|---|---|
| queued | processing | worker claim |
| queued / processing | cancelled | user or MCP cancellation |
| processing | ready / failed | current-revision worker completion |
| processing | queued | crash recovery |
| ready / failed / cancelled | queued | explicit retry or confirmed settings apply |

Ready, failed and cancelled are terminal for an attempt, reversible by explicit
retry. Revision increases on invalidation; an old attempt cannot commit. Parent
status is recomputed from children in the same transaction: processing/queued
while active; completed if all ready; partial if some ready; cancelled if all
cancelled; otherwise failed. Archive is a separate reversible flag, only allowed
for settled jobs. Append transition events for claims, outcomes, recovery, retry,
settings application and cancellation. Draft inspector previews are ephemeral and
never mutate applied records.

## Retention, archive and deletion

Work persists until explicit removal. Archive hides settled work without losing
it. Clear/remove confirmations delete only application-owned managed files and
their DB records. Originals outside the private directory are never modified.
Deleting a job cascades results/history. Browser refresh never clears data.
Preview scratch files belong to their image and are cleaned on deletion or startup.
Prepared exports are temporary application-owned copies invalidated on source
deletion, startup or cache eviction; explicit native saves are user-owned. If a
managed file cannot be erased, its database ownership is retained for retry.
Back up the complete data directory while the app is closed. Restore it at the
same absolute path with the app stopped because managed paths are absolute.

## Idempotency

Client generates one submission key per user intent and reuses it on transport
retry. UNIQUE(submission_key) atomically claims it; matching content/settings hash
returns the existing job; different content fails with a conflict. Keys live as
long as their job. UI safe repeats (cancel, remove, archive) are idempotent. Retry
does not duplicate an image. Worker publishes only a current revision. Local
exports use deterministic names and create-new semantics. No external webhook or
notification delivery exists, so there is no distributed retry boundary.
