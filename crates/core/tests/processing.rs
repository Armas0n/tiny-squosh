use std::time::Duration;

use image::{ImageEncoder, RgbImage};
use tinysquosh_core::{
    domain::{EncodeSettings, ImageState, OutputFormat},
    engine::{Engine, ImportFile},
};

fn png() -> Vec<u8> {
    let image = RgbImage::from_fn(160, 96, |x, y| {
        image::Rgb([(x + y) as u8, (y * 2) as u8, 80])
    });
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(&image, 160, 96, image::ExtendedColorType::Rgb8)
        .unwrap();
    bytes
}

#[tokio::test]
async fn recompression_keeps_only_the_current_files_and_preserves_prepared_exports() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "versions",
            vec![ImportFile::new("art.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let id = &job.images[0].id;
    let wait = || engine.wait_for_job(&job.id, Duration::from_secs(10));
    wait().await.unwrap();
    let export = engine
        .prepare_export(std::slice::from_ref(id), false)
        .unwrap();
    let original_export = std::fs::read(&export.path).unwrap();
    for format in [OutputFormat::Jpeg, OutputFormat::Webp, OutputFormat::Png] {
        engine
            .apply(
                std::slice::from_ref(id),
                Some(&EncodeSettings {
                    format: Some(format),
                    ..Default::default()
                }),
            )
            .unwrap();
        let done = wait().await.unwrap();
        let image = &done.images[0];
        assert_eq!(image.status, ImageState::Ready);
        // Wait for the worker to release the lifecycle lock after publishing.
        engine
            .prepare_export(std::slice::from_ref(id), false)
            .unwrap();
        let files: std::collections::HashSet<_> =
            std::fs::read_dir(image.source_path.parent().unwrap())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
        assert_eq!(
            files,
            [
                image.source_path.clone(),
                image.output_path.clone().unwrap(),
                image.thumbnail_path.clone().unwrap()
            ]
            .into()
        );
    }
    assert_eq!(std::fs::read(export.path).unwrap(), original_export);
    engine.shutdown();
}

#[tokio::test]
async fn mixed_batch_persists_independent_failures_and_exports_only_ready_files() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "mixed",
            vec![
                ImportFile::new("hero.png", png()),
                ImportFile::new("hero.png", png()),
                ImportFile::new("notes.txt", b"unsupported".to_vec()),
            ],
            EncodeSettings::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    assert_eq!(done.status, "partial");
    assert_eq!(
        done.images
            .iter()
            .filter(|i| i.status == ImageState::Ready)
            .count(),
        2
    );
    assert!(done.images[2].error.as_ref().unwrap().contains("JPEG"));
    let export = engine
        .prepare_export(
            &done.images.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
            true,
        )
        .unwrap();
    assert_eq!(
        export.filenames,
        ["hero-optimized.png", "hero-optimized-2.png"]
    );
    assert_eq!(export.excluded, 1);
    let zip = zip::ZipArchive::new(std::fs::File::open(export.path).unwrap()).unwrap();
    assert_eq!(zip.len(), 2);
    assert_eq!(engine.store.jobs(false).unwrap().len(), 1);
    engine.shutdown();
}

#[tokio::test]
async fn draft_preview_leaves_applied_settings_and_other_images_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "draft",
            vec![
                ImportFile::new("one.png", png()),
                ImportFile::new("two.png", png()),
            ],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let draft = EncodeSettings {
        format: Some(OutputFormat::Jpeg),
        quality: Some(20),
        ..Default::default()
    };
    let preview = engine
        .preview(&done.images[0].id, draft.clone())
        .await
        .unwrap();
    assert_eq!(preview.format, OutputFormat::Jpeg);
    assert_eq!(engine.store.image(&done.images[0].id).unwrap().revision, 1);
    assert_eq!(engine.store.image(&done.images[1].id).unwrap().revision, 1);
    engine
        .apply(&[done.images[0].id.clone()], Some(&draft))
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    assert_eq!(done.images[0].revision, 2);
    assert_eq!(done.images[0].output_format, Some(OutputFormat::Jpeg));
    assert_eq!(done.images[1].revision, 1);
    assert_eq!(done.images[1].output_format, Some(OutputFormat::Png));
    engine.shutdown();
}

