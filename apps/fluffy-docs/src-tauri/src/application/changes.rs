//! What an agent changed and the user has not looked at yet, with the text from before.

use super::{
    documents::{self, version_of, Document},
    roots::Roots,
};
use crate::infrastructure;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Created,
    Modified,
    Moved,
    Trashed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub id: String,
    pub path: String,
    pub moved_from: Option<String>,
    pub kind: ChangeKind,
}

#[derive(Serialize)]
pub struct Sides {
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reverted {
    Done,
    /// Someone else changed the document too; only a forced revert discards that.
    ChangedSince,
}

/// Everything done to one document since the user last looked, stored as `<id>.json`.
#[derive(Clone, Deserialize, Serialize)]
struct Record {
    id: String,
    /// Where the document is now, or was when it went to the Trash.
    path: PathBuf,
    /// Where it was and what it said before. `None` for a document the agent made.
    before: Option<Before>,
    /// The version the agent left behind. `None` once it is in the Trash.
    version: Option<String>,
    /// Someone else changed the document between two changes of the agent.
    shared: bool,
}

#[derive(Clone, Deserialize, Serialize)]
struct Before {
    path: PathBuf,
    text: String,
}

impl Record {
    fn moved(&self) -> bool {
        self.before
            .as_ref()
            .is_some_and(|before| before.path != self.path)
    }

    fn rewritten(&self) -> bool {
        self.before
            .as_ref()
            .map(|before| version_of(before.text.as_bytes()))
            != self.version
    }

    fn kind(&self) -> ChangeKind {
        match (&self.before, &self.version) {
            (None, _) => ChangeKind::Created,
            (_, None) => ChangeKind::Trashed,
            _ if self.moved() && !self.rewritten() => ChangeKind::Moved,
            _ => ChangeKind::Modified,
        }
    }

    /// The document is as it was, or was made and thrown away again.
    fn is_settled(&self) -> bool {
        match self.before {
            Some(_) => !self.moved() && !self.rewritten(),
            None => self.version.is_none(),
        }
    }
}

/// The agent's way to change documents. The text from before is on disk before a document changes.
pub struct Changes {
    dir: PathBuf,
    records: Mutex<Vec<Record>>,
}

impl Changes {
    pub fn load(dir: PathBuf) -> Self {
        let files = fs::read_dir(&dir).into_iter().flatten().flatten();
        let records = files
            .filter(|file| {
                file.path()
                    .extension()
                    .is_some_and(|extension| extension == "json")
            })
            .filter_map(
                |file| match serde_json::from_slice(&fs::read(file.path()).ok()?) {
                    Ok(record) => Some(record),
                    Err(error) => {
                        eprintln!("Could not read {}: {error}", file.path().display());
                        None
                    }
                },
            )
            .collect();
        Self {
            dir,
            records: Mutex::new(records),
        }
    }

    pub fn write(
        &self,
        roots: &Roots,
        path: &Path,
        text: &str,
        expected: Option<&str>,
    ) -> Result<Document, String> {
        self.track(roots, path, || {
            let document = documents::write(roots, path, text, expected)?;
            Ok((
                PathBuf::from(&document.path),
                Some(document.version.clone()),
                document,
            ))
        })
    }

    pub fn edit(
        &self,
        roots: &Roots,
        path: &Path,
        old: &str,
        new: &str,
        expected: &str,
    ) -> Result<Document, String> {
        self.track(roots, path, || {
            let document = documents::edit(roots, path, old, new, expected)?;
            Ok((
                PathBuf::from(&document.path),
                Some(document.version.clone()),
                document,
            ))
        })
    }

    pub fn move_to(
        &self,
        roots: &Roots,
        from: &Path,
        to: &Path,
        expected: &str,
    ) -> Result<Document, String> {
        self.track(roots, from, || {
            let current = documents::read(roots, from)?;
            documents::check_version(&current, expected)?;
            documents::ensure_parent(roots, to)?;
            let path = documents::move_to(roots, Path::new(&current.path), to)?;
            let document = Document {
                path: path.to_string_lossy().into_owned(),
                ..current
            };
            Ok((path, Some(document.version.clone()), document))
        })
    }

