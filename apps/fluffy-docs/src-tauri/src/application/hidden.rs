//! What the user hid from the file area: gitignore patterns in a file of each registered directory.
//! Links and agents still reach it.

use super::roots::Roots;
use crate::infrastructure::{create, replace};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;

// shortcut: only the file at the top of a registered directory counts, read nested ones like Git once someone needs them.
const FILE: &str = ".fluffydocsignore";

pub struct Hidden {
    root: PathBuf,
    patterns: Gitignore,
}

impl Hidden {
    pub fn of(root: &Path) -> Self {
        let text = fs::read_to_string(root.join(FILE)).unwrap_or_default();
        Self::parse(root, &text)
    }

    fn parse(root: &Path, text: &str) -> Self {
        let mut builder = GitignoreBuilder::new("");
        for line in text.trim_start_matches('\u{feff}').lines() {
            // As in Git, a line that is not a valid pattern hides nothing.
            let _ = builder.add_line(None, &nfc(line));
        }
        Self {
            root: root.to_owned(),
            patterns: builder.build().unwrap_or_else(|_| Gitignore::empty()),
        }
    }

    /// Whether a pattern names this entry itself; the folders around it are not looked at.
    pub fn contains(&self, path: &Path, is_dir: bool) -> bool {
        path.strip_prefix(&self.root).is_ok_and(|inside| {
            let inside = nfc(&inside.to_string_lossy());
            self.patterns.matched(inside, is_dir).is_ignore()
        })
    }
}

/// macOS keeps names as they were typed or decomposed, so both sides are compared in one form.
fn nfc(text: &str) -> String {
    text.nfc().collect()
}

/// The line that names exactly this entry.
fn pattern(root: &Path, path: &Path, is_dir: bool) -> Result<String, String> {
    let inside = path.strip_prefix(root).map_err(|error| error.to_string())?;
    let mut line = String::from("/");
    for letter in inside.to_string_lossy().nfc() {
        if letter == '\n' {
            return Err("이름에 줄바꿈이 있어 숨길 수 없습니다.".into());
        }
        if "\\*?[]{}".contains(letter) {
            line.push('\\');
        }
        line.push(letter);
    }
    if is_dir {
        line.push('/');
    }
    Ok(line)
}

pub fn set(roots: &Roots, path: &Path, hide: bool) -> Result<(), String> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err("파일이나 폴더가 아닙니다.".into());
    };
    let parent = roots.resolve(parent)?;
    let root = roots.root_of(&parent).unwrap_or_default();
    let path = parent.join(name);
    let is_dir = path.is_dir();
    let line = pattern(&root, &path, is_dir)?;
    edit(&root, |text| {
        let mut next: String = text
            .split_inclusive('\n')
            .filter(|old| {
                let old = nfc(old.trim_end());
                old.strip_prefix('!').unwrap_or(&old) != line
            })
            .collect();
        // Another pattern may still decide about the entry; the last line wins.
        if Hidden::parse(&root, &next).contains(&path, is_dir) != hide {
            if !next.is_empty() && !next.ends_with('\n') {
                next.push('\n');
            }
            next.push_str(if hide { "" } else { "!" });
            next.push_str(&line);
            next.push('\n');
        }
        next
    })
}

/// Lets the lines about an entry, or about something in it, follow it to its new place in the same directory.
pub fn follow(roots: &Roots, from: &Path, to: &Path) -> Result<(), String> {
    let root_of = |path: &Path| roots.root_of(path.parent()?);
    let Some(root) = root_of(from).filter(|root| root_of(to).as_ref() == Some(root)) else {
        return Ok(());
    };
    let is_dir = to.is_dir();
    let (old, new) = (pattern(&root, from, is_dir)?, pattern(&root, to, is_dir)?);
    edit(&root, |text| {
        let moved = |line: &str| {
            let line = nfc(line);
            let (sign, path) = match line.strip_prefix('!') {
                Some(path) => ("!", path),
                None => ("", line.as_str()),
            };
            let rest = path.strip_prefix(&old)?;
            (is_dir || rest.trim().is_empty()).then(|| format!("{sign}{new}{rest}"))
        };
        text.split_inclusive('\n')
            .map(|line| moved(line).unwrap_or_else(|| line.to_owned()))
            .collect()
    })
}