#[tokio::test]
async fn cancellation_is_idempotent_and_retry_does_not_duplicate_records() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    let job = engine
        .submit_bytes(
            "cancel",
            vec![ImportFile::new("image.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let ids = vec![job.images[0].id.clone()];
    engine.cancel(&ids).unwrap();
    engine.cancel(&ids).unwrap();
    assert_eq!(
        engine.store.image(&ids[0]).unwrap().status,
        ImageState::Cancelled
    );
    engine.apply(&ids, None).unwrap();
    engine.start();
    assert_eq!(
        engine
            .wait_for_job(&job.id, Duration::from_secs(10))
            .await
            .unwrap()
            .images
            .len(),
        1
    );
    engine.shutdown();
}

#[test]
fn a_second_process_cannot_recover_a_live_workspace_and_exports_never_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    assert!(Engine::open(dir.path()).is_err());
    let original = dir.path().join("original.png");
    std::fs::write(&original, png()).unwrap();
    assert!(engine.save_export("not-an-export", &original).is_err());
    assert_eq!(std::fs::read(&original).unwrap(), png());
}

#[tokio::test]
async fn removing_an_image_erases_its_saved_preview_and_managed_original() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "erase",
            vec![ImportFile::new("image.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let image = &done.images[0];
    let preview = engine.preview(&image.id, Default::default()).await.unwrap();
    let exported = engine
        .prepare_export(std::slice::from_ref(&image.id), true)
        .unwrap();
    engine.remove(std::slice::from_ref(&image.id)).unwrap();
    assert!(
        !preview.path.exists(),
        "erasure must include scratch previews"
    );
    assert!(!image.source_path.exists());
    assert!(!exported.path.exists());
    assert!(engine.export_path(&exported.key).is_err());
    assert!(engine.store.jobs(true).unwrap().is_empty());
    engine.shutdown();
}

#[cfg(unix)]
#[tokio::test]
async fn a_failed_delete_keeps_ownership_for_a_real_retry() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    let job = engine
        .submit_bytes(
            "delete-failure",
            vec![ImportFile::new("image.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let image = &job.images[0];
    let parent = image.source_path.parent().unwrap();
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o500)).unwrap();
    let removed = engine.remove(std::slice::from_ref(&image.id));
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(removed.is_err());
    assert!(
        engine.store.image(&image.id).is_ok(),
        "failed deletion must retain ownership evidence"
    );
    engine.remove(std::slice::from_ref(&image.id)).unwrap();
    assert!(!image.source_path.exists());
}

#[cfg(unix)]
#[test]
fn aggregate_path_limit_is_checked_before_reading_sources() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    let path = dir.path().join("large.jpg");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(32 * 1024 * 1024).unwrap();
    drop(file);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let imported = engine.import_paths(
        "large-batch",
        &vec![path.clone(); 100],
        Default::default(),
        "desktop",
        false,
    );
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(
        imported.is_err(),
        "metadata must reject an oversized batch before trying to read its files"
    );
    assert!(engine.store.jobs(true).unwrap().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn unreadable_export_does_not_leave_an_empty_user_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "export-failure",
            vec![ImportFile::new("image.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let export = engine
        .prepare_export(&[done.images[0].id.clone()], true)
        .unwrap();
    std::fs::set_permissions(&export.path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let destination = dir.path().join("chosen.zip");
    let saved = engine.save_export(&export.key, &destination);
    std::fs::set_permissions(&export.path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(saved.is_err());
    assert!(
        !destination.exists(),
        "failed source open must not create a destination"
    );
    engine.save_export(&export.key, &destination).unwrap();
    assert!(std::fs::read(&destination).unwrap().starts_with(b"PK"));
    let original = std::fs::read(&done.images[0].source_path).unwrap();
    assert!(
        engine
            .save_export(&export.key, &done.images[0].source_path)
            .is_err()
    );
    assert_eq!(
        std::fs::read(&done.images[0].source_path).unwrap(),
        original
    );
    engine.shutdown();
}

#[cfg(unix)]
#[tokio::test]
async fn cleanup_failure_neither_serves_stale_preview_nor_strands_applied_work() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "cleanup",
            vec![ImportFile::new("image.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let image = &done.images[0];
    let preview = engine.preview(&image.id, Default::default()).await.unwrap();
    let parent = image.source_path.parent().unwrap();
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o500)).unwrap();
    let applied = engine.apply(
        std::slice::from_ref(&image.id),
        Some(&EncodeSettings {
            format: Some(OutputFormat::Jpeg),
            quality: Some(50),
            ..Default::default()
        }),
    );
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(applied.is_err());
    assert!(
        engine
            .asset_path(&image.id, "preview", Some(&preview.key))
            .is_err()
    );
    let finished = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    assert_eq!(finished.images[0].status, ImageState::Ready);
    assert_eq!(finished.images[0].revision, 2);
    engine.remove(std::slice::from_ref(&image.id)).unwrap();
    assert!(!preview.path.exists());
    engine.shutdown();
}

#[cfg(unix)]
#[tokio::test]
async fn replacement_preview_cleanup_failure_remains_erasable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "replace-preview",
            vec![ImportFile::new("image.png", png())],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let image = &done.images[0];
    let preview = engine.preview(&image.id, Default::default()).await.unwrap();
    let parent = image.source_path.parent().unwrap();
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o500)).unwrap();
    let replacement = engine
        .preview(
            &image.id,
            EncodeSettings {
                format: Some(OutputFormat::Webp),
                ..Default::default()
            },
        )
        .await;
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(replacement.is_err());
    engine.remove(std::slice::from_ref(&image.id)).unwrap();
    assert!(!preview.path.exists());
    engine.shutdown();
}

#[cfg(unix)]
#[tokio::test]
async fn failure_to_unlink_one_preview_still_invalidates_the_entire_selection() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(dir.path()).unwrap();
    engine.start();
    let job = engine
        .submit_bytes(
            "multi-cleanup",
            vec![
                ImportFile::new("one.png", png()),
                ImportFile::new("two.png", png()),
            ],
            Default::default(),
            "desktop",
        )
        .unwrap();
    let done = engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let images = &done.images;
    let first = engine
        .preview(&images[0].id, Default::default())
        .await
        .unwrap();
    let second = engine
        .preview(&images[1].id, Default::default())
        .await
        .unwrap();
    let parent = images[0].source_path.parent().unwrap();
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o500)).unwrap();
    let ids: Vec<_> = images.iter().map(|image| image.id.clone()).collect();
    let applied = engine.apply(
        &ids,
        Some(&EncodeSettings {
            format: Some(OutputFormat::Jpeg),
            quality: Some(50),
            ..Default::default()
        }),
    );
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(applied.is_err());
    assert!(
        engine
            .asset_path(&images[0].id, "preview", Some(&first.key))
            .is_err()
    );
    assert!(
        engine
            .asset_path(&images[1].id, "preview", Some(&second.key))
            .is_err()
    );
    engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    engine.remove(&ids).unwrap();
    assert!(!first.path.exists());
    assert!(!second.path.exists());
    engine.shutdown();
}

