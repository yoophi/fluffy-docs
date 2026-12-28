//! Reading and changing the Markdown files inside the registered directories.

use super::roots::Roots;
use crate::domain::{is_excluded, is_markdown, parse_link, split_wikilink_heading};
use serde::Serialize;
use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};
use unicode_normalization::UnicodeNormalization;

const MAX_BYTES: u64 = 4 * 1024 * 1024;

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

#[derive(Debug, Serialize)]
pub struct Document {
    pub path: String,
    pub text: String,
    /// Changes with the content; a writer proves with it which text it read.
    pub version: String,
}

/// The real path of a Markdown file, whether or not it exists yet.
fn markdown_path(roots: &Roots, path: &Path) -> Result<PathBuf, String> {
    let path = roots.resolve(path)?;
    if !is_markdown(&path) || path.is_dir() {
        return Err("마크다운 파일(.md, .markdown)만 다룹니다.".into());
    }
    Ok(path)
}

pub fn read(roots: &Roots, path: &Path) -> Result<Document, String> {
    let path = markdown_path(roots, path)?;
    let data = fs::metadata(&path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => "파일이 없어졌습니다.".to_owned(),
        _ => error.to_string(),
    })?;
    if data.len() > MAX_BYTES {
        return Err("4MB보다 큰 문서는 열지 않습니다.".into());
    }
    let bytes = fs::read(&path).map_err(|error| error.to_string())?;
    let version = version_of(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| "UTF-8 문서가 아닙니다.")?;
    Ok(Document {
        path: path.to_string_lossy().into_owned(),
        text,
        version,
    })
}

fn version_of(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

#[derive(Serialize)]
pub struct LinkTarget {
    pub path: String,
    pub heading: Option<String>,
}

/// Where a link written in the document `from` leads, or `None` when nothing in its directory matches.
pub fn resolve_link(roots: &Roots, from: &Path, href: &str) -> Result<Option<LinkTarget>, String> {
    let from = roots.resolve(from)?;
    let (path, heading) = parse_link(href);
    let found = match find(roots, &from, &path) {
        Some(found) => Some((found, heading)),
        None => split_wikilink_heading(&path)
            .and_then(|(note, heading)| Some((find(roots, &from, &note)?, Some(heading)))),
    };
    Ok(found.map(|(path, heading)| LinkTarget {
        path: path.to_string_lossy().into_owned(),
        heading,
    }))
}

/// First the path as written, then the nearest document whose path ends with it.
fn find(roots: &Roots, from: &Path, link: &str) -> Option<PathBuf> {
    let folder = from.parent()?;
    if let Ok(path) = roots.resolve(&folder.join(link)) {
        if path.is_dir() || (path.is_file() && is_markdown(&path)) {
            return Some(path);
        }
    }
    let mut wanted: Vec<String> = Path::new(link)
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(comparable(&name.to_string_lossy())),
            _ => None,
        })
        .collect();
    let name = wanted.last_mut()?;
    if !is_markdown(Path::new(name)) {
        name.push_str(".md");
    }
    let root = roots.root_of(from)?;
    walkdir::WalkDir::new(&root)
        .min_depth(1)
        .into_iter()
        .filter_entry(|item| !is_excluded(&item.file_name().to_string_lossy()))
        .flatten()
        .filter(|item| item.file_type().is_file())
        .map(|item| item.into_path())
        .filter(|path| {
            let mut parts = path.iter().rev();
            wanted.iter().rev().all(|name| {
                parts
                    .next()
                    .is_some_and(|part| comparable(&part.to_string_lossy()) == *name)
            })
        })
        .min_by_key(|path| (distance(folder, path), path.clone()))
}

