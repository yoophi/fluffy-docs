//! The directories the user registered, and the check that keeps every file command inside them.

use crate::{domain::is_excluded, infrastructure::write_bytes};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

const OUTSIDE: &str = "등록한 디렉터리 밖의 경로입니다.";

#[derive(Clone, Serialize)]
pub struct Root {
    pub path: String,
    pub name: String,
    pub available: bool,
}

pub struct Roots {
    file: PathBuf,
    paths: Mutex<Vec<PathBuf>>,
}

impl Roots {
    pub fn load(file: PathBuf) -> Self {
        let read = fs::read(&file).and_then(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
        });
        let paths = read.unwrap_or_else(|error| {
            // Saving starts a new file, so an unreadable one is moved out of its way first.
            if error.kind() != io::ErrorKind::NotFound {
                let _ = fs::rename(&file, file.with_extension("json.broken"));
            }
            Vec::new()
        });
        Self {
            file,
            paths: Mutex::new(paths),
        }
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.paths.lock().unwrap().clone()
    }

    pub fn list(&self) -> Vec<Root> {
        self.paths()
            .iter()
            .map(|path| Root {
                path: path.to_string_lossy().into_owned(),
                name: path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy()
                    .into_owned(),
                available: path.is_dir(),
            })
            .collect()
    }

    pub fn add(&self, added: Vec<PathBuf>) -> Result<Vec<Root>, String> {
        let mut next = self.paths();
        for path in added {
            let path = path.canonicalize().map_err(|error| error.to_string())?;
            if path.is_dir() && !next.contains(&path) {
                next.push(path);
            }
        }
        self.save(next)
    }

    pub fn remove(&self, path: &Path) -> Result<Vec<Root>, String> {
        self.save(
            self.paths()
                .into_iter()
                .filter(|root| root != path)
                .collect(),
        )
    }

    fn save(&self, next: Vec<PathBuf>) -> Result<Vec<Root>, String> {
        let bytes = serde_json::to_vec_pretty(&next).map_err(|error| error.to_string())?;
        write_bytes(&self.file, &bytes)?;
        *self.paths.lock().unwrap() = next;
        Ok(self.list())
    }

    /// The Agentic Workbench server logs whole conversations, with the account's email, in the
    /// directory an agent works in. This keeps them out of the user's Git repository.
    pub fn prepare_agent_log(&self, root: &Path) -> Result<(), String> {
        let log = self.resolve(root)?.join(".acp-raw-events");
        fs::create_dir_all(&log).map_err(|error| error.to_string())?;
        let ignore = log.join(".gitignore");
        match ignore.exists() {
            true => Ok(()),
            false => write_bytes(&ignore, b"*\n"),
        }
    }

    /// The deepest registered directory that holds an already resolved path.
    pub fn root_of(&self, path: &Path) -> Option<PathBuf> {
        self.paths()
            .into_iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
    }

    /// The real location of a path inside a registered directory. Every file command goes through this.
    /// A path that does not exist yet is resolved through its parent.
    pub fn resolve(&self, path: &Path) -> Result<PathBuf, String> {
        if !path.is_absolute() {
            return Err(OUTSIDE.into());
        }
        let real = if fs::symlink_metadata(path).is_ok() {
            path.canonicalize()
        } else {
            let name = path.file_name().ok_or(OUTSIDE)?;
            path.parent()
                .unwrap_or(path)
                .canonicalize()
                .map(|parent| parent.join(name))
        }
        .map_err(|_| format!("찾을 수 없습니다: {}", path.display()))?;
        let root = self.root_of(&real).ok_or(OUTSIDE)?;
        let inside = real
            .strip_prefix(&root)
            .map_err(|error| error.to_string())?;
        if inside
            .iter()
            .any(|part| is_excluded(&part.to_string_lossy()))
        {
            return Err("숨김 폴더와 node_modules는 다루지 않습니다.".into());
        }
        Ok(real)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn registered(dirs: &[&Path], file: &Path) -> Roots {
        let roots = Roots::load(file.to_owned());
        roots
            .add(dirs.iter().map(|dir| dir.to_path_buf()).collect())
            .unwrap();
        roots
    }

    #[test]
    fn registered_directories_survive_a_restart_without_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("roots.json");
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        registered(&[&a, &b, &a], &file)
            .add(vec![a.clone()])
            .unwrap();
        let names = |roots: &Roots| -> Vec<String> {
            roots.list().into_iter().map(|root| root.name).collect()
        };
        let again = Roots::load(file.clone());
        assert_eq!(names(&again), ["a", "b"]);
        again.remove(&a.canonicalize().unwrap()).unwrap();
        assert_eq!(names(&Roots::load(file)), ["b"]);
        assert!(a.is_dir(), "removing a registration keeps the files");
    }

    #[test]
    fn paths_outside_registered_directories_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir(&root).unwrap();
        fs::write(tmp.path().join("other.md"), "").unwrap();
        fs::write(root.join("in.md"), "").unwrap();
        std::os::unix::fs::symlink(tmp.path().join("other.md"), root.join("link.md")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("gone.md"), root.join("dangling.md")).unwrap();
        let roots = registered(&[&root], &tmp.path().join("roots.json"));
        assert!(roots.resolve(&root.join("in.md")).is_ok());
        assert!(roots.resolve(&root.join("../other.md")).is_err());
        assert!(roots.resolve(Path::new("/etc/hosts")).is_err());
        assert!(roots.resolve(&root.join("link.md")).is_err());
        assert!(roots.resolve(&root.join("dangling.md")).is_err());
        assert!(roots.resolve(Path::new("in.md")).is_err());
    }

    #[test]
    fn a_new_file_is_resolved_through_its_parent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        let roots = registered(&[&root], &tmp.path().join("roots.json"));
        let real = root.canonicalize().unwrap();
        assert_eq!(
            roots.resolve(&root.join("new.md")).unwrap(),
            real.join("new.md")
        );
        assert_eq!(roots.resolve(&root).unwrap(), real);
        assert!(roots.resolve(&root.join(".git/new.md")).is_err());
        assert!(roots.resolve(&root.join("node_modules/new.md")).is_err());
        assert!(roots.resolve(&root.join("missing/new.md")).is_err());
    }

    #[test]
    fn a_nested_directory_belongs_to_the_deepest_registration() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let inner = root.join(".notes");
        fs::create_dir_all(&inner).unwrap();
        let roots = registered(&[&root, &inner], &tmp.path().join("roots.json"));
        let inner = inner.canonicalize().unwrap();
        assert_eq!(roots.root_of(&inner.join("a.md")), Some(inner.clone()));
        assert!(
            roots.resolve(&inner.join("a.md")).is_ok(),
            "registered on purpose"
        );
    }

    #[test]
    fn a_missing_directory_stays_listed_as_unavailable() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir(&root).unwrap();
        let roots = registered(&[&root], &tmp.path().join("roots.json"));
        assert!(roots.list()[0].available);
        fs::remove_dir(&root).unwrap();
        assert!(!roots.list()[0].available);
    }

    #[test]
    fn the_agent_log_of_a_registered_directory_stays_out_of_git() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir(&root).unwrap();
        let roots = registered(&[&root], &tmp.path().join("roots.json"));
        let ignore = root.join(".acp-raw-events/.gitignore");
        roots.prepare_agent_log(&root).unwrap();
        assert_eq!(fs::read_to_string(&ignore).unwrap(), "*\n");
        fs::write(&ignore, "mine").unwrap();
        roots.prepare_agent_log(&root).unwrap();
        assert_eq!(fs::read_to_string(&ignore).unwrap(), "mine");
        assert!(roots.prepare_agent_log(tmp.path()).is_err());
        assert!(!tmp.path().join(".acp-raw-events").exists());
    }

    #[test]
    fn a_broken_registry_file_is_kept_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("roots.json");
        fs::write(&file, "[oops").unwrap();
        assert!(Roots::load(file).list().is_empty());
        let kept = fs::read_to_string(tmp.path().join("roots.json.broken")).unwrap();
        assert_eq!(kept, "[oops");
    }
}
