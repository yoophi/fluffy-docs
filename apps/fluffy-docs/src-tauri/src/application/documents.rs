//! Reading and changing the Markdown files inside the registered directories.

use super::roots::Roots;
use crate::{
    domain::{is_excluded, is_markdown, parse_link, split_wikilink_heading, valid_name},
    infrastructure,
};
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

/// The path of an entry itself: a link stands for the link, not for the file it leads to.
fn entry_path(roots: &Roots, path: &Path) -> Result<PathBuf, String> {
    let real = roots.resolve(path)?;
    if roots.paths().iter().any(|root| root.starts_with(&real)) {
        return Err(
            "등록한 디렉터리는 이름을 바꾸거나 옮기거나 지울 수 없습니다. 설정에서 먼저 빼세요."
                .into(),
        );
    }
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err("파일이나 폴더가 아닙니다.".into());
    };
    let path = roots.resolve(parent)?.join(name);
    fs::symlink_metadata(&path).map_err(|_| "파일이 없어졌습니다.")?;
    Ok(path)
}

/// Gives an entry a new name in its folder. A document keeps its extension when the name lacks one.
pub fn rename(roots: &Roots, path: &Path, name: &str) -> Result<PathBuf, String> {
    valid_name(name)?;
    let from = entry_path(roots, path)?;
    let mut name = name.to_owned();
    if !from.is_dir() && !is_markdown(Path::new(&name)) {
        name = format!(
            "{name}.{}",
            from.extension().unwrap_or_default().to_string_lossy()
        );
        valid_name(&name)?;
    }
    relocate(&from, from.with_file_name(name))
}

/// Moves an entry to the full path `to`, whose folder must exist.
pub fn move_to(roots: &Roots, from: &Path, to: &Path) -> Result<PathBuf, String> {
    let from = entry_path(roots, from)?;
    let (Some(parent), Some(name)) = (to.parent(), to.file_name().and_then(|name| name.to_str()))
    else {
        return Err("옮길 곳의 경로가 올바르지 않습니다.".into());
    };
    valid_name(name)?;
    let to = roots.resolve(parent)?.join(name);
    if from.is_dir() {
        if to != from && to.starts_with(&from) {
            return Err("폴더를 자기 안으로 옮길 수 없습니다.".into());
        }
    } else if !is_markdown(&to) {
        return Err("마크다운 파일(.md, .markdown)만 다룹니다.".into());
    }
    relocate(&from, to)
}

fn relocate(from: &Path, to: PathBuf) -> Result<PathBuf, String> {
    if from == to {
        return Ok(to);
    }
    let same_name = |a: &Path, b: &Path| {
        let name =
            |path: &Path| comparable(&path.file_name().unwrap_or_default().to_string_lossy());
        a.parent() == b.parent() && name(a) == name(b)
    };
    // On a case-insensitive disk a file is in its own way when only the case of its name changes.
    let itself = same_name(from, &to) && infrastructure::same_file(from, &to);
    infrastructure::rename(from, &to, itself)?;
    Ok(to)
}

pub fn create_folder(roots: &Roots, parent: &Path, name: &str) -> Result<PathBuf, String> {
    valid_name(name)?;
    let path = roots.resolve(parent)?.join(name);
    fs::create_dir(&path).map_err(|error| infrastructure::describe(error, &path))?;
    Ok(path)
}

pub fn trash(roots: &Roots, path: &Path) -> Result<(), String> {
    infrastructure::trash(&entry_path(roots, path)?)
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

    #[test]
    fn renaming_never_replaces_another_file() {
        let (_tmp, root, roots) = library();
        let a = write(root.join("a.md"), "a");
        let b = write(root.join("sub/b.md"), "b");
        write(root.join("b.md"), "other");
        assert!(rename(&roots, &a, "b.md")
            .unwrap_err()
            .contains("이미 있습니다"));
        assert!(move_to(&roots, &b, &root.join("b.md"))
            .unwrap_err()
            .contains("이미 있습니다"));
        assert!(create_folder(&roots, &root, "sub")
            .unwrap_err()
            .contains("이미 있습니다"));
        let text = |path: &Path| fs::read_to_string(path).unwrap();
        assert_eq!(
            (text(&a), text(&b), text(&root.join("b.md"))),
            ("a".into(), "b".into(), "other".into())
        );
    }

    #[test]
    fn only_the_letter_case_can_change() {
        let (_tmp, root, roots) = library();
        let note = write(root.join("Note.md"), "");
        rename(&roots, &note, "note.md").unwrap();
        assert_eq!(names(&roots, &root), ["note.md"]);
    }

    #[test]
    fn a_hard_link_is_another_file() {
        let (_tmp, root, roots) = library();
        let a = write(root.join("a.md"), "");
        fs::hard_link(&a, root.join("b.md")).unwrap();
        assert!(rename(&roots, &a, "b.md")
            .unwrap_err()
            .contains("이미 있습니다"));
    }

    #[test]
    fn a_document_keeps_its_markdown_extension() {
        let (_tmp, root, roots) = library();
        let a = write(root.join("a.md"), "");
        let b = rename(&roots, &a, "b").unwrap();
        assert_eq!(b, root.join("b.md"));
        assert_eq!(rename(&roots, &b, "c.txt").unwrap(), root.join("c.txt.md"));
        for name in ["", " ", ".x.md", "a/b.md", "a:b.md", &"가".repeat(90)] {
            assert!(
                rename(&roots, &root.join("c.txt.md"), name).is_err(),
                "{name}"
            );
        }
        assert!(create_folder(&roots, &root, "node_modules").is_err());
        assert!(move_to(&roots, &root.join("c.txt.md"), &root.join("c.txt")).is_err());
    }

    #[test]
    fn a_folder_cannot_move_into_itself() {
        let (_tmp, root, roots) = library();
        let inner = write(root.join("x/y/a.md"), "")
            .parent()
            .unwrap()
            .to_owned();
        assert!(move_to(&roots, &root.join("x"), &inner.join("x")).is_err());
        assert_eq!(
            move_to(&roots, &inner, &root.join("y")).unwrap(),
            root.join("y")
        );
        assert!(root.join("y/a.md").is_file());
    }

    #[test]
    fn a_registered_directory_cannot_be_renamed_moved_or_trashed() {
        let (_tmp, root, roots) = library();
        let nested = root.join("x/nested");
        fs::create_dir_all(&nested).unwrap();
        roots.add(vec![nested.clone()]).unwrap();
        // Neither can a folder that holds one.
        for dir in [&root, &nested, &root.join("x")] {
            assert!(rename(&roots, dir, "z").is_err());
            assert!(move_to(&roots, dir, &root.join("z")).is_err());
            assert!(trash(&roots, dir).is_err());
            assert!(dir.is_dir());
        }
    }

    #[test]
    fn a_link_is_renamed_instead_of_its_target() {
        let (_tmp, root, roots) = library();
        let target = write(root.join("a.md"), "");
        std::os::unix::fs::symlink(&target, root.join("link.md")).unwrap();
        rename(&roots, &root.join("link.md"), "other.md").unwrap();
        assert_eq!(names(&roots, &root), ["a.md", "other.md"]);
    }
}