    pub fn trash(&self, roots: &Roots, path: &Path, expected: &str) -> Result<(), String> {
        self.track(roots, path, || {
            let current = documents::read(roots, path)?;
            documents::check_version(&current, expected)?;
            let path = PathBuf::from(current.path);
            documents::trash(roots, &path)?;
            Ok((path, None, ()))
        })
    }

    /// Runs a change of the document at `path` and remembers how it was before.
    /// `act` returns where the document is afterwards and its version.
    fn track<T>(
        &self,
        roots: &Roots,
        path: &Path,
        act: impl FnOnce() -> Result<(PathBuf, Option<String>, T), String>,
    ) -> Result<T, String> {
        let mut records = self.records.lock().unwrap();
        // A path that cannot be resolved yet has no record; `act` decides whether it is allowed.
        let path = roots.resolve(path).unwrap_or_else(|_| path.to_owned());
        let current = match path.is_file() {
            true => Some(documents::read(roots, &path)?),
            false => None,
        };
        let version = current.as_ref().map(|document| document.version.clone());
        let known = records
            .iter()
            // What went to the Trash has nothing to do with a new document in its place.
            .filter(|record| record.path == path && (record.version.is_some() || current.is_none()))
            .max_by_key(|record| record.version.is_some())
            .cloned();
        let mut record = match &known {
            Some(known) => Record {
                shared: known.shared || known.version != version,
                ..known.clone()
            },
            None => Record {
                id: new_id(),
                path: path.clone(),
                before: current.map(|document| Before {
                    path,
                    text: document.text,
                }),
                version,
                shared: false,
            },
        };
        self.save(&record)?;
        match act() {
            Ok((path, version, result)) => {
                (record.path, record.version) = (path, version);
                records.retain(|other| other.id != record.id);
                if record.is_settled() {
                    self.delete(&record.id)?;
                } else {
                    let saved = self.save(&record);
                    records.push(record);
                    saved?;
                }
                Ok(result)
            }
            Err(error) => {
                match known {
                    Some(known) => self.save(&known)?,
                    None => self.delete(&record.id)?,
                }
                Err(error)
            }
        }
    }

    /// The changes waiting in a directory, by path.
    pub fn list(&self, root: &Path) -> Vec<Change> {
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let records = self.records.lock().unwrap();
        let mut changes: Vec<_> = records
            .iter()
            .filter(|record| record.path.starts_with(root))
            .map(|record| Change {
                id: record.id.clone(),
                path: text(&record.path),
                moved_from: record
                    .before
                    .as_ref()
                    .filter(|_| record.moved())
                    .map(|before| text(&before.path)),
                kind: record.kind(),
            })
            .collect();
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        changes
    }

    pub fn sides(&self, id: &str) -> Result<Sides, String> {
        let record = get(&self.records.lock().unwrap(), id)?;
        Ok(Sides {
            before: record.before.map(|before| before.text),
            after: record
                .version
                .and_then(|_| fs::read_to_string(&record.path).ok()),
        })
    }

    pub fn accept(&self, id: &str) -> Result<(), String> {
        let mut records = self.records.lock().unwrap();
        self.delete(&get(&records, id)?.id)?;
        records.retain(|record| record.id != id);
        Ok(())
    }

    /// Brings a document back to how it was. Never replaces another document that took its place.
    /// A forced revert puts the text it discards in the Trash.
    pub fn revert(&self, roots: &Roots, id: &str, force: bool) -> Result<Reverted, String> {
        let mut records = self.records.lock().unwrap();
        let record = get(&records, id)?;
        let current = fs::read(&record.path).ok().map(|bytes| version_of(&bytes));
        if !force && (record.shared || current != record.version) {
            return Ok(Reverted::ChangedSince);
        }
        let exists = current.is_some() && record.version.is_some();
        match &record.before {
            None if exists => documents::trash(roots, &record.path)?,
            None => {}
            Some(before) => {
                documents::ensure_parent(roots, &before.path)?;
                if !exists {
                    documents::write(roots, &before.path, &before.text, None)?;
                } else {
                    if record.moved() {
                        documents::move_to(roots, &record.path, &before.path)?;
                    }
                    if force {
                        documents::trash(roots, &before.path)?;
                        documents::write(roots, &before.path, &before.text, None)?;
                    } else if !infrastructure::replace(
                        &roots.resolve(&before.path)?,
                        before.text.as_bytes(),
                        |old| Some(version_of(old)) == record.version,
                    )? {
                        if record.moved() {
                            documents::move_to(roots, &before.path, &record.path)?;
                        }
                        return Ok(Reverted::ChangedSince);
                    }
                }
            }
        }
        self.delete(id)?;
        records.retain(|record| record.id != id);
        Ok(Reverted::Done)
    }

