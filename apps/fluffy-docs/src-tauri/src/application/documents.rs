//! Reading and changing the Markdown files inside the registered directories.

use super::roots::Roots;
use crate::domain::{is_excluded, is_markdown};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    /// Unix time in milliseconds.
    pub modified: u64,
    pub size: u64,
}

/// The folders and Markdown files directly inside a folder.
pub fn list(roots: &Roots, dir: &Path) -> Result<Vec<Entry>, String> {
    let dir = roots.resolve(dir)?;
    let mut entries = Vec::new();
    for item in fs::read_dir(&dir)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let path = item.path();
        let Ok(name) = item.file_name().into_string() else {
            continue;
        };
        let is_link = item.file_type().is_ok_and(|kind| kind.is_symlink());
        if is_excluded(&name) || (is_link && roots.resolve(&path).is_err()) {
            continue;
        }
        let Ok(data) = fs::metadata(&path) else {
            continue;
        };
        if !data.is_dir() && !is_markdown(&path) {
            continue;
        }
        let modified = data
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        entries.push(Entry {
            name,
            path: path.to_string_lossy().into_owned(),
            is_dir: data.is_dir(),
            modified: modified.map_or(0, |time| time.as_millis() as u64),
            size: data.len(),
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    pub fn library() -> (tempfile::TempDir, PathBuf, Roots) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("root");
        fs::create_dir(&root).unwrap();
        let roots = Roots::load(tmp.path().join("roots.json"));
        roots.add(vec![root.clone()]).unwrap();
        (tmp, root, roots)
    }

    fn names(roots: &Roots, dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = list(roots, dir)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn only_folders_and_markdown_are_listed() {
        let (_tmp, root, roots) = library();
        for file in ["a.md", "B.MARKDOWN", "c.txt", ".hidden.md", "md"] {
            fs::write(root.join(file), "12345").unwrap();
        }
        for dir in ["sub", ".hidden", "node_modules"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        assert_eq!(names(&roots, &root), ["B.MARKDOWN", "a.md", "sub"]);
        let entries = list(&roots, &root).unwrap();
        let file = entries.iter().find(|entry| entry.name == "a.md").unwrap();
        assert!(!file.is_dir && file.size == 5 && file.modified > 1_600_000_000_000);
        assert!(
            entries
                .iter()
                .find(|entry| entry.name == "sub")
                .unwrap()
                .is_dir
        );
    }

    #[test]
    fn links_that_leave_the_directory_are_not_listed() {
        let (tmp, root, roots) = library();
        fs::write(root.join("a.md"), "").unwrap();
        fs::write(tmp.path().join("out.md"), "").unwrap();
        std::os::unix::fs::symlink(tmp.path().join("out.md"), root.join("out.md")).unwrap();
        std::os::unix::fs::symlink(root.join("a.md"), root.join("in.md")).unwrap();
        assert_eq!(names(&roots, &root), ["a.md", "in.md"]);
    }
}
