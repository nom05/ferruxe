use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecursiveMode, Watcher as _};

/// Changes are reported at most this often, so that a file being written
/// does not relist its directory all the time.
const BATCH: Duration = Duration::from_millis(150);

/// How long the other half of a rename may take when a batch ends between
/// the two. What leaves for a directory that nobody watches has none.
const HALF: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Files with another name in the same directory, old and new. It comes
    /// before their directory does.
    Renamed(Vec<(PathBuf, PathBuf)>),
    Dir(PathBuf),
}

/// The new names of a batch.
#[derive(Default)]
struct Renames {
    /// From the first name to the last one.
    pairs: BTreeMap<PathBuf, PathBuf>,
    /// The same pairs, by the last name.
    firsts: HashMap<PathBuf, PathBuf>,
    /// The system lost some events: no trail can be trusted.
    lost: bool,
    /// Something left its name, and it is not known yet where to.
    half: bool,
}

impl Renames {
    fn see(&mut self, event: &notify::Event) {
        self.lost |= event.need_rescan();
        match (&event.kind, event.paths.as_slice()) {
            (EventKind::Modify(ModifyKind::Name(RenameMode::Both)), [from, to]) => {
                self.half = false;
                let first = self.end(from).unwrap_or_else(|| from.clone());
                if from.parent() == to.parent() {
                    // Whatever had that first name before was another file.
                    if let Some(last) = self.pairs.insert(first.clone(), to.clone()) {
                        self.firsts.remove(&last);
                    }
                    self.firsts.insert(to.clone(), first);
                }
            }
            // It comes before `Both`. A directory that is watched and moves
            // says it too, but without a tracker.
            (EventKind::Modify(ModifyKind::Name(RenameMode::From)), _) => {
                self.half |= event.tracker().is_some();
            }
            // Another file has that name now, or none.
            (
                EventKind::Modify(ModifyKind::Name(RenameMode::To))
                | EventKind::Create(_)
                | EventKind::Remove(_),
                [path],
            ) => {
                self.end(path);
            }
            _ => {}
        }
    }

    /// Forgets the trail that led to a name, and says where it began.
    fn end(&mut self, last: &Path) -> Option<PathBuf> {
        let first = self.firsts.remove(last)?;
        self.pairs.remove(&first);
        Some(first)
    }

