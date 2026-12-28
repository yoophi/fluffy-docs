pub mod watcher;
use objc2_foundation::{NSFileManager, NSURL};
use std::{
    ffi::CString,
    fs, io,
    io::Write,
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, PermissionsExt},
    },
    path::Path,
};

/// Replaces the file in one step, so a crash never leaves half a document.
/// Its permissions, Finder tags and other attributes stay.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    successor(path, bytes)?
        .persist(path)
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// A temporary file next to `path` that can take its place.
fn successor(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, String> {
    let tmp = temporary(path, bytes)?;
    if let Ok(data) = fs::metadata(path) {
        let (source, target) = (c_path(path)?, c_path(tmp.path())?);
        // SAFETY: both paths are NUL-terminated strings that outlive the call; no state is passed.
        let copied = unsafe {
            libc::copyfile(
                source.as_ptr(),
                target.as_ptr(),
                std::ptr::null_mut(),
                libc::COPYFILE_ACL | libc::COPYFILE_XATTR,
            )
        };
        if copied != 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        fs::set_permissions(tmp.path(), data.permissions()).map_err(|e| e.to_string())?;
    }
    Ok(tmp)
}

/// Like `write_bytes`, but only while the file still holds what `expected` accepts; false otherwise.
/// The two files trade places and the old one is checked afterwards, so a save by another app
/// cannot slip in between the check and the change.
pub fn replace(
    path: &Path,
    bytes: &[u8],
    expected: impl Fn(&[u8]) -> bool,
) -> Result<bool, String> {
    let tmp = successor(path, bytes)?;
    match swap(tmp.path(), path) {
        Ok(()) => {}
        // shortcut: disks without swap (exFAT, network) keep a tiny gap here, lock the file if that ever bites.
        Err(error) if error.raw_os_error() == Some(libc::ENOTSUP) => {
            let same = expected(&fs::read(path).map_err(|e| e.to_string())?);
            if same {
                tmp.persist(path).map_err(|e| e.to_string())?;
            }
            return Ok(same);
        }
        Err(error) => return Err(describe(error, path)),
    }
    if fs::read(tmp.path()).is_ok_and(|old| expected(&old)) {
        return Ok(true);
    }
    // Dropping the temporary file deletes it, so the other text has to leave it first.
    if let Err(error) = swap(tmp.path(), path) {
        let kept = tmp.keep().map_err(|e| e.to_string())?.1;
        return Err(format!("{error}: {}", kept.display()));
    }
    Ok(false)
}

fn swap(a: &Path, b: &Path) -> io::Result<()> {
    let (a, b) = (
        CString::new(a.as_os_str().as_bytes())?,
        CString::new(b.as_os_str().as_bytes())?,
    );
    // SAFETY: both arguments are NUL-terminated strings that outlive the call.
    match unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Like `write_bytes`, for a file that must not exist yet.
pub fn create(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let result = temporary(path, bytes)?.persist_noclobber(path);
    result.map_err(|e| describe(e.error, path)).map(|_| ())
}

fn temporary(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, String> {
    let parent = path.parent().ok_or("상위 폴더가 없습니다.")?;
    let mut tmp = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(parent)
        .map_err(|e| e.to_string())?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    Ok(tmp)
}

fn c_path(path: &Path) -> Result<CString, String> {
    CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())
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

/// The Agentic Workbench server binary: explicit path, next to this app, the vendored dev build, then the installed app.
pub fn server_executable() -> std::path::PathBuf {
    let discovered = workbench_desktop_client::discover_server_executable(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/agentic-workspace/target"),
    );
    if discovered.is_file() || std::env::var_os("AW_WORKBENCH_SERVER_PATH").is_some() {
        return discovered;
    }
    let installed =
        Path::new("/Applications/Agentic Workbench.app/Contents/MacOS/agentic-workbench-server");
    if installed.is_file() {
        installed.into()
    } else {
        discovered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_saved_by_someone_else_in_the_meantime_is_not_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.md");
        fs::write(&path, "one").unwrap();
        assert!(replace(&path, b"two", |old| old == b"one").unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert!(!replace(&path, b"three", |old| old == b"one").unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_replaced_file_keeps_its_permissions_and_finder_tags() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.md");
        fs::write(&path, "one").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).unwrap();
        let tag = |args: &[&str]| {
            std::process::Command::new("xattr")
                .args(args)
                .arg(&path)
                .output()
                .unwrap()
                .stdout
        };
        tag(&["-w", "com.yoophi.test", "tag"]);
        write_bytes(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o664
        );
        assert_eq!(tag(&["-p", "com.yoophi.test"]), b"tag\n");

        let new = tmp.path().join("b.md");
        write_bytes(&new, b"").unwrap();
        assert_eq!(
            fs::metadata(&new).unwrap().permissions().mode() & 0o777,
            0o644
        );
    }
}
