//! Reports changes made to the registered directories by anyone, in bursts.

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};

/// Long enough to take in one save or one checkout, short enough to feel immediate.
const BURST: Duration = Duration::from_millis(200);

pub struct Watcher(Mutex<(RecommendedWatcher, Vec<PathBuf>)>);

impl Watcher {
    /// `report` gets the changed paths together with their parent folders.
    pub fn new(report: impl Fn(BTreeSet<PathBuf>) + Send + 'static) -> notify::Result<Self> {
        let (sender, events) = mpsc::channel::<PathBuf>();
        let inner = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            for path in event.map(|event| event.paths).unwrap_or_default() {
                let _ = sender.send(path);
            }
        })?;
        std::thread::spawn(move || {
            while let Ok(first) = events.recv() {
                let mut paths = BTreeSet::from([first]);
                let end = Instant::now() + BURST;
                while let Ok(path) =
                    events.recv_timeout(end.saturating_duration_since(Instant::now()))
                {
                    paths.insert(path);
                }
                let parents: Vec<_> = paths
                    .iter()
                    .filter_map(|path| path.parent())
                    .map(PathBuf::from)
                    .collect();
                paths.extend(parents);
                report(paths);
            }
        });
        Ok(Self(Mutex::new((inner, Vec::new()))))
    }

    /// Replaces the watched directories. One that cannot be watched is only shown as it was when opened.
    pub fn watch(&self, dirs: &[PathBuf]) {
        let mut state = self.0.lock().unwrap();
        let (watcher, watched) = &mut *state;
        // A disk that was taken out has to be watched anew when it comes back.
        let (kept, gone): (Vec<_>, _) = std::mem::take(watched)
            .into_iter()
            .partition(|dir| dirs.contains(dir) && dir.is_dir());
        *watched = kept;
        for dir in &gone {
            let _ = watcher.unwatch(dir);
        }
        for dir in dirs {
            if watched.contains(dir) || !dir.is_dir() {
                continue;
            }
            match watcher.watch(dir, RecursiveMode::Recursive) {
                Ok(()) => watched.push(dir.clone()),
                Err(error) => eprintln!("Could not watch {}: {error}", dir.display()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::mpsc, time::Duration};

    #[test]
    fn a_burst_of_writes_is_reported_once() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::create_dir(root.join("sub")).unwrap();
        let (sender, reports) = mpsc::channel();
        let watcher = Watcher::new(move |paths| sender.send(paths).unwrap()).unwrap();
        watcher.watch(&[root.clone()]);
        std::thread::sleep(Duration::from_millis(300));
        while reports.try_recv().is_ok() {}
        for i in 0..20 {
            fs::write(root.join("sub/a.md"), i.to_string()).unwrap();
        }
        let paths = reports.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(paths.contains(&root.join("sub")) && paths.contains(&root.join("sub/a.md")));
        assert!(reports.recv_timeout(Duration::from_millis(600)).is_err());
        watcher.watch(&[]);
        fs::write(root.join("b.md"), "").unwrap();
        assert!(reports.recv_timeout(Duration::from_millis(800)).is_err());
    }

    #[test]
    fn a_directory_that_comes_back_is_watched_again() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("disk");
        fs::create_dir(&root).unwrap();
        let watcher = Watcher::new(|_| ()).unwrap();
        let watched = || watcher.0.lock().unwrap().1.len();
        watcher.watch(&[root.clone()]);
        assert_eq!(watched(), 1);
        fs::remove_dir(&root).unwrap();
        watcher.watch(&[root.clone()]);
        assert_eq!(watched(), 0);
        fs::create_dir(&root).unwrap();
        watcher.watch(&[root.clone()]);
        assert_eq!(watched(), 1);
    }
}
