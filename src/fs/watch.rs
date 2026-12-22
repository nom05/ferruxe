use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{EventKind, RecursiveMode, Watcher as _};

/// Changes are reported at most this often, so that a file being written
/// does not relist its directory all the time.
const BATCH: Duration = Duration::from_millis(150);

enum Request {
    Watch(Vec<PathBuf>),
    Event(notify::Event),
}

/// Watches a set of directories from its own thread: even adding a watch
/// touches the disk.
pub struct Watcher {
    requests: Sender<Request>,
}

impl Watcher {
    /// `changed` runs on the watcher thread with each directory that changed.
    pub fn start(changed: impl Fn(PathBuf) + Send + 'static) -> Self {
        let (requests, inbox) = mpsc::channel();
        let events = requests.clone();
        let _ = std::thread::Builder::new()
            .name("watch".into())
            .spawn(move || {
                let Ok(mut watcher) =
                    notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                        if let Ok(event) = event
                            && !matches!(event.kind, EventKind::Access(_))
                        {
                            let _ = events.send(Request::Event(event));
                        }
                    })
                else {
                    return;
                };
                let mut watched: BTreeSet<PathBuf> = BTreeSet::new();
                let mut dirty: BTreeSet<PathBuf> = BTreeSet::new();
                let mut deadline: Option<Instant> = None;
                loop {
                    let request = match deadline {
                        None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
                        Some(at) => {
                            inbox.recv_timeout(at.saturating_duration_since(Instant::now()))
                        }
                    };
                    match request {
                        Ok(Request::Watch(wanted)) => {
                            let wanted: BTreeSet<PathBuf> = wanted.into_iter().collect();
                            for old in watched.difference(&wanted) {
                                let _ = watcher.unwatch(old);
                            }
                            // What cannot be watched is tried again next time.
                            watched = wanted
                                .into_iter()
                                .filter(|dir| {
                                    watched.contains(dir)
                                        || watcher.watch(dir, RecursiveMode::NonRecursive).is_ok()
                                })
                                .collect();
                        }
                        Ok(Request::Event(event)) => {
                            if event.need_rescan() {
                                dirty.extend(watched.iter().cloned());
                            }
                            for path in &event.paths {
                                for dir in [Some(path.as_path()), path.parent()] {
                                    if let Some(dir) = dir.and_then(|d: &Path| watched.get(d)) {
                                        dirty.insert(dir.clone());
                                    }
                                }
                            }
                            // The kernel forgets a directory that is deleted
                            // or renamed: it must be watched again.
                            if matches!(
                                event.kind,
                                EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
                            ) {
                                for path in &event.paths {
                                    if watched.remove(path) {
                                        let _ = watcher.unwatch(path);
                                    }
                                }
                            }
                            if deadline.is_none() && !dirty.is_empty() {
                                deadline = Some(Instant::now() + BATCH);
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {
                            deadline = None;
                            for dir in std::mem::take(&mut dirty) {
                                changed(dir);
                            }
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
        Self { requests }
    }

    pub fn watch(&self, dirs: Vec<PathBuf>) {
        let _ = self.requests.send(Request::Watch(dirs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_the_directory_that_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(move |dir| {
            let _ = tx.send(dir);
        });
        watcher.watch(vec![tmp.path().to_path_buf()]);
        let start = Instant::now();
        let mut n = 0;
        // The watch is set from another thread: write until it is noticed.
        let seen = loop {
            assert!(start.elapsed() < Duration::from_secs(10), "no event");
            std::fs::write(tmp.path().join(format!("f{n}")), "").unwrap();
            n += 1;
            if let Ok(dir) = rx.recv_timeout(Duration::from_millis(300)) {
                break dir;
            }
        };
        assert_eq!(seen, tmp.path());
    }

    #[test]
    fn a_directory_made_again_is_watched_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(move |dir| {
            let _ = tx.send(dir);
        });
        watcher.watch(vec![dir.clone()]);
        std::thread::sleep(Duration::from_millis(200));
        std::fs::remove_dir(&dir).unwrap();
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        std::fs::create_dir(&dir).unwrap();
        watcher.watch(vec![dir.clone()]);
        std::thread::sleep(Duration::from_millis(200));
        while rx.try_recv().is_ok() {}
        std::fs::write(dir.join("f"), "").unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(dir));
    }
}
