use std::{collections::HashMap, path::Path, sync::Mutex, time::Duration};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde::de::DeserializeOwned;

use crate::{
    codec::Encoded,
    domain::{EncodeSettings, MAX_IMAGES, now},
    error::{AppError, Result},
    model::{AppSettings, ImageResult, ProcessingJob, StagedImage},
};

pub struct Store {
    connection: Mutex<Connection>,
}

fn sql_json<T: DeserializeOwned>(value: String) -> rusqlite::Result<T> {
    serde_json::from_str(&value).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn enum_json<T: DeserializeOwned>(value: String) -> rusqlite::Result<T> {
    sql_json(serde_json::Value::String(value).to_string())
}

fn image_row(row: &Row<'_>) -> rusqlite::Result<ImageResult> {
    Ok(ImageResult {
        id: row.get("id")?,
        job_id: row.get("job_id")?,
        ordinal: row.get("ordinal")?,
        original_name: row.get("original_name")?,
        source_bytes: row.get::<_, i64>("source_bytes")? as u64,
        source_format: row
            .get::<_, Option<String>>("source_format")?
            .map(enum_json)
            .transpose()?,
        source_width: row.get("source_width")?,
        source_height: row.get("source_height")?,
        output_format: row
            .get::<_, Option<String>>("output_format")?
            .map(enum_json)
            .transpose()?,
        output_width: row.get("output_width")?,
        output_height: row.get("output_height")?,
        output_bytes: row.get::<_, Option<i64>>("output_bytes")?.map(|v| v as u64),
        status: enum_json(row.get("status")?)?,
        settings: sql_json(row.get("settings_json")?)?,
        revision: row.get("revision")?,
        attempts: row.get("attempts")?,
        error: row.get("error")?,
        elapsed_ms: row.get::<_, Option<i64>>("elapsed_ms")?.map(|v| v as u64),
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        source_path: row.get::<_, String>("source_path")?.into(),
        output_path: row.get::<_, Option<String>>("output_path")?.map(Into::into),
        thumbnail_path: row
            .get::<_, Option<String>>("thumbnail_path")?
            .map(Into::into),
    })
}

fn get_image(db: &Connection, id: &str) -> Result<ImageResult> {
    db.query_row("SELECT * FROM image_results WHERE id=?1", [id], image_row)
        .optional()?
        .ok_or(AppError::NotFound)
}

fn job_row(row: &Row<'_>) -> rusqlite::Result<ProcessingJob> {
    Ok(ProcessingJob {
        id: row.get("id")?,
        origin: row.get("origin")?,
        status: row.get("status")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        archived_at: row.get("archived_at")?,
        images: Vec::new(),
    })
}

fn get_job(db: &Connection, id: &str) -> Result<ProcessingJob> {
    let mut job = db
        .query_row("SELECT * FROM processing_jobs WHERE id=?1", [id], job_row)
        .optional()?
        .ok_or(AppError::NotFound)?;
    job.images = db
        .prepare("SELECT * FROM image_results WHERE job_id=?1 ORDER BY ordinal")?
        .query_map([id], image_row)?
        .collect::<std::result::Result<_, _>>()?;
    Ok(job)
}

fn refresh_jobs(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch("UPDATE processing_jobs SET status = CASE
        WHEN EXISTS(SELECT 1 FROM image_results WHERE job_id=processing_jobs.id AND status='processing') THEN 'processing'
        WHEN EXISTS(SELECT 1 FROM image_results WHERE job_id=processing_jobs.id AND status='queued') THEN 'queued'
        WHEN NOT EXISTS(SELECT 1 FROM image_results WHERE job_id=processing_jobs.id AND status!='ready') THEN 'completed'
        WHEN EXISTS(SELECT 1 FROM image_results WHERE job_id=processing_jobs.id AND status='ready') THEN 'partial'
        WHEN NOT EXISTS(SELECT 1 FROM image_results WHERE job_id=processing_jobs.id AND status!='cancelled') THEN 'cancelled'
        ELSE 'failed' END,
        updated_at=MAX(created_at, COALESCE((SELECT MAX(updated_at) FROM image_results WHERE job_id=processing_jobs.id), created_at));")?;
    Ok(())
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 1 {
            return Err(AppError::Unavailable(
                "This workspace was created by a newer TinySquosh. Update the app to open it."
                    .into(),
            ));
        }
        if version == 0 {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(include_str!("../migrations/001_workspace.sql"))?;
            tx.execute(
                "INSERT INTO schema_migrations(version,applied_at) VALUES(1,?1)",
                [now()],
            )?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        db.execute(
            "INSERT OR IGNORE INTO app_settings VALUES(1,?1,?2)",
            params![serde_json::to_string(&AppSettings::default())?, now()],
        )?;
        Ok(Self {
            connection: Mutex::new(db),
        })
    }

    pub(crate) fn with<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<T> {
        let mut db = self.connection.lock().map_err(|_| {
            AppError::Unavailable("Local workspace is unavailable. Restart TinySquosh.".into())
        })?;
        operation(&mut db)
    }

    fn transaction<T>(&self, operation: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        self.with(|db| {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let result = operation(&tx)?;
            refresh_jobs(&tx)?;
            tx.commit()?;
            Ok(result)
        })
    }

    pub fn submit(
        &self,
        key: &str,
        hash: &str,
        origin: &str,
        images: &[StagedImage],
        settings: &EncodeSettings,
    ) -> Result<(ProcessingJob, bool)> {
        settings.validate()?;
        if key.is_empty() || key.len() > 160 {
            return Err(AppError::Invalid(
                "Submission key must contain 1–160 characters.".into(),
            ));
        }
        let (id, created) = self.transaction(|tx| {
            let existing: Option<(String, String)> = tx.query_row("SELECT id,request_hash FROM processing_jobs WHERE submission_key=?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            if let Some((id, old_hash)) = existing {
                if old_hash != hash { return Err(AppError::Conflict("This submission key was already used for different files or settings.".into())); }
                return Ok((id, false));
            }
            let count: i64 = tx.query_row("SELECT count(*) FROM image_results", [], |r| r.get(0))?;
            if count as usize + images.len() > MAX_IMAGES { return Err(AppError::Invalid(format!("Workspace limit is {MAX_IMAGES} images. Remove some files before adding more."))); }
            let id = uuid::Uuid::new_v4().to_string();
            let at = now();
            tx.execute("INSERT INTO processing_jobs VALUES(?1,?2,?3,?4,'queued',?5,?5,NULL)", params![id,key,hash,origin,at])?;
            for (ordinal, image) in images.iter().enumerate() {
                tx.execute("INSERT INTO image_results(id,job_id,ordinal,original_name,source_path,source_bytes,status,settings_json,error,last_reason,created_at,updated_at)
                    VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'submitted',?10,?10)", params![image.id,id,ordinal as i64,image.name,image.source_path.to_string_lossy(),i64::try_from(image.bytes).map_err(|_| AppError::Invalid("File size is not supported.".into()))?,if image.error.is_some(){"failed"}else{"queued"},serde_json::to_string(settings)?,image.error,at])?;
            }
            Ok((id, true))
        })?;
        Ok((self.job(&id)?, created))
    }

    pub fn jobs(&self, include_archived: bool) -> Result<Vec<ProcessingJob>> {
        Ok(self.jobs_page(include_archived, 0, usize::MAX)?.0)
    }

    pub(crate) fn jobs_page(
        &self,
        include_archived: bool,
        cursor: usize,
        limit: usize,
    ) -> Result<(Vec<ProcessingJob>, Option<usize>)> {
        self.with(|db| {
            let mut statement = db.prepare(
                "SELECT * FROM processing_jobs WHERE (?1 OR archived_at IS NULL)
                 ORDER BY created_at DESC, id LIMIT ?2 OFFSET ?3",
            )?;
            let mut jobs = statement
                .query_map(
                    params![
                        include_archived,
                        i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX),
                        i64::try_from(cursor).unwrap_or(i64::MAX),
                    ],
                    job_row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let next = (jobs.len() > limit).then(|| cursor + limit);
            jobs.truncate(limit);
            if !jobs.is_empty() {
                let ids: Vec<_> = jobs.iter().map(|job| &job.id).collect();
                let mut statement = db.prepare(
                    "SELECT * FROM image_results WHERE job_id IN (SELECT value FROM json_each(?1))
                     ORDER BY job_id, ordinal",
                )?;
                let mut rows = statement.query([serde_json::to_string(&ids)?])?;
                let mut images_by_job: HashMap<_, _> = jobs
                    .iter_mut()
                    .map(|job| (job.id.as_str(), &mut job.images))
                    .collect();
                while let Some(row) = rows.next()? {
                    let image = image_row(row)?;
                    images_by_job
                        .get_mut(image.job_id.as_str())
                        .ok_or(AppError::NotFound)?
                        .push(image);
                }
            }
            Ok((jobs, next))
        })
    }

    pub fn job(&self, id: &str) -> Result<ProcessingJob> {
        self.with(|db| get_job(db, id))
    }
    pub fn image(&self, id: &str) -> Result<ImageResult> {
        self.with(|db| get_image(db, id))
    }

    pub(crate) fn revision_applied_settings(&self, image: &ImageResult) -> Result<bool> {
        self.with(|db| Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM audit_events WHERE job_id=?1 AND image_id=?2 AND revision=?3 AND reason='settings applied')",
            params![image.job_id, image.id, image.revision], |row| row.get(0),
        )?))
    }

    pub fn claim(&self) -> Result<Option<ImageResult>> {
        self.transaction(|tx| {
            let id: Option<String> = tx.query_row("SELECT id FROM image_results WHERE status='queued' ORDER BY created_at,ordinal,id LIMIT 1", [], |r| r.get(0)).optional()?;
            let Some(id) = id else { return Ok(None) };
            tx.execute("UPDATE image_results SET status='processing',attempts=attempts+1,last_reason='worker claim',updated_at=?2 WHERE id=?1 AND status='queued'", params![id,now()])?;
            Ok(Some(get_image(tx, &id)?))
        })
    }

    pub fn fail(&self, id: &str, revision: i64, message: &str) -> Result<bool> {
        self.transaction(|tx| Ok(tx.execute("UPDATE image_results SET status='failed',error=?3,last_reason='encoding failed',updated_at=?4 WHERE id=?1 AND revision=?2 AND status='processing'", params![id,revision,message,now()])? != 0))
    }

    pub fn publish(
        &self,
        image: &ImageResult,
        encoded: &Encoded,
        output: &Path,
        thumbnail: &Path,
    ) -> Result<bool> {
        self.transaction(|tx| Ok(tx.execute("UPDATE image_results SET status='ready',source_format=?3,source_width=?4,source_height=?5,output_format=?6,output_width=?7,output_height=?8,output_bytes=?9,output_path=?10,thumbnail_path=?11,elapsed_ms=?12,error=NULL,last_reason='encoding completed',updated_at=?13 WHERE id=?1 AND revision=?2 AND status='processing'",
            params![image.id,image.revision,serde_json::to_value(encoded.source_format)?.as_str(),encoded.source_width,encoded.source_height,serde_json::to_value(encoded.format)?.as_str(),encoded.width,encoded.height,encoded.bytes.len() as i64,output.to_string_lossy(),thumbnail.to_string_lossy(),encoded.elapsed_ms as i64,now()])? != 0))
    }

    pub fn recover(&self) -> Result<()> {
        self.transaction(|tx| {
            tx.execute("UPDATE image_results SET status='queued',revision=revision+1,last_reason='recovered after interruption',updated_at=?1 WHERE status='processing'", [now()])?;
            Ok(())
        })
    }

    pub fn cancel(&self, ids: &[String]) -> Result<()> {
        self.transaction(|tx| {
            for id in ids { tx.execute("UPDATE image_results SET status='cancelled',revision=revision+1,last_reason='cancelled',updated_at=?2 WHERE id=?1 AND status IN ('queued','processing')", params![id,now()])?; }
            Ok(())
        })
    }

    pub fn apply(&self, ids: &[String], settings: Option<&EncodeSettings>) -> Result<()> {
        if ids.is_empty() {
            return Err(AppError::Invalid("Select at least one image.".into()));
        }
        if let Some(settings) = settings {
            settings.validate()?;
        }
        self.transaction(|tx| {
            for id in ids {
                let image = get_image(tx, id)?;
                if let Some(settings) = settings
                    && let (Some(w), Some(h)) = (image.source_width, image.source_height) { settings.dimensions(w,h)?; }
            }
            for id in ids {
                let image = get_image(tx, id)?;
                if settings.is_none() && image.status.active() { continue; }
                let applied = settings.unwrap_or(&image.settings);
                tx.execute("UPDATE image_results SET status='queued',revision=revision+1,settings_json=?2,error=NULL,output_path=NULL,output_bytes=NULL,output_format=NULL,output_width=NULL,output_height=NULL,last_reason=?3,updated_at=?4 WHERE id=?1", params![id,serde_json::to_string(applied)?,if settings.is_some(){"settings applied"}else{"retry requested"},now()])?;
                tx.execute("UPDATE processing_jobs SET archived_at=NULL WHERE id=?1", [&image.job_id])?;
            }
            Ok(())
        })
    }

    pub fn delete_images(&self, ids: &[String]) -> Result<()> {
        self.transaction(|tx| {
            for id in ids { tx.execute("DELETE FROM image_results WHERE id=?1", [id])?; }
            tx.execute("DELETE FROM processing_jobs WHERE NOT EXISTS(SELECT 1 FROM image_results WHERE job_id=processing_jobs.id)", [])?;
            Ok(())
        })
    }

    pub fn archive(&self, id: &str, archive: bool) -> Result<()> {
        self.transaction(|tx| {
            let job = get_job(tx, id)?;
            if archive && job.images.iter().any(|i| i.status.active()) {
                return Err(AppError::Conflict(
                    "Wait for processing to finish or cancel the batch before archiving.".into(),
                ));
            }
            tx.execute(
                "UPDATE processing_jobs SET archived_at=?2 WHERE id=?1",
                params![id, if archive { Some(now()) } else { None }],
            )?;
            Ok(())
        })
    }

    pub fn settings(&self) -> Result<AppSettings> {
        self.with(|db| {
            Ok(sql_json(db.query_row(
                "SELECT value FROM app_settings WHERE id=1",
                [],
                |r| r.get(0),
            )?)?)
        })
    }
    pub fn set_settings(&self, settings: &AppSettings) -> Result<()> {
        self.with(|db| {
            db.execute(
                "UPDATE app_settings SET value=?1,updated_at=?2 WHERE id=1",
                params![serde_json::to_string(settings)?, now()],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::EncodeSettings, model::StagedImage};

    fn staged() -> StagedImage {
        StagedImage {
            id: uuid::Uuid::new_v4().to_string(),
            name: "image.jpg".into(),
            bytes: 12,
            source_path: "managed/original".into(),
            error: None,
        }
    }

    #[test]
    fn submission_replay_is_persisted_and_payload_reuse_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspace.sqlite3");
        let store = Store::open(&path).unwrap();
        let (first, created) = store
            .submit(
                "intent-1",
                "hash",
                "desktop",
                &[staged()],
                &EncodeSettings::default(),
            )
            .unwrap();
        assert!(created);
        drop(store);
        let store = Store::open(&path).unwrap();
        let (replay, created) = store
            .submit(
                "intent-1",
                "hash",
                "desktop",
                &[staged()],
                &EncodeSettings::default(),
            )
            .unwrap();
        assert!(!created);
        assert_eq!(first.id, replay.id);
        assert_eq!(store.jobs(false).unwrap().len(), 1);
        assert!(
            store
                .submit(
                    "intent-1",
                    "different",
                    "desktop",
                    &[staged()],
                    &EncodeSettings::default()
                )
                .is_err()
        );
    }

    #[test]
    fn job_pages_only_load_images_in_the_requested_jobs() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db")).unwrap();
        let mut ids = Vec::new();
        for key in ["one", "two", "three"] {
            let images: [StagedImage; 2] = std::array::from_fn(|_| StagedImage {
                error: Some("Unsupported format".into()),
                ..staged()
            });
            let (job, _) = store
                .submit(key, key, "desktop", &images, &Default::default())
                .unwrap();
            ids.push(job.id);
        }
        store
            .with(|db| {
                db.execute("UPDATE processing_jobs SET created_at=1", [])?;
                Ok(())
            })
            .unwrap();
        ids.sort(); // Ties in creation time are ordered by job ID.
        let (page, next) = store.jobs_page(true, 0, 2).unwrap();
        assert_eq!(next, Some(2));
        for (job, id) in page.iter().zip(&ids) {
            assert_eq!(&job.id, id);
            assert_eq!(job.images.len(), 2);
            assert!(
                job.images.iter().enumerate().all(
                    |(ordinal, image)| image.job_id == *id && image.ordinal as usize == ordinal
                )
            );
        }
        assert_eq!(page.len(), 2);
        let (last, next) = store.jobs_page(true, next.unwrap(), 2).unwrap();
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].id, ids[2]);
        assert_eq!(next, None);
        let (empty, next) = store.jobs_page(true, usize::MAX, 2).unwrap();
        assert!(empty.is_empty());
        assert_eq!(next, None);

        store.archive(&ids[2], true).unwrap();
        // An unreadable image on another page detects accidental full-list hydration.
        store
            .with(|db| {
                db.execute(
                    "UPDATE image_results SET settings_json='true' WHERE job_id=?1",
                    [&ids[2]],
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(store.jobs_page(true, 0, 2).unwrap().1, Some(2));
        assert_eq!(store.jobs_page(false, 0, 2).unwrap().1, None);
        assert!(store.jobs_page(true, 2, 2).is_err());
    }

    #[test]
    fn sql_guards_lifecycle_and_immutable_audit_and_cascades_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db")).unwrap();
        let (job, _) = store
            .submit(
                "intent",
                "hash",
                "desktop",
                &[staged()],
                &Default::default(),
            )
            .unwrap();
        let image = &job.images[0];
        store
            .with(|db| {
                assert!(
                    db.execute(
                        "UPDATE image_results SET status='ready' WHERE id=?1",
                        [&image.id]
                    )
                    .is_err()
                );
                assert!(
                    db.execute("UPDATE audit_events SET reason='tampered'", [])
                        .is_err()
                );
                assert!(
                    db.execute(
                        "UPDATE image_results SET source_bytes=-1 WHERE id=?1",
                        [&image.id]
                    )
                    .is_err()
                );
                db.execute("DELETE FROM processing_jobs WHERE id=?1", [&job.id])?;
                assert_eq!(
                    db.query_row("SELECT count(*) FROM image_results", [], |r| r
                        .get::<_, i64>(0))?,
                    0
                );
                assert_eq!(
                    db.query_row("SELECT count(*) FROM audit_events", [], |r| r
                        .get::<_, i64>(0))?,
                    0
                );
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn interrupted_claim_is_recovered_and_a_stale_completion_cannot_publish() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db")).unwrap();
        store
            .submit(
                "intent",
                "hash",
                "desktop",
                &[staged()],
                &Default::default(),
            )
            .unwrap();
        let claim = store.claim().unwrap().unwrap();
        assert_eq!(claim.status, crate::domain::ImageState::Processing);
        store.recover().unwrap();
        let image = store.image(&claim.id).unwrap();
        assert_eq!(image.status, crate::domain::ImageState::Queued);
        assert!(image.revision > claim.revision);
        assert!(!store.fail(&claim.id, claim.revision, "old result").unwrap());
        assert_eq!(
            store.image(&claim.id).unwrap().status,
            crate::domain::ImageState::Queued
        );
    }
}
