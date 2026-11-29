use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};

use sha2::{Digest, Sha256};

use crate::{
    domain::{ImageState, NameAllocator},
    engine::Engine,
    error::{AppError, Result},
    model::ExportResult,
    storage,
};

impl Engine {
    pub fn prepare_export(&self, ids: &[String], as_zip: bool) -> Result<ExportResult> {
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        if ids.is_empty() || ids.len() > crate::domain::MAX_IMAGES {
            return Err(AppError::Invalid("Choose images to export.".into()));
        }
        let mut seen = std::collections::HashSet::new();
        let mut images = Vec::new();
        let mut excluded = 0;
        for id in ids {
            if !seen.insert(id) {
                continue;
            }
            let image = self.store.image(id)?;
            if image.status != ImageState::Ready {
                excluded += 1;
                continue;
            }
            images.push(image);
        }
        if images.is_empty() {
            return Err(AppError::Invalid(
                "No optimized images are ready to export yet.".into(),
            ));
        }
        if !as_zip && images.len() != 1 {
            return Err(AppError::Invalid(
                "Choose one image for a single-file export.".into(),
            ));
        }
        images.sort_by(|a, b| {
            (a.created_at, &a.job_id, a.ordinal).cmp(&(b.created_at, &b.job_id, b.ordinal))
        });
        // UUID-shaped snapshot keys keep startup cleanup compatible with earlier exports.
        let versions: Vec<_> = images
            .iter()
            .map(|image| (&image.id, image.revision))
            .collect();
        let digest = Sha256::digest(serde_json::to_vec(&(
            "export-v1",
            as_zip,
            excluded,
            versions,
        ))?);
        let mut key_bytes = [0; 16];
        key_bytes.copy_from_slice(&digest[..16]);
        let key = uuid::Uuid::from_bytes(key_bytes).to_string();
        if let Ok(cached) = self.export_path(&key)
            && cached.path.try_exists()?
        {
            return Ok(cached);
        }
        let mut allocator = NameAllocator::default();
        let filenames: Vec<_> = images
            .iter()
            .map(|image| {
                allocator.allocate(
                    &image.original_name,
                    image
                        .output_format
                        .unwrap_or(crate::domain::OutputFormat::Png),
                )
            })
            .collect();
        let extension = if as_zip {
            "zip"
        } else {
            images[0]
                .output_format
                .ok_or(AppError::NotFound)?
                .extension()
        };
        let path = self.root.join("exports").join(format!("{key}.{extension}"));
        let file = storage::create_private(&path)?;
        let result = (|| -> Result<()> {
            if as_zip {
                let mut zip = zip::ZipWriter::new(file);
                let options = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored)
                    .last_modified_time(zip::DateTime::default())
                    .unix_permissions(0o644);
                for (image, name) in images.iter().zip(&filenames) {
                    zip.start_file(name, options).map_err(|_| {
                        AppError::Unavailable(
                            "Could not create the ZIP archive. Check free disk space and retry."
                                .into(),
                        )
                    })?;
                    let source = storage::owned_path(
                        &self.root,
                        image.output_path.as_ref().ok_or(AppError::NotFound)?,
                    )?;
                    io::copy(&mut File::open(source)?, &mut zip)?;
                }
                zip.finish().map_err(|_| {
                    AppError::Unavailable(
                        "Could not finish the ZIP archive. Check free disk space and retry.".into(),
                    )
                })?;
            } else {
                let source = storage::owned_path(
                    &self.root,
                    images[0].output_path.as_ref().ok_or(AppError::NotFound)?,
                )?;
                io::copy(&mut File::open(source)?, &mut { file })?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            storage::remove_file(&self.root, &path)?;
            return Err(error);
        }
        let export = ExportResult {
            key: key.clone(),
            filename: if as_zip {
                format!("tinysquosh-{}-images.zip", images.len())
            } else {
                filenames[0].clone()
            },
            bytes: path.metadata()?.len(),
            filenames,
            excluded,
            image_ids: images.iter().map(|image| image.id.clone()).collect(),
            path,
        };
        let mut exports = self.exports.lock().map_err(|_| {
            AppError::Unavailable("Exports are unavailable. Restart TinySquosh.".into())
        })?;
        if !exports.contains_key(&key) && exports.len() >= 16 {
            let old = exports.keys().next().cloned();
            if let Some(old) = old {
                storage::remove_file(&self.root, &exports[&old].path).inspect_err(|_| {
                    if let Err(e) = storage::remove_file(&self.root, &export.path) {
                        tracing::warn!(%e, "Could not clean up new export");
                    }
                })?;
                exports.remove(&old);
            }
        }
        exports.insert(key, export.clone());
        Ok(export)
    }

    pub fn export_path(&self, key: &str) -> Result<ExportResult> {
        self.exports
            .lock()
            .map_err(|_| AppError::NotFound)?
            .get(key)
            .cloned()
            .ok_or(AppError::NotFound)
    }

    pub const MAX_CHUNK_BYTES: usize = 192 * 1024;

    pub fn read_export_chunk(
        &self,
        key: &str,
        offset: u64,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, u64)> {
        if !(1..=Self::MAX_CHUNK_BYTES).contains(&max_bytes) {
            return Err(AppError::Invalid(format!(
                "maxBytes must be between 1 and {}.",
                Self::MAX_CHUNK_BYTES
            )));
        }
        let _guard = self.lifecycle.lock().map_err(|_| {
            AppError::Unavailable("Image storage is unavailable. Restart TinySquosh.".into())
        })?;
        let export = self.export_path(key)?;
        let remaining = export
            .bytes
            .checked_sub(offset)
            .ok_or_else(|| AppError::Invalid("Offset exceeds the export size.".into()))?;
        let mut file = File::open(storage::owned_path(
            &self.root.join("exports"),
            &export.path,
        )?)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut bytes = vec![0; remaining.min(max_bytes as u64) as usize];
        file.read_exact(&mut bytes)?;
        Ok((bytes, export.bytes))
    }

    pub(crate) fn clear_exports(&self, ids: &[String]) -> Result<()> {
        let mut exports = self.exports.lock().map_err(|_| {
            AppError::Unavailable("Export storage is unavailable. Restart TinySquosh.".into())
        })?;
        let keys: Vec<_> = exports
            .iter()
            .filter(|(_, export)| export.image_ids.iter().any(|id| ids.contains(id)))
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            if let Some(export) = exports.get(&key) {
                storage::remove_file(&self.root, &export.path)?;
            }
            exports.remove(&key);
        }
        Ok(())
    }

    pub fn save_export(&self, key: &str, destination: &Path) -> Result<()> {
        let export = self.export_path(key)?;
        let source = storage::owned_path(&self.root, &export.path)?;
        let mut source = File::open(source)?;
        // create_new enforces the original-file invariant even if a dialog or
        // caller accidentally chooses an existing file (including a symlink).
        let mut target = storage::create_private(destination)?;
        if let Err(error) = io::copy(&mut source, &mut target).and_then(|_| target.flush()) {
            drop(target);
            if let Err(cleanup) = fs::remove_file(destination) {
                tracing::warn!(%cleanup, "Could not remove an incomplete export");
            }
            return Err(error.into());
        }
        Ok(())
    }
}