    /// Keeps the records on documents the user renamed or moved, alone or with a folder around them.
    pub fn follow(&self, from: &Path, to: &Path) -> Result<(), String> {
        for record in self.records.lock().unwrap().iter_mut() {
            let within = |path: &Path| {
                let rest = path.strip_prefix(from).ok()?;
                (!rest.as_os_str().is_empty()).then(|| to.join(rest))
            };
            let itself = record.path == from && record.version.is_some();
            let in_place = !record.moved();
            let path = if itself {
                Some(to.to_owned())
            } else {
                within(&record.path)
            };
            let mut next = record.clone();
            if let Some(before) = &mut next.before {
                if let Some(path) = path
                    .clone()
                    .filter(|_| in_place)
                    .or_else(|| within(&before.path))
                {
                    before.path = path;
                }
            }
            if let Some(path) = path {
                next.path = path;
            }
            let place = |record: &Record| record.before.as_ref().map(|before| before.path.clone());
            if next.path != record.path || place(&next) != place(record) {
                self.save(&next)?;
                *record = next;
            }
        }
        Ok(())
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn save(&self, record: &Record) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|error| error.to_string())?;
        let json = serde_json::to_vec(record).map_err(|error| error.to_string())?;
        infrastructure::write_bytes(&self.file(&record.id), &json)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        fs::remove_file(self.file(id)).map_err(|error| error.to_string())
    }
}

fn get(records: &[Record], id: &str) -> Result<Record, String> {
    let found = records.iter().find(|record| record.id == id).cloned();
    found.ok_or_else(|| "이미 처리한 변경입니다.".into())
}

