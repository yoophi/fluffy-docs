pub mod watcher;
use objc2_foundation::{NSFileManager, NSURL};
use std::{
    ffi::CString,
    fs, io,
    io::Write,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
};

/// Replaces the file in one step, so a crash never leaves half a document.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("상위 폴더가 없습니다.")?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

/// What went wrong while making `path`, in the words of the app.
pub fn describe(error: io::Error, path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match error.kind() {
        io::ErrorKind::AlreadyExists => format!("이미 있습니다: {name}"),
        io::ErrorKind::CrossesDevices => "다른 디스크로는 옮길 수 없습니다.".into(),
        _ => error.to_string(),
    }
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

/// Renames without a moment in which another file could be replaced, unless `replace` is set.
/// shortcut: stays on one disk, copy and delete when directories on several disks are common.
pub fn rename(from: &Path, to: &Path, replace: bool) -> Result<(), String> {
    let c_path = |path: &Path| CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string());
    let (source, target) = (c_path(from)?, c_path(to)?);
    let flags = if replace { 0 } else { libc::RENAME_EXCL };
    // SAFETY: both arguments are NUL-terminated strings that outlive the call.
    if unsafe { libc::renamex_np(source.as_ptr(), target.as_ptr(), flags) } == 0 {
        return Ok(());
    }
    Err(describe(io::Error::last_os_error(), to))
}

pub fn trash(path: &Path) -> Result<(), String> {
    let url = NSURL::from_file_path(path).ok_or("경로가 올바르지 않습니다.")?;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| error.localizedDescription().to_string())
}
