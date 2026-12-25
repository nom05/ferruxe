//! Copying out of an archive. What is asked for is extracted under a hidden
//! name next to its destination, and from there it is an ordinary move: with
//! its conflicts, and with no partial file under a final name.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::engine::{Item, Mode, Run, lock, now, remove_temporary, temporary};
use super::explain;
use super::journal::Step;
use super::meta::Stat;
use crate::fs::archive;

/// What came out of archives and waits to be moved.
#[derive(Default)]
pub(super) struct Staging {
    /// The hidden directories, to remove at the end.
    dirs: Vec<PathBuf>,
    items: Vec<Staged>,
}

impl Staging {
    fn origin(&self, path: &Path) -> Option<PathBuf> {
        self.items.iter().find_map(|s| {
            let rest = path.strip_prefix(&s.at).ok()?;
            // Joining nothing would leave a `/` at the end.
            Some(if rest.as_os_str().is_empty() {
                s.from.clone()
            } else {
                s.from.join(rest)
            })
        })
    }
}

/// Where something was extracted, and what it is a copy of.
struct Staged {
    at: PathBuf,
    from: PathBuf,
}

impl Run<'_> {
    /// Extracts the items that come out of archives, and gives the list to
    /// move: theirs from where they are now.
    pub(super) fn unpack(&self, items: &[Item]) -> Vec<Item> {
        let mut out = Vec::new();
        // One directory for each destination, in its file system.
        let mut stages: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut wanted: Vec<(PathBuf, Vec<(PathBuf, PathBuf)>)> = Vec::new();
        for (number, item) in items.iter().enumerate() {
            let inside = Stat::of(&item.from)
                .is_err()
                .then(|| archive::split(&item.from))
                .flatten()
                .filter(|(_, inner)| !inner.as_os_str().is_empty());
            let Some((file, inner)) = inside else {
                out.push(item.clone());
                continue;
            };
            if item.mode == Mode::Move {
                self.report().fail(&item.from, "ops-archive-read-only");
                continue;
            }
            let (Some(parent), Some(name)) = (item.to.parent(), item.to.file_name()) else {
                continue;
            };
            let stage = match stages.get(parent) {
                Some(stage) => stage.clone(),
                None => {
                    let stage = temporary(&item.to);
                    if let Err(e) = fs::create_dir(&stage) {
                        self.fail(&item.to, &e);
                        continue;
                    }
                    lock(&self.staged).dirs.push(stage.clone());
                    stages.insert(parent.to_path_buf(), stage.clone());
                    stage
                }
            };
            // Two of them may end with the same name.
            let dir = stage.join(number.to_string());
            if let Err(e) = fs::create_dir(&dir) {
                self.fail(&item.to, &e);
                continue;
            }
            let at = dir.join(name);
            match archive::measure(&file, &inner) {
                Ok((files, bytes)) => self.control.expect(files, bytes),
                Err(e) => {
                    self.fail(&item.from, &e);
                    continue;
                }
            }
            match wanted.iter_mut().find(|(f, _)| *f == file) {
                Some((_, list)) => list.push((inner, at.clone())),
                None => wanted.push((file, vec![(inner, at.clone())])),
            }
            lock(&self.staged).items.push(Staged {
                at: at.clone(),
                from: item.from.clone(),
            });
            out.push(Item {
                from: at,
                to: item.to.clone(),
                mode: Mode::Move,
            });
        }
        for (file, list) in wanted {
            let mut progress = |bytes| {
                self.control
                    .check()
                    .map_err(|_| io::Error::from(io::ErrorKind::Interrupted))?;
                self.control.add_bytes(bytes);
                Ok(())
            };
            match archive::extract(&file, &list, &mut progress) {
                Ok(extracted) => {
                    for (path, error) in extracted.errors {
                        // It is not there to be moved, and that is no other error.
                        out.retain(|i| i.from != path);
                        let shown = self.origin(&path);
                        self.report().fail(&shown.unwrap_or(path), error);
                    }
                    for _ in &list {
                        self.control.add_file();
                    }
                }
                Err(e) => {
                    if !self.control.is_cancelled() {
                        self.report().fail(&file, explain(&e));
                    }
                    // Half of an extraction is not worth moving anywhere.
                    out.retain(|i| !list.iter().any(|(_, at)| *at == i.from));
                }
            }
        }
        out
    }

    pub(super) fn is_staged(&self, path: &Path) -> bool {
        lock(&self.staged).dirs.iter().any(|s| path.starts_with(s))
    }

    /// The path inside its archive of something that was extracted.
    pub(super) fn origin(&self, path: &Path) -> Option<PathBuf> {
        lock(&self.staged).origin(path)
    }

    /// Removes what was not moved, and writes down what was as copies.
    pub(super) fn forget_stages(&self) {
        let staging = std::mem::take(&mut *lock(&self.staged));
        let stages = &staging.dirs;
        if stages.is_empty() {
            return;
        }
        let staged = |path: &Path| stages.iter().any(|s| path.starts_with(s));
        let mut report = self.report();
        report
            .steps
            .retain(|s| !matches!(s, Step::RemoveDir { path, .. } if staged(path)));
        for (path, _) in &mut report.errors {
            if let Some(origin) = staging.origin(path) {
                *path = origin;
            }
        }
        for step in &mut report.steps {
            if let Step::Move { from, to, stat, .. } = step
                && staged(from)
            {
                *step = Step::Create {
                    path: std::mem::take(to),
                    stat: *stat,
                    limit: now().max(stat.mtime),
                };
            }
        }
        drop(report);
        for stage in &staging.dirs {
            remove_temporary(stage);
        }
    }
}
