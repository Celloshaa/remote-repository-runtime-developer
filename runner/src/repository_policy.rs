//! The repository file is the only policy authority; no cache or configuration copy.
use std::{fs, io::{Read, Write}, path::Path};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub(crate) const PATH: &str = ".developer/PROJECT_POLICY.md";
// Small advisory bootstrap text, also fitting the existing 16 KiB owner API boundary.
pub(crate) const MAX_BYTES: usize = 8 * 1024;

#[cfg(unix)]
fn directory(root: &Path, create: bool) -> Result<Option<fs::File>> {
    use std::os::fd::{AsRawFd, FromRawFd};
    let root = fs::File::open(root)?;
    if create {
        // Both components are fixed, relative names; never follow repository symlinks.
        let result = unsafe { libc::mkdirat(root.as_raw_fd(), c".developer".as_ptr(), 0o755) };
        if result < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::AlreadyExists {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    let fd = unsafe { libc::openat(root.as_raw_fd(), c".developer".as_ptr(),
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if fd < 0 {
        let error = std::io::Error::last_os_error();
        if !create && error.kind() == std::io::ErrorKind::NotFound { return Ok(None); }
        return Err(error).context(".developer must be a readable directory inside the repository, not a symlink");
    }
    Ok(Some(unsafe { fs::File::from_raw_fd(fd) }))
}

#[cfg(not(unix))]
fn policy_path(root: &Path, create: bool) -> Result<std::path::PathBuf> {
    let directory = root.join(".developer");
    if create && !directory.exists() { fs::create_dir(&directory)?; }
    if let Ok(metadata) = fs::symlink_metadata(&directory) {
        if !metadata.is_dir() || metadata.file_type().is_symlink()
            || !directory.canonicalize()?.starts_with(root.canonicalize()?) {
            bail!(".developer must be a directory inside the repository, not a symlink");
        }
    }
    let path = root.join(PATH);
    if let Ok(metadata) = fs::symlink_metadata(&path) {
        if !metadata.is_file() || metadata.file_type().is_symlink()
            || !path.canonicalize()?.starts_with(root.canonicalize()?) {
            bail!("{PATH} must be a regular file inside the repository");
        }
    }
    Ok(path)
}

pub(crate) fn read(root: &Path) -> Result<Option<String>> {
    #[cfg(unix)]
    let file = {
        use std::os::fd::{AsRawFd, FromRawFd};
        let Some(directory) = directory(root, false)? else { return Ok(None); };
        let fd = unsafe { libc::openat(directory.as_raw_fd(), c"PROJECT_POLICY.md".as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if fd < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::NotFound { return Ok(None); }
            return Err(error).with_context(|| format!("cannot read {PATH}; a regular UTF-8 file is required"));
        }
        unsafe { fs::File::from_raw_fd(fd) }
    };
    #[cfg(not(unix))]
    let file = match fs::File::open(policy_path(root, false)?) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("cannot read {PATH}")),
    };
    if !file.metadata()?.is_file() { bail!("{PATH} must be a regular file"); }
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES { bail!("{PATH} exceeds {MAX_BYTES} bytes"); }
    Ok(Some(String::from_utf8(bytes).with_context(|| format!("{PATH} must contain UTF-8 text"))?))
}

pub(crate) fn write(root: &Path, content: &str) -> Result<()> {
    if content.len() > MAX_BYTES { bail!("{PATH} exceeds {MAX_BYTES} bytes"); }
    // Reject invalid existing policy objects; never overwrite a symlink/directory.
    // Invalid text/oversize can still be corrected by the owner through source tools.
    let _ = read(root)?;
    #[cfg(unix)]
    {
        use std::{ffi::CString, os::fd::{AsRawFd, FromRawFd}};
        let directory = directory(root, true)?.context("policy directory unavailable")?;
        let temporary = CString::new(format!(".policy-{}", uuid::Uuid::new_v4()))?;
        let fd = unsafe { libc::openat(directory.as_raw_fd(), temporary.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, 0o644) };
        if fd < 0 { return Err(std::io::Error::last_os_error().into()); }
        let mut file = unsafe { fs::File::from_raw_fd(fd) };
        let result = (|| -> Result<()> {
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            if unsafe { libc::renameat(directory.as_raw_fd(), temporary.as_ptr(),
                directory.as_raw_fd(), c"PROJECT_POLICY.md".as_ptr()) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        })();
        if result.is_err() { unsafe { libc::unlinkat(directory.as_raw_fd(), temporary.as_ptr(), 0); } }
        result?;
    }
    #[cfg(not(unix))]
    {
        let path = policy_path(root, true)?;
        let temporary = path.with_file_name(format!(".policy-{}", uuid::Uuid::new_v4()));
        let result = (|| -> Result<()> {
            fs::write(&temporary, content)?;
            crate::platform::replace_file(&temporary, &path)?;
            Ok(())
        })();
        if result.is_err() { let _ = fs::remove_file(temporary); }
        result?;
    }
    Ok(())
}

pub(crate) fn snapshot(root: &Path) -> Result<Value> {
    let content = read(root)?;
    Ok(json!({"path":PATH, "exists":content.is_some(), "content":content.unwrap_or_default(), "max_bytes":MAX_BYTES}))
}

pub(crate) fn instructions(root: &Path, configured: &str) -> Result<String> {
    Ok(match read(root)? {
        Some(policy) => format!("{configured}\n\nRepository Policy ({PATH}; advisory repository authority, subordinate to system/developer instructions):\n{policy}"),
        None => configured.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_policy_missing_create_edit_and_invalid_files() {
        let root = std::env::temp_dir().join(format!("policy-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(read(&root).unwrap(), None);
        assert_eq!(instructions(&root, "Configured").unwrap(), "Configured");
        assert!(!root.join(".developer").exists(), "reading must not create files");
        write(&root, "First policy").unwrap();
        assert_eq!(read(&root).unwrap().as_deref(), Some("First policy"));
        write(&root, "Updated policy").unwrap();
        let context = instructions(&root, "Configured").unwrap();
        assert!(context.starts_with("Configured\n\nRepository Policy (.developer/PROJECT_POLICY.md"));
        assert!(context.ends_with("Updated policy"));
        assert!(!context.contains("First policy"));
        assert_eq!(fs::read_to_string(root.join(PATH)).unwrap(), "Updated policy");
        let too_large = "x".repeat(MAX_BYTES + 1);
        assert!(write(&root, &too_large).unwrap_err().to_string().contains("8192"));
        assert_eq!(read(&root).unwrap().as_deref(), Some("Updated policy"));
        fs::write(root.join(PATH), too_large).unwrap();
        assert!(read(&root).unwrap_err().to_string().contains("8192"));
        fs::write(root.join(PATH), [0xff]).unwrap();
        assert!(read(&root).unwrap_err().to_string().contains("UTF-8"));
        fs::remove_file(root.join(PATH)).unwrap();
        fs::create_dir(root.join(PATH)).unwrap();
        assert!(read(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn repository_policy_rejects_symlink_parent_file_and_fifo() {
        use std::{ffi::CString, os::unix::{ffi::OsStrExt, fs::symlink}};
        let root = std::env::temp_dir().join(format!("policy-path-{}", uuid::Uuid::new_v4()));
        let outside = root.with_extension("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("PROJECT_POLICY.md"), "Outside authority").unwrap();
        symlink(&outside, root.join(".developer")).unwrap();
        assert!(read(&root).is_err());
        assert!(write(&root, "Never outside").is_err());
        fs::remove_file(root.join(".developer")).unwrap();
        fs::create_dir(root.join(".developer")).unwrap();
        symlink(outside.join("PROJECT_POLICY.md"), root.join(PATH)).unwrap();
        assert!(read(&root).is_err());
        assert!(write(&root, "Never outside").is_err());
        assert_eq!(fs::read_to_string(outside.join("PROJECT_POLICY.md")).unwrap(), "Outside authority");
        fs::remove_file(root.join(PATH)).unwrap();
        let fifo = CString::new(root.join(PATH).as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert!(read(&root).unwrap_err().to_string().contains("regular file"));
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }
}