/// Finder stores decomposed Hangul while people type it composed.
fn comparable(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// Folders to climb and descend from `folder` to `path`.
fn distance(folder: &Path, path: &Path) -> usize {
    let shared = folder.iter().zip(path).take_while(|(a, b)| a == b).count();
    folder.iter().count() + path.iter().count() - 2 * shared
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

    fn write(path: PathBuf, text: impl AsRef<[u8]>) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn follow(roots: &Roots, from: &Path, href: &str) -> Option<(PathBuf, Option<String>)> {
        let target = resolve_link(roots, from, href).unwrap()?;
        Some((target.path.into(), target.heading))
    }

    #[test]
    fn a_relative_link_wins_over_a_file_with_the_same_name() {
        let (_tmp, root, roots) = library();
        let from = write(root.join("x/a.md"), "");
        write(root.join("x/b.md"), "");
        let target = write(root.join("y/b.md"), "");
        assert_eq!(
            follow(&roots, &from, "../y/b.md#h"),
            Some((target, Some("h".into())))
        );
    }

    #[test]
    fn a_wikilink_finds_the_nearest_document_by_name() {
        let (_tmp, root, roots) = library();
        let from = write(root.join("x/a.md"), "");
        let far = write(root.join("y/z/b.md"), "");
        let near = write(root.join("x/sub/B.md"), "");
        write(root.join("node_modules/c.md"), "");
        assert_eq!(follow(&roots, &from, "./b.md"), Some((near, None)));
        assert_eq!(follow(&roots, &from, "./z%2Fb.md"), Some((far, None)));
        assert_eq!(follow(&roots, &from, "./c.md"), None);
    }

    #[test]
    fn a_wikilink_may_name_a_heading_and_a_file_name_may_hold_a_hash() {
        let (_tmp, root, roots) = library();
        let from = write(root.join("a.md"), "");
        let plain = write(root.join("b.md"), "");
        let sharp = write(root.join("C# 노트.md"), "");
        assert_eq!(
            follow(&roots, &from, "./b%23%EC%A0%9C%EB%AA%A9.md"),
            Some((plain, Some("제목".into())))
        );
        assert_eq!(
            follow(&roots, &from, "./C%23%20%EB%85%B8%ED%8A%B8.md"),
            Some((sharp, None))
        );
    }

    #[test]
    fn a_composed_link_finds_a_decomposed_file_name() {
        let (_tmp, root, roots) = library();
        let from = write(root.join("x/a.md"), "");
        let decomposed: String =
            unicode_normalization::UnicodeNormalization::nfd("한글.md").collect();
        assert_ne!(decomposed, "한글.md");
        let target = write(root.join("y").join(&decomposed), "");
        assert_eq!(
            follow(&roots, &from, "./%ED%95%9C%EA%B8%80.md"),
            Some((target.clone(), None))
        );
        assert_eq!(follow(&roots, &from, "../y/한글.md"), Some((target, None)));
    }

    #[test]
    fn links_never_leave_registered_directories() {
        let (tmp, root, roots) = library();
        let from = write(root.join("a.md"), "");
        write(tmp.path().join("out.md"), "");
        for href in ["../out.md", "../../etc/hosts", "/etc/hosts", "image.png"] {
            assert_eq!(follow(&roots, &from, href), None, "{href}");
        }
    }

    #[test]
    fn large_or_binary_files_are_refused() {
        let (_tmp, root, roots) = library();
        let good = write(root.join("a.md"), "# 제목");
        let first = read(&roots, &good).unwrap();
        assert_eq!(first.text, "# 제목");
        fs::write(&good, "# 다른 제목").unwrap();
        assert_ne!(read(&roots, &good).unwrap().version, first.version);
        let binary = write(root.join("b.md"), [0xff, 0xfe, 0x00]);
        assert!(read(&roots, &binary).unwrap_err().contains("UTF-8"));
        let large = write(root.join("c.md"), vec![b'a'; MAX_BYTES as usize + 1]);
        assert!(read(&roots, &large).unwrap_err().contains("4MB"));
        let other = write(root.join("d.txt"), "");
        assert!(read(&roots, &other).is_err());
    }

    #[test]
    fn a_document_that_is_gone_says_so() {
        let (_tmp, root, roots) = library();
        let error = read(&roots, &root.join("gone.md")).unwrap_err();
        assert_eq!(error, "파일이 없어졌습니다.");
    }
}