/// Unique within the store: changes are recorded one at a time.
fn new_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{:x}", now.as_nanos())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::documents::{read, tests::library};
    use std::fs;

    struct Fixture {
        _tmp: tempfile::TempDir,
        store: PathBuf,
        root: PathBuf,
        roots: Roots,
        changes: Changes,
    }

    fn fixture() -> Fixture {
        let (tmp, root, roots) = library();
        let store = tmp.path().join("changes");
        fs::write(root.join("a.md"), "one").unwrap();
        let changes = Changes::load(store.clone());
        Fixture {
            _tmp: tmp,
            store,
            root,
            roots,
            changes,
        }
    }

    impl Fixture {
        fn version(&self, name: &str) -> String {
            read(&self.roots, &self.root.join(name)).unwrap().version
        }
        fn edit(&self, name: &str, old: &str, new: &str) {
            let version = self.version(name);
            self.changes
                .edit(&self.roots, &self.root.join(name), old, new, &version)
                .unwrap();
        }
        fn text(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.root.join(name)).ok()
        }
        fn only(&self) -> Change {
            let mut list = self.changes.list(&self.root);
            assert_eq!(list.len(), 1);
            list.remove(0)
        }
        fn revert(&self, force: bool) -> Reverted {
            self.changes
                .revert(&self.roots, &self.only().id, force)
                .unwrap()
        }
    }

    #[test]
    fn several_edits_revert_to_the_text_before_the_first() {
        let f = fixture();
        f.edit("a.md", "one", "two");
        f.edit("a.md", "two", "three");
        let change = f.only();
        assert_eq!(
            (change.kind, change.moved_from),
            (ChangeKind::Modified, None)
        );
        let sides = f.changes.sides(&change.id).unwrap();
        assert_eq!(
            (sides.before.as_deref(), sides.after.as_deref()),
            (Some("one"), Some("three"))
        );
        assert_eq!(f.revert(false), Reverted::Done);
        assert_eq!(f.text("a.md").unwrap(), "one");
        assert!(
            f.changes.list(&f.root).is_empty() && fs::read_dir(&f.store).unwrap().next().is_none()
        );
    }

    #[test]
    fn an_edit_that_is_undone_leaves_nothing_to_review() {
        let f = fixture();
        f.edit("a.md", "one", "two");
        f.edit("a.md", "two", "one");
        assert!(f.changes.list(&f.root).is_empty());
    }

    #[test]
    fn an_edited_and_moved_document_returns_to_its_old_path_and_text() {
        let f = fixture();
        f.edit("a.md", "one", "two");
        let to = f.root.join("new/b.md");
        f.changes
            .move_to(&f.roots, &f.root.join("a.md"), &to, &f.version("a.md"))
            .unwrap();
        let change = f.only();
        assert_eq!(change.kind, ChangeKind::Modified);
        assert_eq!(
            change.moved_from,
            Some(f.root.join("a.md").to_string_lossy().into_owned())
        );
        assert_eq!(f.revert(false), Reverted::Done);
        assert_eq!(
            (f.text("a.md").as_deref(), f.text("new/b.md")),
            (Some("one"), None)
        );
    }

    #[test]
    fn a_return_never_replaces_a_document_that_took_the_old_place() {
        let f = fixture();
        f.changes
            .move_to(
                &f.roots,
                &f.root.join("a.md"),
                &f.root.join("b.md"),
                &f.version("a.md"),
            )
            .unwrap();
        assert_eq!(f.only().kind, ChangeKind::Moved);
        fs::write(f.root.join("a.md"), "mine").unwrap();
        assert!(f.changes.revert(&f.roots, &f.only().id, true).is_err());
        assert_eq!(
            (f.text("a.md").unwrap(), f.text("b.md").unwrap()),
            ("mine".into(), "one".into())
        );
        assert_eq!(f.changes.list(&f.root).len(), 1);
    }

    /// Takes the test files with this unique name out of the real Trash and returns their texts.
    fn take_from_trash(name: &str) -> Vec<String> {
        let trash = PathBuf::from(std::env::var("HOME").unwrap()).join(".Trash");
        let mut texts = Vec::new();
        for item in fs::read_dir(trash).into_iter().flatten().flatten() {
            let found = item.file_name().to_string_lossy().into_owned();
            if found.starts_with(name.trim_end_matches(".md")) {
                texts.push(fs::read_to_string(item.path()).unwrap());
                fs::remove_file(item.path()).unwrap();
            }
        }
        texts
    }

    #[test]
    fn a_forced_revert_leaves_the_later_text_in_the_trash() {
        let f = fixture();
        let name = format!("fluffy-docs-forced-{}.md", std::process::id());
        fs::write(f.root.join(&name), "one").unwrap();
        f.edit(&name, "one", "two");
        fs::write(f.root.join(&name), "mine").unwrap();
        assert_eq!(f.revert(false), Reverted::ChangedSince);
        assert_eq!(f.text(&name).unwrap(), "mine");
        assert_eq!(f.revert(true), Reverted::Done);
        assert_eq!(f.text(&name).unwrap(), "one");
        assert_eq!(take_from_trash(&name), ["mine"]);
    }

    #[test]
    fn a_new_document_does_not_inherit_the_change_of_a_trashed_one() {
        let f = fixture();
        let old = Record {
            id: "old".into(),
            path: f.root.join("a.md"),
            before: Some(Before {
                path: f.root.join("a.md"),
                text: "trashed".into(),
            }),
            version: None,
            shared: false,
        };
        f.changes.save(&old).unwrap();
        let changes = Changes::load(f.store.clone());
        let path = f.root.join("a.md");
        changes
            .edit(&f.roots, &path, "one", "two", &f.version("a.md"))
            .unwrap();
        let list = changes.list(&f.root);
        assert_eq!(list.len(), 2);
        let new = list.iter().find(|change| change.id != "old").unwrap();
        assert_eq!(
            changes.revert(&f.roots, &new.id, false).unwrap(),
            Reverted::Done
        );
        assert_eq!(f.text("a.md").unwrap(), "one");
        assert!(changes.revert(&f.roots, "old", true).is_err());
        assert_eq!(f.text("a.md").unwrap(), "one");
    }

    #[test]
    fn a_change_made_between_two_agent_edits_is_not_lost_silently() {
        let f = fixture();
        f.edit("a.md", "one", "two");
        fs::write(f.root.join("a.md"), "two mine").unwrap();
        f.edit("a.md", "two", "three");
        assert_eq!(f.revert(false), Reverted::ChangedSince);
        assert_eq!(f.text("a.md").unwrap(), "three mine");
    }

    #[test]
    fn pending_changes_survive_a_restart() {
        let f = fixture();
        f.edit("a.md", "one", "two");
        let changes = Changes::load(f.store.clone());
        let id = changes.list(&f.root)[0].id.clone();
        assert_eq!(
            changes.revert(&f.roots, &id, false).unwrap(),
            Reverted::Done
        );
        assert_eq!(f.text("a.md").unwrap(), "one");
    }

    #[test]
    fn an_accepted_change_is_forgotten() {
        let f = fixture();
        f.edit("a.md", "one", "two");
        f.changes.accept(&f.only().id).unwrap();
        assert!(Changes::load(f.store.clone()).list(&f.root).is_empty());
        assert_eq!(f.text("a.md").unwrap(), "two");
    }

    #[test]
    fn a_pending_change_follows_a_renamed_parent_folder() {
        let f = fixture();
        fs::create_dir(f.root.join("x")).unwrap();
        fs::write(f.root.join("x/n.md"), "one").unwrap();
        f.edit("x/n.md", "one", "two");
        fs::rename(f.root.join("x"), f.root.join("y")).unwrap();
        f.changes
            .follow(&f.root.join("x"), &f.root.join("y"))
            .unwrap();
        assert_eq!(f.revert(false), Reverted::Done);
        assert_eq!(f.text("y/n.md").unwrap(), "one");
        assert!(!f.root.join("x").exists());
    }

    #[test]
    fn the_before_copy_is_saved_first() {
        let f = fixture();
        fs::write(&f.store, "in the way").unwrap();
        let version = f.version("a.md");
        assert!(f
            .changes
            .edit(&f.roots, &f.root.join("a.md"), "one", "two", &version)
            .is_err());
        assert_eq!(f.text("a.md").unwrap(), "one");
        assert!(f.changes.list(&f.root).is_empty());
    }

    #[test]
    fn a_refused_edit_leaves_no_change() {
        let f = fixture();
        assert!(f
            .changes
            .edit(&f.roots, &f.root.join("a.md"), "one", "two", "stale")
            .is_err());
        assert!(
            f.changes.list(&f.root).is_empty() && fs::read_dir(&f.store).unwrap().next().is_none()
        );
    }

    /// Uses the real Trash, like the app does, and takes its two files out again.
    #[test]
    fn a_trashed_document_is_restored_and_a_created_one_is_trashed() {
        let f = fixture();
        let name = format!("fluffy-docs-test-{}.md", std::process::id());
        fs::write(f.root.join(&name), "one").unwrap();
        let version = f.version(&name);
        f.changes
            .trash(&f.roots, &f.root.join(&name), &version)
            .unwrap();
        assert_eq!((f.text(&name), f.only().kind), (None, ChangeKind::Trashed));
        assert_eq!(f.revert(false), Reverted::Done);
        assert_eq!(f.text(&name).unwrap(), "one");

        fs::remove_file(f.root.join(&name)).unwrap();
        f.changes
            .write(&f.roots, &f.root.join(&name), "new", None)
            .unwrap();
        assert_eq!(f.only().kind, ChangeKind::Created);
        assert_eq!(f.revert(false), Reverted::Done);
        assert_eq!(f.text(&name), None);

        assert_eq!(take_from_trash(&name).len(), 2);
    }
}
