use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use crate::{
    domain::MAX_FILE_BYTES,
    error::{AppError, Result},
};

pub fn private_dir(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    Ok(())
}

pub fn create_private(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = create_private(path)?;
    file.write_all(bytes)?;
    Ok(())
}

pub fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    read_file_bounded(file)
}

fn read_file_bounded(file: File) -> Result<Vec<u8>> {
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(AppError::Invalid("Choose a regular image file.".into()));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(AppError::Invalid(
            "File exceeds the 32 MiB per-image limit.".into(),
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AppError::Invalid(
            "File exceeds the 32 MiB per-image limit.".into(),
        ));
    }
    Ok(bytes)
}

pub fn owned_path(root: &Path, path: &Path) -> Result<PathBuf> {
    let canonical = path.canonicalize()?;
    if canonical == root || !canonical.starts_with(root) {
        return Err(AppError::AccessDenied);
    }
    Ok(canonical)
}

pub fn atomic_write(root: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or(AppError::AccessDenied)?;
    owned_path(root, parent)?;
    let temporary = parent.join(format!("{}.tmp", uuid::Uuid::new_v4()));
    write_new(&temporary, bytes)?;
    if let Err(error) = fs::rename(&temporary, path) {
        if let Err(cleanup) = fs::remove_file(&temporary) {
            tracing::warn!(%cleanup, "Could not remove a temporary image");
        }
        return Err(error.into());
    }
    Ok(())
}

pub fn remove_file(root: &Path, path: &Path) -> Result<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    let path = owned_path(root, path)?;
    fs::remove_file(path)?;
    Ok(())
}

pub fn approved_file(path: &Path, roots: &[String]) -> Result<PathBuf> {
    let path = path.canonicalize().map_err(|_| AppError::AccessDenied)?;
    if !path.is_file() {
        return Err(AppError::AccessDenied);
    }
    if path_is_granted(&path, roots) {
        return Ok(path);
    }
    Err(AppError::AccessDenied)
}

fn path_is_granted(path: &Path, roots: &[String]) -> bool {
    for root in roots {
        let granted = Path::new(root);
        if let Ok(current) = granted.canonicalize()
            && current == granted
            && path != granted
            && path.starts_with(granted)
        {
            return true;
        }
    }
    false
}

pub fn read_approved(path: &Path, roots: &[String]) -> Result<Vec<u8>> {
    let path = approved_file(path, roots)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(|_| AppError::AccessDenied)?;
    read_opened_approved(file, roots)
}

fn read_opened_approved(file: File, roots: &[String]) -> Result<Vec<u8>> {
    // Authorize the object that was actually opened. Checking a pathname alone
    // leaves a symlink replacement window between validation and open().
    let actual = opened_path(&file)?;
    // The kernel-reported path is already resolved. Resolving it again could
    // follow a replacement symlink and authorize a different object.
    if !path_is_granted(&actual, roots) {
        return Err(AppError::AccessDenied);
    }
    read_file_bounded(file)
}

#[cfg(target_os = "linux")]
fn opened_path(file: &File) -> Result<PathBuf> {
    use std::os::fd::AsRawFd;
    Ok(fs::read_link(format!(
        "/proc/self/fd/{}",
        file.as_raw_fd()
    ))?)
}

#[cfg(target_os = "macos")]
fn opened_path(file: &File) -> Result<PathBuf> {
    use std::{
        ffi::{CStr, OsString},
        os::{fd::AsRawFd, unix::ffi::OsStringExt},
    };
    let mut buffer = [0 as libc::c_char; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH writes at most PATH_MAX bytes to this live buffer. The
    // descriptor belongs to file and remains open for this entire call.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, buffer.as_mut_ptr()) } == -1 {
        return Err(AppError::AccessDenied);
    }
    // SAFETY: successful F_GETPATH returns a NUL-terminated absolute path.
    let bytes = unsafe { CStr::from_ptr(buffer.as_ptr()) }
        .to_bytes()
        .to_vec();
    Ok(PathBuf::from(OsString::from_vec(bytes)))
}

#[cfg(windows)]
fn opened_path(file: &File) -> Result<PathBuf> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, io::AsRawHandle},
    };
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut buffer = vec![0u16; 32768];
    // SAFETY: file owns a live HANDLE; buffer is writable for the supplied count.
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            0,
        )
    } as usize;
    if length == 0 || length >= buffer.len() {
        return Err(AppError::AccessDenied);
    }
    Ok(PathBuf::from(OsString::from_wide(&buffer[..length])))
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn a_kernel_reported_outside_path_never_follows_a_replacement_alias() {
        use super::*;
        use std::os::unix::fs::symlink;
        let data = tempfile::tempdir().unwrap();
        let root = data.path().join("photos");
        fs::create_dir(&root).unwrap();
        let target = root.join("public.jpg");
        fs::write(&target, b"public").unwrap();
        let outside = data.path().join("secret (deleted)");
        symlink(target, &outside).unwrap();
        let roots = vec![root.canonicalize().unwrap().to_string_lossy().to_string()];
        assert!(!path_is_granted(&outside, &roots));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_deleted_outside_handle_cannot_be_authorized_by_a_spoofed_proc_path() {
        use super::*;
        use std::os::unix::fs::symlink;
        let data = tempfile::tempdir().unwrap();
        let root = data.path().join("photos");
        fs::create_dir(&root).unwrap();
        let target = root.join("public.jpg");
        fs::write(&target, b"public").unwrap();
        let secret = data.path().join("secret");
        fs::write(&secret, b"private").unwrap();
        let handle = File::open(&secret).unwrap();
        fs::remove_file(&secret).unwrap();
        symlink(target, data.path().join("secret (deleted)")).unwrap();
        let roots = vec![root.canonicalize().unwrap().to_string_lossy().to_string()];
        assert!(read_opened_approved(handle, &roots).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn an_opened_handle_is_denied_after_a_checked_parent_is_replaced() {
        use super::*;
        use std::os::unix::fs::symlink;
        let data = tempfile::tempdir().unwrap();
        let root = data.path().join("photos");
        let nested = root.join("nested");
        let outside = data.path().join("private");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(nested.join("image.jpg"), b"public").unwrap();
        fs::write(outside.join("image.jpg"), b"private").unwrap();
        let roots = vec![root.canonicalize().unwrap().to_string_lossy().to_string()];
        let checked = approved_file(&nested.join("image.jpg"), &roots).unwrap();
        fs::rename(&nested, root.join("old-nested")).unwrap();
        symlink(&outside, &nested).unwrap();
        let file = File::open(checked).unwrap();
        assert!(read_opened_approved(file, &roots).is_err());
    }
}
