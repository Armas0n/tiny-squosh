-- Destructive rollback, for development databases only. Back up before applying.
DROP TRIGGER audit_image_update;
DROP TRIGGER audit_image_insert;
DROP TRIGGER valid_image_transition;
DROP TRIGGER immutable_audit;
DROP TABLE audit_events;
DROP TABLE image_results;
DROP TABLE processing_jobs;
DROP TABLE app_settings;
DROP TABLE schema_migrations;
PRAGMA user_version = 0;