fn edit(root: &Path, change: impl Fn(&str) -> String) -> Result<(), String> {
    let file = root.join(FILE);
    let old = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let next = change("");
            return match next.is_empty() {
                true => Ok(()),
                false => create(&file, next.as_bytes()),
            };
        }
        Err(error) => return Err(format!("{FILE} 파일을 읽지 못했습니다: {error}")),
    };
    let next = change(&old);
    if next == old || replace(&file, next.as_bytes(), |now| now == old.as_bytes())? {
        return Ok(());
    }
    Err(format!(
        "{FILE} 파일이 그 사이 바뀌었습니다. 다시 시도하세요."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::documents::{list, move_to, rename, tests::library};
    use std::fs;

    fn hidden(roots: &Roots, dir: &Path) -> Vec<String> {
        let entries = list(roots, dir).unwrap().into_iter();
        let mut names: Vec<_> = entries.filter(|e| e.hidden).map(|e| e.name).collect();
        names.sort();
        names
    }

    fn text(root: &Path) -> String {
        fs::read_to_string(root.join(FILE)).unwrap()
    }

    #[test]
    fn patterns_written_by_hand_hide_files_and_folders() {
        let (_tmp, root, roots) = library();
        fs::create_dir_all(root.join("sub/build")).unwrap();
        fs::create_dir(root.join("한글")).unwrap();
        for name in ["a.draft.md", "keep.draft.md", "b.md", "sub/c.draft.md"] {
            fs::write(root.join(name), "").unwrap();
        }
        assert!(hidden(&roots, &root).is_empty());
        // Finder and other apps may store the same name decomposed.
        let decomposed: String =
            unicode_normalization::UnicodeNormalization::nfd("한글/").collect();
        let patterns =
            format!("# drafts\r\n*.draft.md\r\n!keep.draft.md\r\nbuild/\r\n{decomposed}\n");
        fs::write(root.join(FILE), patterns).unwrap();
        assert_eq!(hidden(&roots, &root), ["a.draft.md", "한글"]);
        assert_eq!(hidden(&roots, &root.join("sub")), ["build", "c.draft.md"]);
    }

    #[test]
    fn hiding_adds_a_line_and_showing_takes_it_away() {
        let (_tmp, root, roots) = library();
        fs::create_dir_all(root.join("sub/a [1]*")).unwrap();
        fs::create_dir(root.join("sub/a 1x")).unwrap();
        fs::write(root.join(FILE), "# mine\r\n*.tmp.md").unwrap();
        let dir = root.join("sub/a [1]*");
        set(&roots, &dir, true).unwrap();
        set(&roots, &dir, true).unwrap();
        assert_eq!(text(&root), "# mine\r\n*.tmp.md\n/sub/a \\[1\\]\\*/\n");
        assert_eq!(hidden(&roots, &root.join("sub")), ["a [1]*"]);
        set(&roots, &dir, false).unwrap();
        assert_eq!(text(&root), "# mine\r\n*.tmp.md\n");
        assert!(set(&roots, root.parent().unwrap(), true).is_err());
        assert!(set(&roots, &root, true).is_err());
    }

    #[test]
    fn an_entry_hidden_by_a_wider_pattern_gets_an_exception() {
        let (_tmp, root, roots) = library();
        fs::write(root.join("a.draft.md"), "").unwrap();
        fs::write(root.join("b.draft.md"), "").unwrap();
        fs::write(root.join(FILE), "*.draft.md\n").unwrap();
        set(&roots, &root.join("a.draft.md"), false).unwrap();
        assert_eq!(text(&root), "*.draft.md\n!/a.draft.md\n");
        assert_eq!(hidden(&roots, &root), ["b.draft.md"]);
        set(&roots, &root.join("a.draft.md"), true).unwrap();
        assert_eq!(text(&root), "*.draft.md\n");
    }

    #[test]
    fn a_hidden_entry_stays_hidden_when_it_is_renamed_or_moved() {
        let (_tmp, root, roots) = library();
        fs::create_dir_all(root.join("a/in")).unwrap();
        fs::create_dir(root.join("ab")).unwrap();
        for dir in ["a/in", "a", "ab"] {
            set(&roots, &root.join(dir), true).unwrap();
        }
        rename(&roots, &root.join("a"), "c").unwrap();
        assert_eq!(text(&root), "/c/in/\n/c/\n/ab/\n");
        move_to(&roots, &root.join("c"), &root.join("ab/c")).unwrap();
        assert_eq!(text(&root), "/ab/c/in/\n/ab/c/\n/ab/\n");
    }

    #[test]
    fn an_unreadable_file_is_never_written_over() {
        let (_tmp, root, roots) = library();
        fs::create_dir(root.join("a")).unwrap();
        fs::write(root.join(FILE), b"\xff\xfe").unwrap();
        assert!(hidden(&roots, &root).is_empty());
        assert!(set(&roots, &root.join("a"), true).is_err());
        assert_eq!(fs::read(root.join(FILE)).unwrap(), b"\xff\xfe");
    }
}