    /// Those that are true now. If the old name is there again, as when an
    /// editor saves or two files swap their names, it is not a new name.
    /// Touches the disk.
    fn take(&mut self) -> Vec<(PathBuf, PathBuf)> {
        let Self { pairs, lost, .. } = std::mem::take(self);
        let gone = |path: &Path| {
            path.symlink_metadata()
                .is_err_and(|e| e.kind() == ErrorKind::NotFound)
        };
        let there = |path: &Path| path.symlink_metadata().is_ok();
        pairs
            .into_iter()
            .filter(|(old, new)| !lost && gone(old) && there(new))
            .collect()
    }
}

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
    /// `changed` runs on the watcher thread with each change.
    pub fn start(changed: impl Fn(Change) + Send + 'static) -> Self {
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
                let mut renames = Renames::default();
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
                            renames.see(&event);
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
                        Err(RecvTimeoutError::Timeout) if renames.half => {
                            renames.half = false;
                            deadline = Some(Instant::now() + HALF);
                        }
                        Err(RecvTimeoutError::Timeout) => {
                            deadline = None;
                            let pairs = renames.take();
                            if !pairs.is_empty() {
                                changed(Change::Renamed(pairs));
                            }
                            for dir in std::mem::take(&mut dirty) {
                                changed(Change::Dir(dir));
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
    use notify::event::CreateKind;

    #[test]
    fn reports_the_directory_that_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(move |change| {
            let _ = tx.send(change);
        });
        watcher.watch(vec![tmp.path().to_path_buf()]);
        let start = Instant::now();
        let mut n = 0;
        // The watch is set from another thread: write until it is noticed.
        let seen = loop {
            assert!(start.elapsed() < Duration::from_secs(10), "no event");
            std::fs::write(tmp.path().join(format!("f{n}")), "").unwrap();
            n += 1;
            if let Ok(change) = rx.recv_timeout(Duration::from_millis(300)) {
                break change;
            }
        };
        assert_eq!(seen, Change::Dir(tmp.path().to_path_buf()));
    }

    /// Everything that is told about what `work` does in a directory with
    /// the files `a` and `c`.
    fn told(work: impl FnOnce(&Path)) -> (PathBuf, Vec<Change>) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        for name in ["a", "c"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(move |change| {
            let _ = tx.send(change);
        });
        watcher.watch(vec![dir.clone()]);
        std::thread::sleep(Duration::from_millis(300));
        work(&dir);
        let mut all = vec![rx.recv_timeout(Duration::from_secs(10)).unwrap()];
        while let Ok(change) = rx.recv_timeout(Duration::from_millis(500)) {
            all.push(change);
        }
        (dir, all)
    }

    fn rename(dir: &Path, from: &str, to: &str) {
        std::fs::rename(dir.join(from), dir.join(to)).unwrap();
    }

    #[test]
    fn v26_new_names_come_composed_and_before_the_directory() {
        let (dir, all) = told(|dir| {
            rename(dir, "a", "t");
            rename(dir, "t", "b");
            rename(dir, "c", "d");
            rename(dir, "d", "c");
        });
        let pair = (dir.join("a"), dir.join("b"));
        assert_eq!(all, [Change::Renamed(vec![pair]), Change::Dir(dir)]);
    }

    #[test]
    fn v26_an_old_name_that_is_back_is_not_a_new_name() {
        let (dir, all) = told(|dir| {
            // How some editors save, and two files that swap their names.
            rename(dir, "a", "a~");
            std::fs::write(dir.join("a"), "new").unwrap();
        });
        assert_eq!(all, [Change::Dir(dir)]);
        let (dir, all) = told(|dir| {
            rename(dir, "a", "t");
            rename(dir, "c", "a");
            rename(dir, "t", "c");
        });
        assert_eq!(all, [Change::Dir(dir)]);
    }

    fn event(kind: EventKind, paths: &[&str]) -> notify::Event {
        let event = notify::Event::new(kind);
        paths.iter().fold(event, |e, path| e.add_path(path.into()))
    }

    fn name(mode: RenameMode, paths: &[&str]) -> notify::Event {
        event(EventKind::Modify(ModifyKind::Name(mode)), paths)
    }

    #[test]
    fn v26_a_name_taken_by_another_file_ends_the_trail() {
        let step = |from, to| {
            [
                name(RenameMode::From, &[from]),
                name(RenameMode::To, &[to]),
                name(RenameMode::Both, &[from, to]),
            ]
        };
        let pairs = |events: Vec<notify::Event>| {
            let mut renames = Renames::default();
            events.iter().for_each(|e| renames.see(e));
            let text = |p: PathBuf| p.to_string_lossy().into_owned();
            let pairs = std::mem::take(&mut renames.pairs).into_iter();
            pairs
                .map(|(from, to)| format!("{} {}", text(from), text(to)))
                .collect::<Vec<_>>()
        };
        let chain = [step("/d/a", "/d/t"), step("/d/t", "/d/b")].concat();
        assert_eq!(pairs(chain), ["/d/a /d/b"]);
        // To another directory, and another file in its place.
        let away = [
            step("/d/a", "/d/t"),
            step("/d/t", "/e/t"),
            step("/e/x", "/d/t"),
        ];
        assert!(pairs(away.concat()).is_empty());
        let mut made = step("/d/a", "/d/t").to_vec();
        made.push(event(EventKind::Create(CreateKind::File), &["/d/t"]));
        assert!(pairs(made).is_empty());
        // The second `a` is not the first.
        let again = [step("/d/a", "/d/a~"), step("/d/a", "/d/b")].concat();
        assert_eq!(pairs(again), ["/d/a /d/b"]);
    }

    #[test]
    fn v26_many_names_at_once() {
        let (dir, all) = told(|dir| {
            for i in 0..3000 {
                std::fs::write(dir.join(format!("f{i}")), "").unwrap();
            }
            for i in 0..3000 {
                rename(dir, &format!("f{i}"), &format!("g{i}"));
            }
        });
        let pairs = all.iter().filter_map(|change| match change {
            Change::Renamed(pairs) => Some(pairs),
            Change::Dir(_) => None,
        });
        let pairs: Vec<_> = pairs.flatten().collect();
        assert_eq!(pairs.len(), 3000);
        assert!(pairs.contains(&&(dir.join("f2999"), dir.join("g2999"))));
    }

    #[test]
    fn v26_nothing_is_said_of_names_if_events_were_lost() {
        let tmp = tempfile::tempdir().unwrap();
        let path = |name| tmp.path().join(name).to_string_lossy().into_owned();
        let (old, new) = (path("a"), path("b"));
        std::fs::write(&new, "").unwrap();
        let both = name(RenameMode::Both, &[&old, &new]);
        let lost = notify::Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan);
        let mut renames = Renames::default();
        renames.see(&both);
        renames.see(&lost);
        renames.see(&both);
        assert!(renames.take().is_empty());
        renames.see(&both);
        assert_eq!(renames.take(), [(old.into(), new.into())]);
        assert!(renames.take().is_empty());
    }

    #[test]
    fn a_directory_made_again_is_watched_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(move |change| {
            let _ = tx.send(change);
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
        let seen = rx.recv_timeout(Duration::from_secs(10));
        assert_eq!(seen, Ok(Change::Dir(dir)));
    }
}
