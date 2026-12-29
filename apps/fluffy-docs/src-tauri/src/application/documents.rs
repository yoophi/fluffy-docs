//! Reading and changing the documents inside the registered directories.

use super::{
    hidden::{self, Hidden},
    roots::Roots,
};
use crate::{
    domain::{is_document, is_excluded, is_html, parse_link, split_wikilink_heading, valid_name},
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
    pub hidden: bool,
}

/// The folders and documents directly inside a folder.
pub fn list(roots: &Roots, dir: &Path) -> Result<Vec<Entry>, String> {
    let dir = roots.resolve(dir)?;
    let hidden = Hidden::of(&roots.root_of(&dir).unwrap_or_default());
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
        if !data.is_dir() && !is_document(&path) {
            continue;
        }
        let modified = data
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        entries.push(Entry {
            name,
            hidden: hidden.contains(&path, data.is_dir()),
            path: path.to_string_lossy().into_owned(),
            is_dir: data.is_dir(),
            modified: modified.map_or(0, |time| time.as_millis() as u64),
            size: data.len(),
        });
    }
    Ok(entries)
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct Document {
    pub path: String,
    pub text: String,
    /// Changes with the content; a writer proves with it which text it read.
    pub version: String,
}

/// The real path of a document, whether or not it exists yet.
fn document_path(roots: &Roots, path: &Path) -> Result<PathBuf, String> {
    let path = roots.resolve(path)?;
    if !is_document(&path) || path.is_dir() {
        return Err("마크다운(.md, .markdown)과 HTML(.html, .htm) 파일만 다룹니다.".into());
    }
    Ok(path)
}

