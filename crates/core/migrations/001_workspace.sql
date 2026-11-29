CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);

CREATE TABLE processing_jobs (
    id TEXT PRIMARY KEY,
    submission_key TEXT NOT NULL UNIQUE CHECK(length(submission_key) BETWEEN 1 AND 160),
    request_hash TEXT NOT NULL,
    origin TEXT NOT NULL CHECK(origin IN ('desktop','mcp','seed','browser')),
    status TEXT NOT NULL CHECK(status IN ('queued','processing','completed','partial','failed','cancelled')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    archived_at INTEGER
);
CREATE INDEX jobs_workspace ON processing_jobs(archived_at, created_at DESC);

CREATE TABLE image_results (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES processing_jobs(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    original_name TEXT NOT NULL CHECK(length(original_name) BETWEEN 1 AND 160),
    source_path TEXT NOT NULL,
    source_bytes INTEGER NOT NULL CHECK(source_bytes >= 0),
    source_format TEXT CHECK(source_format IN ('jpeg','png','webp')),
    source_width INTEGER CHECK(source_width > 0 AND source_width <= 16384),
    source_height INTEGER CHECK(source_height > 0 AND source_height <= 16384),
    output_path TEXT,
    thumbnail_path TEXT,
    output_format TEXT CHECK(output_format IN ('jpeg','png','webp')),
    output_width INTEGER CHECK(output_width > 0 AND output_width <= 16384),
    output_height INTEGER CHECK(output_height > 0 AND output_height <= 16384),
    output_bytes INTEGER CHECK(output_bytes >= 0),
    status TEXT NOT NULL CHECK(status IN ('queued','processing','ready','failed','cancelled')),
    settings_json TEXT NOT NULL CHECK(json_valid(settings_json)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK(revision >= 1),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK(attempts >= 0),
    error TEXT,
    elapsed_ms INTEGER CHECK(elapsed_ms >= 0),
    last_reason TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(job_id, ordinal),
    CHECK(status != 'ready' OR (output_path IS NOT NULL AND output_bytes IS NOT NULL AND output_format IS NOT NULL)),
    CHECK(source_width IS NULL OR source_height IS NULL OR source_width * source_height <= 24000000),
    CHECK(output_width IS NULL OR output_height IS NULL OR output_width * output_height <= 24000000)
);
CREATE INDEX images_queue ON image_results(status, created_at, ordinal);

CREATE TABLE audit_events (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES processing_jobs(id) ON DELETE CASCADE,
    image_id TEXT NOT NULL REFERENCES image_results(id) ON DELETE CASCADE,
    from_state TEXT,
    to_state TEXT NOT NULL,
    revision INTEGER NOT NULL,
    reason TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX audit_job ON audit_events(job_id, at);

CREATE TRIGGER immutable_audit BEFORE UPDATE ON audit_events
BEGIN SELECT RAISE(ABORT, 'Audit events are immutable'); END;

CREATE TRIGGER valid_image_transition BEFORE UPDATE OF status ON image_results
WHEN NEW.status != OLD.status AND NOT (
    (OLD.status = 'queued' AND NEW.status IN ('processing','cancelled')) OR
    (OLD.status = 'processing' AND NEW.status IN ('ready','failed','cancelled','queued')) OR
    (OLD.status IN ('ready','failed','cancelled') AND NEW.status = 'queued')
)
BEGIN SELECT RAISE(ABORT, 'Invalid image lifecycle transition'); END;

CREATE TRIGGER audit_image_insert AFTER INSERT ON image_results
BEGIN
    INSERT INTO audit_events VALUES(lower(hex(randomblob(16))), NEW.job_id, NEW.id, NULL, NEW.status, NEW.revision, NEW.last_reason, NEW.updated_at);
END;
CREATE TRIGGER audit_image_update AFTER UPDATE OF status, revision ON image_results
WHEN NEW.status != OLD.status OR NEW.revision != OLD.revision
BEGIN
    INSERT INTO audit_events VALUES(lower(hex(randomblob(16))), NEW.job_id, NEW.id, OLD.status, NEW.status, NEW.revision, NEW.last_reason, NEW.updated_at);
END;

CREATE TABLE app_settings (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    value TEXT NOT NULL CHECK(json_valid(value)),
    updated_at INTEGER NOT NULL
);