#[tokio::test]
async fn export_download_resumes_at_the_same_offset_after_restart() {
    let workspace = tempfile::tempdir().unwrap();
    let engine = Engine::open(workspace.path()).unwrap();
    let job = engine
        .submit_bytes(
            "resume",
            vec![ImportFile::new("x.png", png())],
            Default::default(),
            "mcp",
        )
        .unwrap();
    engine.start();
    engine
        .wait_for_job(&job.id, Duration::from_secs(10))
        .await
        .unwrap();
    let ids = [job.images[0].id.clone()];
    let before = engine.prepare_export(&ids, false).unwrap();
    let expected = std::fs::read(&before.path).unwrap();
    let (mut downloaded, _) = engine.read_export_chunk(&before.key, 0, 7).unwrap();
    engine.shutdown();
    drop(engine);
    let engine = Engine::open(workspace.path()).unwrap();
    assert!(engine.export_path(&before.key).is_err());
    let after = engine.prepare_export(&ids, false).unwrap();
    assert_eq!(after.key, before.key);
    let (rest, size) = engine
        .read_export_chunk(&after.key, 7, Engine::MAX_CHUNK_BYTES)
        .unwrap();
    downloaded.extend(rest);
    assert_eq!(downloaded, expected);
    assert!(
        engine
            .read_export_chunk(&after.key, size, 1)
            .unwrap()
            .0
            .is_empty()
    );
}

#[test]
fn cancellation_is_not_mistaken_for_replayed_compression() {
    use tinysquosh_core::{error::AppError, model::ImageRevision};
    let workspace = tempfile::tempdir().unwrap();
    let engine = Engine::open(workspace.path()).unwrap();
    let job = engine
        .submit_bytes(
            "cancel",
            vec![ImportFile::new("x.png", png())],
            Default::default(),
            "mcp",
        )
        .unwrap();
    let image = &job.images[0];
    engine.cancel(std::slice::from_ref(&image.id)).unwrap();
    let selection = [ImageRevision {
        image_id: image.id.clone(),
        revision: image.revision,
    }];
    assert!(matches!(
        engine.recompress(&job.id, &selection, &image.settings),
        Err(AppError::Conflict(_))
    ));
    assert_eq!(
        engine.store.image(&image.id).unwrap().status,
        ImageState::Cancelled
    );
}