pub fn read(roots: &Roots, path: &Path) -> Result<Document, String> {
    let path = document_path(roots, path)?;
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

pub fn version_of(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

#[derive(Serialize)]
pub struct LinkTarget {
    pub path: String,
    pub heading: Option<String>,
}

/// The documents of a directory, gathered once however many links are looked up.
type Files = std::cell::OnceCell<Vec<PathBuf>>;

/// Where a link written in the document `from` leads, or `None` when nothing in its directory matches.
pub fn resolve_link(roots: &Roots, from: &Path, href: &str) -> Result<Option<LinkTarget>, String> {
    let from = roots.resolve(from)?;
    let (path, heading) = parse_link(href);
    Ok(locate(roots, &from, &path, heading, &Files::new()))
}

fn locate(
    roots: &Roots,
    from: &Path,
    path: &str,
    heading: Option<String>,
    files: &Files,
) -> Option<LinkTarget> {
    let (path, heading) = match find(roots, from, path, files) {
        Some(found) => (found, heading),
        None => {
            let (note, heading) = split_wikilink_heading(path)?;
            (find(roots, from, &note, files)?, Some(heading))
        }
    };
    Some(LinkTarget {
        path: path.to_string_lossy().into_owned(),
        heading,
    })
}

/// First the path as written, then the nearest document whose path ends with it.
fn find(roots: &Roots, from: &Path, link: &str, files: &Files) -> Option<PathBuf> {
    let folder = from.parent()?;
    if let Ok(path) = roots.resolve(&folder.join(link)) {
        if path.is_dir() || (path.is_file() && is_document(&path)) {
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
    if !is_document(Path::new(name)) {
        name.push_str(".md");
    }
    let root = roots.root_of(from)?;
    files
        .get_or_init(|| documents_in(&root))
        .iter()
        .filter(|path| {
            let mut parts = path.iter().rev();
            wanted.iter().rev().all(|name| {
                parts
                    .next()
                    .is_some_and(|part| comparable(&part.to_string_lossy()) == *name)
            })
        })
        .min_by_key(|path| (distance(folder, path), *path))
        .cloned()
}

fn documents_in(root: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(root)
        .min_depth(1)
        .into_iter()
        .filter_entry(|item| !is_excluded(&item.file_name().to_string_lossy()))
        .flatten()
        .filter(|item| item.file_type().is_file() && is_document(item.path()))
        .map(|item| item.into_path())
        .collect()
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Link {
    /// As written, without the display text of a wikilink.
    pub link: String,
    /// The document or folder it leads to, or `None` when it is broken.
    pub path: Option<String>,
    pub heading: Option<String>,
}

/// The links of a Markdown document to other documents. Web links, images and links within it are left out.
pub fn links(roots: &Roots, from: &Path, text: &str) -> Vec<Link> {
    use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
    if is_html(from) {
        return Vec::new();
    }
    let files = Files::new();
    let mut links = Vec::new();
    for event in Parser::new_ext(text, Options::all()) {
        let Event::Start(Tag::Link {
            link_type,
            dest_url,
            ..
        }) = event
        else {
            continue;
        };
        let wiki = matches!(link_type, LinkType::WikiLink { .. });
        let (link, path, heading) = if wiki {
            let note = dest_url.trim();
            let path = if is_document(Path::new(note)) {
                note.into()
            } else {
                format!("{note}.md")
            };
            (format!("[[{note}]]"), path, None)
        } else {
            let (path, heading) = parse_link(&dest_url);
            (dest_url.to_string(), path, heading)
        };
        let elsewhere = !wiki
            && link
                .split(['/', '#'])
                .next()
                .is_some_and(|start| start.contains(':'));
        if elsewhere || path.is_empty() || link_type == LinkType::Email {
            continue;
        }
        let target = locate(roots, from, &path, heading, &files);
        let (path, heading) =
            target.map_or((None, None), |target| (Some(target.path), target.heading));
        links.push(Link {
            link,
            path,
            heading,
        });
    }
    links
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

/// Writes a whole document. Without `expected`, the version that was read, it must not exist yet.
pub fn write(
    roots: &Roots,
    path: &Path,
    text: &str,
    expected: Option<&str>,
) -> Result<Document, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err("4MB보다 큰 문서는 쓰지 않습니다.".into());
    }
    let path = match expected {
        Some(version) => {
            let current = read(roots, path)?;
            check_version(&current, version)?;
            PathBuf::from(current.path)
        }
        None => {
            ensure_parent(roots, path)?;
            let path = document_path(roots, path)?;
            valid_name(&path.file_name().unwrap_or_default().to_string_lossy())?;
            path
        }
    };
    match expected {
        Some(version) => {
            if !infrastructure::replace(&path, text.as_bytes(), |old| version_of(old) == version)? {
                return Err(CHANGED.into());
            }
        }
        None => infrastructure::create(&path, text.as_bytes())?,
    }
    Ok(Document {
        path: path.to_string_lossy().into_owned(),
        text: text.to_owned(),
        version: version_of(text.as_bytes()),
    })
}

/// Replaces the one place where `old` occurs.
pub fn edit(
    roots: &Roots,
    path: &Path,
    old: &str,
    new: &str,
    expected: &str,
) -> Result<Document, String> {
    let current = read(roots, path)?;
    check_version(&current, expected)?;
    match current.text.matches(old).count() {
        _ if old.is_empty() => Err("바꿀 부분이 비어 있습니다.".into()),
        0 => Err("바꿀 부분을 찾지 못했습니다.".into()),
        1 => write(
            roots,
            path,
            &current.text.replacen(old, new, 1),
            Some(expected),
        ),
        count => Err(format!(
            "바꿀 부분이 {count}곳에 있습니다. 앞뒤 내용을 더 넣어 한 곳만 가리키세요."
        )),
    }
}

const CHANGED: &str = "문서가 그 사이 바뀌었습니다. 다시 읽고 고치세요.";

pub fn check_version(current: &Document, expected: &str) -> Result<(), String> {
    if current.version != expected {
        return Err(CHANGED.into());
    }
    Ok(())
}

/// Makes the missing folders above `path`, which must stay inside a registered directory.
pub fn ensure_parent(roots: &Roots, path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("경로가 올바르지 않습니다.")?;
    let existing = parent
        .ancestors()
        .find(|folder| folder.is_dir())
        .ok_or("경로가 올바르지 않습니다.")?;
    let base = roots.resolve(existing)?;
    let missing = parent
        .strip_prefix(existing)
        .map_err(|error| error.to_string())?;
    for part in missing.components() {
        match part {
            Component::Normal(name) => valid_name(&name.to_string_lossy())?,
            _ => return Err("경로가 올바르지 않습니다.".into()),
        }
    }
    fs::create_dir_all(base.join(missing)).map_err(|error| error.to_string())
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
    if !from.is_dir() && !is_document(Path::new(&name)) {
        name = format!(
            "{name}.{}",
            from.extension().unwrap_or_default().to_string_lossy()
        );
        valid_name(&name)?;
    }
    relocate(roots, &from, from.with_file_name(name))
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
    } else if !is_document(&to) {
        return Err("마크다운(.md, .markdown)과 HTML(.html, .htm) 파일만 다룹니다.".into());
    }
    relocate(roots, &from, to)
}

fn relocate(roots: &Roots, from: &Path, to: PathBuf) -> Result<PathBuf, String> {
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
    // The entry has moved, so a problem here must not read as a failed move. At worst it shows again.
    if let Err(error) = hidden::follow(roots, from, &to) {
        eprintln!("Could not keep {} hidden: {error}", to.display());
    }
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
pub mod tests {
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
    fn html_is_a_document_like_markdown() {
        let (_tmp, root, roots) = library();
        write_file(root.join("a.md"), "[page](sub/page.html) [[page]]");
        let page = write_file(root.join("sub/page.html"), "<p>[no](link.md)</p>");
        write_file(root.join("sub/B.HTM"), "");
        assert_eq!(names(&roots, &root.join("sub")), ["B.HTM", "page.html"]);
        let found = follow(&roots, &root.join("a.md"), "sub/page.html");
        assert_eq!(found, Some((page.clone(), None)));
        assert_eq!(
            follow(&roots, &root.join("a.md"), "page.html").unwrap().0,
            page
        );
        // What looks like Markdown in a page is not a link.
        assert!(links(&roots, &page, "[no](link.md)").is_empty());
        let renamed = rename(&roots, &page, "new").unwrap();
        assert_eq!(renamed, root.join("sub/new.html"));
        let renamed = rename(&roots, &renamed, "other.html").unwrap();
        assert_eq!(renamed, root.join("sub/other.html"));
        assert_eq!(
            move_to(&roots, &renamed, &root.join("top.html")).unwrap(),
            root.join("top.html")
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

    fn write_file(path: PathBuf, text: impl AsRef<[u8]>) -> PathBuf {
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
        let from = write_file(root.join("x/a.md"), "");
        write_file(root.join("x/b.md"), "");
        let target = write_file(root.join("y/b.md"), "");
        assert_eq!(
            follow(&roots, &from, "../y/b.md#h"),
            Some((target, Some("h".into())))
        );
    }

    #[test]
    fn a_wikilink_finds_the_nearest_document_by_name() {
        let (_tmp, root, roots) = library();
        let from = write_file(root.join("x/a.md"), "");
        let far = write_file(root.join("y/z/b.md"), "");
        let near = write_file(root.join("x/sub/B.md"), "");
        write_file(root.join("node_modules/c.md"), "");
        assert_eq!(follow(&roots, &from, "./b.md"), Some((near, None)));
        assert_eq!(follow(&roots, &from, "./z%2Fb.md"), Some((far, None)));
        assert_eq!(follow(&roots, &from, "./c.md"), None);
    }

    #[test]
    fn a_wikilink_may_name_a_heading_and_a_file_name_may_hold_a_hash() {
        let (_tmp, root, roots) = library();
        let from = write_file(root.join("a.md"), "");
        let plain = write_file(root.join("b.md"), "");
        let sharp = write_file(root.join("C# 노트.md"), "");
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
        let from = write_file(root.join("x/a.md"), "");
        let decomposed: String =
            unicode_normalization::UnicodeNormalization::nfd("한글.md").collect();
        assert_ne!(decomposed, "한글.md");
        let target = write_file(root.join("y").join(&decomposed), "");
        assert_eq!(
            follow(&roots, &from, "./%ED%95%9C%EA%B8%80.md"),
            Some((target.clone(), None))
        );
        assert_eq!(follow(&roots, &from, "../y/한글.md"), Some((target, None)));
    }

    #[test]
    fn links_never_leave_registered_directories() {
        let (tmp, root, roots) = library();
        let from = write_file(root.join("a.md"), "");
        write_file(tmp.path().join("out.md"), "");
        for href in ["../out.md", "../../etc/hosts", "/etc/hosts", "image.png"] {
            assert_eq!(follow(&roots, &from, href), None, "{href}");
        }
    }

    #[test]
    fn large_or_binary_files_are_refused() {
        let (_tmp, root, roots) = library();
        let good = write_file(root.join("a.md"), "# 제목");
        let first = read(&roots, &good).unwrap();
        assert_eq!(first.text, "# 제목");
        fs::write(&good, "# 다른 제목").unwrap();
        assert_ne!(read(&roots, &good).unwrap().version, first.version);
        let binary = write_file(root.join("b.md"), [0xff, 0xfe, 0x00]);
        assert!(read(&roots, &binary).unwrap_err().contains("UTF-8"));
        let large = write_file(root.join("c.md"), vec![b'a'; MAX_BYTES as usize + 1]);
        assert!(read(&roots, &large).unwrap_err().contains("4MB"));
        let other = write_file(root.join("d.txt"), "");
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
        let a = write_file(root.join("a.md"), "a");
        let b = write_file(root.join("sub/b.md"), "b");
        write_file(root.join("b.md"), "other");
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
        let note = write_file(root.join("Note.md"), "");
        rename(&roots, &note, "note.md").unwrap();
        assert_eq!(names(&roots, &root), ["note.md"]);
    }

    #[test]
    fn a_hard_link_is_another_file() {
        let (_tmp, root, roots) = library();
        let a = write_file(root.join("a.md"), "");
        fs::hard_link(&a, root.join("b.md")).unwrap();
        assert!(rename(&roots, &a, "b.md")
            .unwrap_err()
            .contains("이미 있습니다"));
    }

    #[test]
    fn a_document_keeps_its_markdown_extension() {
        let (_tmp, root, roots) = library();
        let a = write_file(root.join("a.md"), "");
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
        let inner = write_file(root.join("x/y/a.md"), "")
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
        let target = write_file(root.join("a.md"), "");
        std::os::unix::fs::symlink(&target, root.join("link.md")).unwrap();
        rename(&roots, &root.join("link.md"), "other.md").unwrap();
        assert_eq!(names(&roots, &root), ["a.md", "other.md"]);
    }

    #[test]
    fn a_stale_version_is_refused() {
        let (_tmp, root, roots) = library();
        let a = write_file(root.join("a.md"), "one");
        let first = read(&roots, &a).unwrap().version;
        let second = write(&roots, &a, "two", Some(&first)).unwrap();
        assert_eq!(
            (second.text.as_str(), &read(&roots, &a).unwrap().version),
            ("two", &second.version)
        );
        assert!(write(&roots, &a, "three", Some(&first)).is_err());
        assert!(edit(&roots, &a, "two", "three", &first).is_err());
        assert_eq!(fs::read_to_string(&a).unwrap(), "two");
        assert!(write(&roots, &root.join("gone.md"), "x", Some(&first)).is_err());
    }

    #[test]
    fn an_ambiguous_edit_is_refused() {
        let (_tmp, root, roots) = library();
        let a = write_file(root.join("a.md"), "x y x");
        let version = read(&roots, &a).unwrap().version;
        for old in ["x", "z", ""] {
            assert!(edit(&roots, &a, old, "w", &version).is_err(), "{old}");
        }
        assert_eq!(edit(&roots, &a, "y x", "w", &version).unwrap().text, "x w");
    }

    #[test]
    fn creating_over_an_existing_document_is_refused() {
        let (_tmp, root, roots) = library();
        let a = write_file(root.join("a.md"), "one");
        assert!(write(&roots, &a, "two", None)
            .unwrap_err()
            .contains("이미 있습니다"));
        assert_eq!(fs::read_to_string(&a).unwrap(), "one");
    }

    #[test]
    fn a_new_document_gets_its_folders_but_never_outside() {
        let (tmp, root, roots) = library();
        write(&roots, &root.join("x/y/a.md"), "one", None).unwrap();
        assert!(root.join("x/y/a.md").is_file());
        for path in [
            "../out/a.md",
            ".git/a.md",
            "z/../../out/a.md",
            "x/.hidden.md",
            "a.txt",
        ] {
            assert!(write(&roots, &root.join(path), "", None).is_err(), "{path}");
        }
        assert!(!tmp.path().join("out").exists() && !root.join(".git").exists());
    }

    #[test]
    fn links_of_a_document_are_listed_with_their_targets() {
        let (_tmp, root, roots) = library();
        write_file(root.join("sub/b.md"), "");
        let text = "[a](sub/b.md#h) [[b]] [[b#제목|이름]] [[없음]] ![i](i.png) [w](https://e.com) [s](#h) `[[code]]`";
        let a = write_file(root.join("a.md"), text);
        let b = Some(root.join("sub/b.md").to_string_lossy().into_owned());
        let links: Vec<_> = links(&roots, &a, text)
            .into_iter()
            .map(|l| (l.link, l.path, l.heading))
            .collect();
        assert_eq!(
            links,
            [
                ("sub/b.md#h".into(), b.clone(), Some("h".into())),
                ("[[b]]".into(), b.clone(), None),
                ("[[b#제목]]".into(), b, Some("제목".into())),
                ("[[없음]]".to_owned(), None, None),
            ]
        );
    }
}
