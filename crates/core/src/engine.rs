use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use sha2::{Digest, Sha256};
use tokio::sync::{Notify, Semaphore};
use tokio_util::sync::CancellationToken;

use crate::{
    codec,
    domain::{
        EncodeSettings, ImageState, MAX_BATCH, MAX_BATCH_BYTES, MAX_FILE_BYTES, WORKERS,
        safe_source_name,
    },
    error::{AppError, Result},
    model::{ExportResult, ImageResult, ImageRevision, PreviewResult, ProcessingJob, StagedImage},
    storage,
    store::Store,
};

pub struct ImportFile {
    pub name: String,
    pub bytes: Vec<u8>,
    pub declared_bytes: u64,
    pub error: Option<String>,
}

impl ImportFile {
    pub fn new(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            declared_bytes: bytes.len() as u64,
            bytes,
            error: None,
        }
    }
    pub fn failed(name: impl Into<String>, bytes: u64, reason: String) -> Self {
        Self {
            name: name.into(),
            bytes: Vec::new(),
            declared_bytes: bytes,
            error: Some(reason),
        }
    }
}

struct PreviewEntry {
    key: String,
    path: Option<PathBuf>,
    revision: i64,
}

fn has_uuid_stem(path: &Path) -> bool {
    path.file_stem()
        .is_some_and(|stem| uuid::Uuid::parse_str(&stem.to_string_lossy()).is_ok())
}

pub struct Engine {
    pub store: Store,
    pub(crate) root: PathBuf,
    _lock: File,
    notify: Arc<Notify>,
    permits: Arc<Semaphore>,
    stop: CancellationToken,
    started: AtomicBool,
    imports: Mutex<()>,
    pub(crate) lifecycle: Mutex<()>,
    previews: Mutex<HashMap<String, PreviewEntry>>,
    pub(crate) exports: Mutex<HashMap<String, ExportResult>>,
}

impl Engine {
    pub fn default_data_dir() -> Result<PathBuf> {
        if let Some(path) = std::env::var_os("TINYSQUOSH_DATA_DIR") {
            return Ok(path.into());
        }
        directories::ProjectDirs::from("app", "TinySquosh", "TinySquosh")
            .map(|p| p.data_local_dir().to_path_buf())
            .ok_or_else(|| {
                AppError::Unavailable(
                    "Could not locate application storage. Set TINYSQUOSH_DATA_DIR.".into(),
                )
            })
    }

