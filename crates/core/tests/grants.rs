use tinysquosh_core::storage;

#[test]
fn a_regular_file_under_a_grant_can_be_read_on_this_platform() {
    let data = tempfile::tempdir().unwrap();
    let path = data.path().join("image.jpg");
    std::fs::write(&path, b"local image bytes").unwrap();
    let grants = vec![
        data.path()
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .to_string(),
    ];
    assert_eq!(
        storage::read_approved(&path, &grants).unwrap(),
        b"local image bytes"
    );
}

#[cfg(unix)]
#[test]
fn replacing_a_granted_root_with_a_symlink_does_not_grant_the_target() {
    use std::{fs, os::unix::fs::symlink};
    let data = tempfile::tempdir().unwrap();
    let root = data.path().join("photos");
    let outside = data.path().join("private");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("secret.jpg"), b"private bytes").unwrap();
    let grants = vec![root.canonicalize().unwrap().to_string_lossy().to_string()];
    fs::rename(&root, data.path().join("old-photos")).unwrap();
    symlink(&outside, &root).unwrap();
    assert!(storage::approved_file(&outside.join("secret.jpg"), &grants).is_err());
}