    pub fn open(root: &Path) -> Result<Arc<Self>> {
        storage::private_dir(root)?;
        let root = root.canonicalize()?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(".workspace.lock"))?;
        lock.try_lock().map_err(|_| {
            AppError::Busy("This workspace is already open in another TinySquosh process.".into())
        })?;
        for dir in ["images", "previews", "exports"] {
            storage::private_dir(&root.join(dir))?;
        }
        let store = Store::open(&root.join("workspace.sqlite3"))?;
        store.recover()?;
        let engine = Arc::new(Self {
            store,
            root,
            _lock: lock,
            notify: Arc::new(Notify::new()),
            permits: Arc::new(Semaphore::new(WORKERS)),
            stop: CancellationToken::new(),
            started: AtomicBool::new(false),
            imports: Mutex::new(()),
            lifecycle: Mutex::new(()),
            previews: Mutex::new(HashMap::new()),
            exports: Mutex::new(HashMap::new()),
        });
        engine.cleanup()?;
        Ok(engine)
    }

    pub fn data_dir(&self) -> &Path {
        &self.root
    }

    fn cleanup(&self) -> Result<()> {
        for dir in ["previews", "exports"] {
            for entry in fs::read_dir(self.root.join(dir))? {
                let path = entry?.path();
                if path.is_file() && has_uuid_stem(&path) {
                    storage::remove_file(&self.root, &path)?;
                }
            }
        }
        let jobs = self.store.jobs(true)?;
        let referenced: std::collections::HashSet<_> = jobs
            .iter()
            .flat_map(|j| &j.images)
            .map(|i| i.id.as_str())
            .collect();
        for entry in fs::read_dir(self.root.join("images"))? {
            let path = entry?.path();
            let Some(name) = path.file_name().map(|s| s.to_string_lossy().to_string()) else {
                continue;
            };
            if path.is_dir()
                && uuid::Uuid::parse_str(&name).is_ok()
                && !referenced.contains(name.as_str())
            {
                let canonical = storage::owned_path(&self.root.join("images"), &path)?;
                fs::remove_dir_all(canonical)?;
            }
        }
        for image in jobs.iter().flat_map(|j| &j.images) {
            if let Some(directory) = image.source_path.parent()
                && directory.is_dir()
            {
                self.prune_image_files(
                    directory,
                    image.output_path.as_deref(),
                    image.thumbnail_path.as_deref(),
                    true,
                )?;
            }
            if image.status == ImageState::Ready
                && image.output_path.as_ref().is_none_or(|p| !p.exists())
            {
                self.store.apply(std::slice::from_ref(&image.id), None)?;
            }
        }
        Ok(())
    }

    fn prune_image_files(
        &self,
        directory: &Path,
        output: Option<&Path>,
        thumbnail: Option<&Path>,
        on_startup: bool,
    ) -> Result<()> {
        let directory = storage::owned_path(&self.root.join("images"), directory)?;
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if output == Some(path.as_path()) || thumbnail == Some(path.as_path()) {
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let old_revision = name.starts_with("result-") || name.starts_with("thumb-");
            let abandoned_scratch = on_startup
                && (name.starts_with("preview-")
                    || (path.extension().is_some_and(|ext| ext == "tmp") && has_uuid_stem(&path)));
            if old_revision || abandoned_scratch {
                storage::remove_file(&self.root, &path)?;
            }
        }
        Ok(())
    }

    pub fn start(self: &Arc<Self>) {
        if self.started.swap(true, Ordering::SeqCst) {
            return;
        }
        for _ in 0..WORKERS {
            let weak = Arc::downgrade(self);
            let notify = self.notify.clone();
            let stop = self.stop.clone();
            let permits = self.permits.clone();
            tokio::spawn(async move {
                loop {
                    let notified = notify.notified();
                    tokio::pin!(notified);
                    notified.as_mut().enable();
                    let permit = tokio::select! { _ = stop.cancelled() => break, permit = permits.clone().acquire_owned() => match permit { Ok(p) => p, Err(_) => break } };
                    let Some(engine) = weak.upgrade() else { break };
                    let claim = match engine.store.claim() {
                        Ok(claim) => claim,
                        Err(error) => {
                            tracing::error!(
                                code = error.public().code,
                                "Worker could not claim an image"
                            );
                            drop(permit);
                            drop(engine);
                            tokio::select! { _ = stop.cancelled()=>break, _=tokio::time::sleep(Duration::from_secs(1))=>continue };
                        }
                    };
                    let Some(image) = claim else {
                        drop(permit);
                        drop(engine);
                        tokio::select! { _ = stop.cancelled()=>break, _=notified=>{} };
                        continue;
                    };
                    let fallback = image.clone();
                    let owner = engine.clone();
                    if let Err(error) = tokio::task::spawn_blocking(move || {
                        let _permit = permit;
                        owner.process(image)
                    })
                    .await
                    {
                        tracing::error!(%error, "Image worker stopped unexpectedly");
                        if let Err(failure) = engine.store.fail(
                            &fallback.id,
                            fallback.revision,
                            "The image codec stopped unexpectedly. Retry this image.",
                        ) {
                            tracing::error!(
                                code = failure.public().code,
                                "Could not record worker failure"
                            );
                        }
                    }
                }
            });
        }
    }

    pub fn shutdown(&self) {
        self.stop.cancel();
        self.notify.notify_waiters();
    }

    pub fn submit_bytes(
        &self,
        key: &str,
        files: Vec<ImportFile>,
        settings: EncodeSettings,
        origin: &str,
    ) -> Result<ProcessingJob> {
        let _guard = self.imports.try_lock().map_err(|_| {
            AppError::Busy(
                "Another batch is being imported. Retry in a moment using the same submission key."
                    .into(),
            )
        })?;
        self.submit_bytes_inner(key, files, settings, origin)
    }

    fn submit_bytes_inner(
        &self,
        key: &str,
        files: Vec<ImportFile>,
        settings: EncodeSettings,
        origin: &str,
    ) -> Result<ProcessingJob> {
        settings.validate()?;
        if files.is_empty() || files.len() > MAX_BATCH {
            return Err(AppError::Invalid(format!(
                "Choose between 1 and {MAX_BATCH} images per batch."
            )));
        }
        if files.iter().map(|f| f.bytes.len() as u64).sum::<u64>() > MAX_BATCH_BYTES {
            return Err(AppError::Invalid(
                "A batch may contain at most 512 MiB. Split this batch into smaller groups.".into(),
            ));
        }
        let mut hash = Sha256::new();
        hash.update(serde_json::to_vec(&settings)?);
        let mut staged = Vec::new();
        let result = (|| {
            for file in files {
                let name = safe_source_name(&file.name);
                hash.update((name.len() as u64).to_le_bytes());
                hash.update(name.as_bytes());
                hash.update(file.declared_bytes.to_le_bytes());
                hash.update(Sha256::digest(&file.bytes));
                if let Some(error) = &file.error {
                    hash.update(error.as_bytes());
                }
                let id = uuid::Uuid::new_v4().to_string();
                let dir = self.root.join("images").join(&id);
                storage::private_dir(&dir)?;
                let source_path = dir.join("original");
                let oversized = file.bytes.len() as u64 > MAX_FILE_BYTES
                    || file.declared_bytes > MAX_FILE_BYTES;
                let error = if oversized {
                    Some("File exceeds the 32 MiB per-image limit.".into())
                } else {
                    file.error
                };
                let bytes = if error.is_none() {
                    file.bytes.as_slice()
                } else {
                    &[]
                };
                staged.push(StagedImage {
                    id,
                    name,
                    bytes: file.declared_bytes,
                    source_path: source_path.clone(),
                    error,
                });
                storage::write_new(&source_path, bytes)?;
            }
            self.store.submit(
                key,
                &format!("{:x}", hash.finalize()),
                origin,
                &staged,
                &settings,
            )
        })();
        match result {
            Ok((job, true)) => {
                self.notify.notify_waiters();
                Ok(job)
            }
            Ok((job, false)) => {
                self.remove_staged(&staged);
                Ok(job)
            }
            Err(error) => {
                self.remove_staged(&staged);
                Err(error)
            }
        }
    }

    fn remove_staged(&self, staged: &[StagedImage]) {
        for image in staged {
            if let Err(error) = self.remove_directory(&image.id) {
                tracing::warn!(code = error.public().code, "Could not clean a staged image");
            }
        }
    }

    pub fn import_paths(
        &self,
        key: &str,
        paths: &[PathBuf],
        settings: EncodeSettings,
        origin: &str,
        require_grant: bool,
    ) -> Result<ProcessingJob> {
        let _guard = self.imports.try_lock().map_err(|_| {
            AppError::Busy(
                "Another batch is being imported. Retry in a moment using the same submission key."
                    .into(),
            )
        })?;
        if paths.is_empty() || paths.len() > MAX_BATCH {
            return Err(AppError::Invalid(format!(
                "Choose between 1 and {MAX_BATCH} images per batch."
            )));
        }
        let roots = self.store.settings()?.allowed_roots;
        let paths: Vec<PathBuf> = paths
            .iter()
            .map(|path| {
                if require_grant {
                    storage::approved_file(path, &roots)
                } else {
                    Ok(path.clone())
                }
            })
            .collect::<Result<_>>()?;
        let estimated: u64 = paths
            .iter()
            .filter_map(|p| p.metadata().ok())
            .filter(|m| m.is_file() && m.len() <= MAX_FILE_BYTES)
            .map(|m| m.len())
            .sum();
        if estimated > MAX_BATCH_BYTES {
            return Err(AppError::Invalid(
                "A batch may contain at most 512 MiB. Split this batch into smaller groups.".into(),
            ));
        }
        let mut files = Vec::new();
        let mut imported_bytes = 0u64;
        for path in paths {
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "image".into());
            match if require_grant {
                storage::read_approved(&path, &roots)
            } else {
                storage::read_bounded(&path)
            } {
                Ok(bytes) => {
                    imported_bytes += bytes.len() as u64;
                    if imported_bytes > MAX_BATCH_BYTES {
                        return Err(AppError::Invalid("A batch may contain at most 512 MiB. Split this batch into smaller groups.".into()));
                    }
                    files.push(ImportFile::new(name, bytes));
                }
                Err(AppError::AccessDenied) => return Err(AppError::AccessDenied),
                Err(error) => files.push(ImportFile::failed(
                    name,
                    path.metadata().map_or(0, |m| m.len()),
                    error.public().message,
                )),
            }
        }
        self.submit_bytes_inner(key, files, settings, origin)
    }

    fn process(&self, image: ImageResult) {
        let result = (|| {
            if image.source_bytes > MAX_FILE_BYTES {
                return Err(AppError::Invalid(
                    "File exceeds the 32 MiB per-image limit.".into(),
                ));
            }
            let source = storage::owned_path(&self.root, &image.source_path)?;
            let encoded = codec::compress(&storage::read_bounded(&source)?, &image.settings)?;
            let _guard = self.lifecycle.lock().map_err(|_| {
                AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
            })?;
            let current = self.store.image(&image.id)?;
            if current.status != ImageState::Processing || current.revision != image.revision {
                return Ok(());
            }
            let dir = source.parent().ok_or(AppError::AccessDenied)?;
            let output = dir.join(format!(
                "result-{}.{}",
                image.revision,
                encoded.format.extension()
            ));
            let thumbnail = dir.join(format!("thumb-{}.webp", image.revision));
            storage::atomic_write(&self.root, &output, &encoded.bytes)?;
            storage::atomic_write(&self.root, &thumbnail, &encoded.thumbnail)?;
            if !self.store.publish(&image, &encoded, &output, &thumbnail)? {
                storage::remove_file(&self.root, &output)?;
                storage::remove_file(&self.root, &thumbnail)?;
            } else if image.revision > 1
                && let Err(error) =
                    self.prune_image_files(dir, Some(&output), Some(&thumbnail), false)
            {
                tracing::warn!(
                    code = error.public().code,
                    "Old image files will be cleaned up on restart"
                );
            }
            tracing::info!(
                elapsed_ms = encoded.elapsed_ms,
                output_bytes = encoded.bytes.len(),
                "Image encoding finished"
            );
            Ok(())
        })();
        if let Err(error) = result
            && let Err(failure) =
                self.store
                    .fail(&image.id, image.revision, &error.public().message)
        {
            tracing::error!(
                code = failure.public().code,
                "Could not record encoding failure"
            );
        }
    }

    pub async fn wait_for_job(&self, id: &str, timeout: Duration) -> Result<ProcessingJob> {
        tokio::time::timeout(timeout, async {
            loop {
                let job = self.store.job(id)?;
                if !job.images.iter().any(|i| i.status.active()) {
                    return Ok(job);
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        })
        .await
        .map_err(|_| {
            AppError::Busy(
                "Processing is still running. Check this job again; do not resubmit it.".into(),
            )
        })?
    }

    pub fn apply(&self, ids: &[String], settings: Option<&EncodeSettings>) -> Result<()> {
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        self.apply_locked(ids, settings)
    }

    fn apply_locked(&self, ids: &[String], settings: Option<&EncodeSettings>) -> Result<()> {
        self.store.apply(ids, settings)?;
        self.notify.notify_waiters();
        self.clear_previews(ids)?;
        Ok(())
    }
    /// Apply a client's observed revisions atomically. An identical replay may arrive
    /// after the worker has already finished encoding the new revision.
    pub fn recompress(
        &self,
        job_id: &str,
        images: &[ImageRevision],
        settings: &EncodeSettings,
    ) -> Result<ProcessingJob> {
        if images.is_empty() || images.len() > MAX_BATCH {
            return Err(AppError::Invalid(
                "Select 1–100 images from one job.".into(),
            ));
        }
        settings.validate()?;
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        let job = self.store.job(job_id)?;
        let mut seen = std::collections::HashSet::new();
        let mut ids = Vec::new();
        for selected in images {
            if selected.revision < 1 || !seen.insert(&selected.image_id) {
                return Err(AppError::Invalid(
                    "Supply unique image IDs and positive revisions.".into(),
                ));
            }
            let image = job
                .images
                .iter()
                .find(|i| i.id == selected.image_id)
                .ok_or(AppError::NotFound)?;
            if image.revision == selected.revision {
                ids.push(image.id.clone());
            } else if image.revision - 1 != selected.revision
                || image.settings != *settings
                || !self.store.revision_applied_settings(image)?
            {
                return Err(AppError::Conflict(
                    "The selected image changed. Read get_job before applying new settings.".into(),
                ));
            }
        }
        if !ids.is_empty() {
            self.apply_locked(&ids, Some(settings))?;
        }
        self.store.job(job_id)
    }

    pub fn cancel(&self, ids: &[String]) -> Result<()> {
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        self.store.cancel(ids)?;
        self.clear_previews(ids)?;
        Ok(())
    }

    pub fn remove(&self, ids: &[String]) -> Result<()> {
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        self.remove_locked(ids)
    }

    pub fn delete_finished_job(&self, job_id: &str) -> Result<()> {
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        let job = match self.store.job(job_id) {
            Ok(job) => job,
            Err(AppError::NotFound) => return Ok(()),
            Err(e) => return Err(e),
        };
        if job.images.iter().any(|i| i.status.active()) {
            return Err(AppError::Conflict(
                "This job is still active. Wait for completion or cancel it before deletion."
                    .into(),
            ));
        }
        self.remove_locked(&job.images.into_iter().map(|i| i.id).collect::<Vec<_>>())
    }

    fn remove_locked(&self, ids: &[String]) -> Result<()> {
        let mut owned = Vec::new();
        for id in ids {
            match self.store.image(id) {
                Ok(i) => owned.push(i.id),
                Err(AppError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        self.store.cancel(ids)?;
        self.clear_previews(ids)?;
        self.clear_exports(ids)?;
        for id in owned {
            self.remove_directory(&id)?;
        }
        self.store.delete_images(ids)?;
        Ok(())
    }

    fn clear_previews(&self, ids: &[String]) -> Result<()> {
        let mut previews = self.previews.lock().map_err(|_| {
            AppError::Unavailable("Preview storage is unavailable. Restart TinySquosh.".into())
        })?;
        let paths: Vec<_> = ids
            .iter()
            .filter_map(|id| previews.remove(id))
            .filter_map(|entry| entry.path)
            .collect();
        drop(previews);
        let mut failure = None;
        for path in paths {
            if let Err(error) = storage::remove_file(&self.root, &path) {
                failure.get_or_insert(error);
            }
        }
        match failure {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn remove_directory(&self, id: &str) -> Result<()> {
        uuid::Uuid::parse_str(id).map_err(|_| AppError::AccessDenied)?;
        let directory = self.root.join("images").join(id);
        if !directory.try_exists()? {
            return Ok(());
        }
        let owned = storage::owned_path(&self.root.join("images"), &directory)?;
        fs::remove_dir_all(owned)?;
        Ok(())
    }

    pub async fn preview(
        self: &Arc<Self>,
        id: &str,
        settings: EncodeSettings,
    ) -> Result<PreviewResult> {
        settings.validate()?;
        let (image, key) = {
            let _guard = self.lifecycle.lock().map_err(|_| {
                AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
            })?;
            let image = self.store.image(id)?;
            let key = uuid::Uuid::new_v4().to_string();
            let mut previews = self
                .previews
                .lock()
                .map_err(|_| AppError::Unavailable("Preview is unavailable.".into()))?;
            if let Some(PreviewEntry {
                path: Some(path), ..
            }) = previews.get(id)
            {
                storage::remove_file(&self.root, path)?;
            }
            previews.insert(
                id.into(),
                PreviewEntry {
                    key: key.clone(),
                    path: None,
                    revision: image.revision,
                },
            );
            (image, key)
        };
        let source = storage::owned_path(&self.root, &image.source_path)?;
        let encoded = encode_bounded(self.permits.clone(), move || {
            codec::compress(&storage::read_bounded(&source)?, &settings)
        })
        .await?;
        let path = self
            .root
            .join("images")
            .join(id)
            .join(format!("preview-{key}.{}", encoded.format.extension()));
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        let mut previews = self
            .previews
            .lock()
            .map_err(|_| AppError::Unavailable("Preview is unavailable.".into()))?;
        let current = previews.get_mut(id).ok_or(AppError::NotFound)?;
        let latest = self.store.image(id)?;
        if current.key != key || latest.revision != image.revision {
            return Err(AppError::Conflict(
                "A newer preview has replaced this request.".into(),
            ));
        }
        storage::write_new(&path, &encoded.bytes)?;
        current.path = Some(path.clone());
        Ok(PreviewResult {
            key,
            format: encoded.format,
            bytes: encoded.bytes.len() as u64,
            width: encoded.width,
            height: encoded.height,
            elapsed_ms: encoded.elapsed_ms,
            path,
        })
    }

    pub fn asset_path(&self, id: &str, variant: &str, key: Option<&str>) -> Result<PathBuf> {
        let image = self.store.image(id)?;
        let path = match variant {
            "original" if image.source_format.is_some() => image.source_path,
            "output" if image.status == ImageState::Ready => {
                image.output_path.ok_or(AppError::NotFound)?
            }
            "thumbnail" => image.thumbnail_path.ok_or(AppError::NotFound)?,
            "preview" => {
                let previews = self.previews.lock().map_err(|_| AppError::NotFound)?;
                let entry = previews.get(id).ok_or(AppError::NotFound)?;
                if Some(entry.key.as_str()) != key || entry.revision != image.revision {
                    return Err(AppError::NotFound);
                }
                entry.path.clone().ok_or(AppError::NotFound)?
            }
            _ => return Err(AppError::NotFound),
        };
        storage::owned_path(&self.root, &path)
    }
}

async fn encode_bounded<T: Send + 'static>(
    permits: Arc<Semaphore>,
    encode: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    let permit = tokio::time::timeout(Duration::from_secs(30), permits.acquire_owned())
        .await
        .map_err(|_| {
            AppError::Busy("The image queue is busy. Try the preview again shortly.".into())
        })?
        .map_err(|_| AppError::Unavailable("The image queue has stopped.".into()))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        encode()
    })
    .await
    .map_err(|_| {
        AppError::Unavailable("Preview encoding stopped. Retry with another setting.".into())
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelling_preview_futures_does_not_release_running_codec_slots() {
        let permits = Arc::new(Semaphore::new(2));
        let barrier = Arc::new(std::sync::Barrier::new(3));
        let mut tasks = Vec::new();
        for _ in 0..2 {
            let (started, ready) = tokio::sync::oneshot::channel();
            let permits = permits.clone();
            let barrier = barrier.clone();
            let task = tokio::spawn(async move {
                encode_bounded(permits, move || {
                    let _sent = started.send(());
                    barrier.wait();
                    Ok(())
                })
                .await
            });
            ready.await.unwrap();
            tasks.push(task);
        }
        for task in tasks {
            task.abort();
            let _cancelled = task.await;
        }
        let available = permits.available_permits();
        barrier.wait();
        tokio::time::timeout(Duration::from_secs(2), async {
            while permits.available_permits() != 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(
            available, 0,
            "a cancelled HTTP request must still count its native encoder"
        );
    }
}
