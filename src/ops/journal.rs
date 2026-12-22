use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::explain;
use super::meta::Stat;
use super::trash::Info;

/// Something done to the file system that can be done backwards. The set is
/// closed: undoing gives steps too, and undoing those is to redo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Rename, move, send to the trash or bring back from it.
    Move {
        from: PathBuf,
        to: PathBuf,
        /// What was at `from`: another file if it came from another disk.
        was: Stat,
        /// What was left at `to`.
        stat: Stat,
        /// Note written, when `to` is in the trash.
        added: Option<Info>,
        /// Note removed, when `from` was in the trash.
        removed: Option<Info>,
    },
    /// Copy, link or new directory. Undone by sending it to the trash.
    Create {
        path: PathBuf,
        stat: Stat,
        /// Anything inside with a later date was changed afterwards.
        limit: (i64, u32),
    },
    /// An empty directory removed after moving what it held.
    RemoveDir { path: PathBuf, stat: Stat },
    /// The same directory, back.
    MakeDir { path: PathBuf, stat: Stat },
}

/// An operation as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Journal {
    pub title: String,
    pub steps: Vec<Step>,
}

/// A file that came back to its path as a copy: what it was, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renewed {
    path: PathBuf,
    was: Stat,
    is: Stat,
}

/// The file system as it will be once part of the steps are undone.
#[derive(Default)]
struct Future {
    there: HashSet<PathBuf>,
    gone: HashSet<PathBuf>,
}

impl Future {
    fn exists(&self, path: &Path) -> bool {
        self.there.contains(path) || (!self.gone.contains(path) && Stat::of(path).is_ok())
    }

    fn appear(&mut self, path: &Path) {
        self.gone.remove(path);
        self.there.insert(path.to_path_buf());
    }

    fn vanish(&mut self, path: &Path) {
        self.there.remove(path);
        self.gone.insert(path.to_path_buf());
    }

    /// The file is the one that the step left, untouched.
    fn intact(&self, path: &Path, left: &Stat) -> Result<(), String> {
        if self.there.contains(path) {
            return Ok(());
        }
        let shown = path.display();
        let now = match Stat::of(path) {
            Ok(now) if !self.gone.contains(path) => now,
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                return Err(format!("{shown}: {}", explain(&e)));
            }
            _ => return Err(format!("{shown} ya no está")),
        };
        // The date of a directory changes with what is in it, and that moves
        // along with it.
        if !now.same_file(left) || (!left.is_dir() && !now.unchanged(left)) {
            return Err(format!("{shown} ha cambiado"));
        }
        Ok(())
    }

    fn free(&self, path: &Path) -> Result<(), String> {
        if self.exists(path) {
            return Err(format!("{} vuelve a existir", path.display()));
        }
        match path.parent() {
            Some(parent) if !self.exists(parent) => Err(format!("{} ya no está", parent.display())),
            _ => Ok(()),
        }
    }
}

/// Looks for anything newer than the copy. Reads names and dates only.
fn newer_inside(dir: &Path, limit: (i64, u32)) -> io::Result<Option<PathBuf>> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let stat = Stat::of(&path)?;
            if stat.mtime > limit {
                return Ok(Some(path));
            }
            if stat.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(None)
}

impl Journal {
    /// What changed its identity when this journal was undone, given the
    /// steps that undoing it gave. It happens between file systems.
    pub fn renewed(&self, undone: &[Step]) -> Vec<Renewed> {
        let mut out = Vec::new();
        for step in &self.steps {
            let Step::Move { from, was, .. } = step else {
                continue;
            };
            for other in undone {
                if let Step::Move { to, stat, .. } = other
                    && to == from
                    && !stat.same_file(was)
                {
                    out.push(Renewed {
                        path: to.clone(),
                        was: *was,
                        is: *stat,
                    });
                }
            }
        }
        out
    }

    /// Recognises those files from now on. Only if they were just as this
    /// journal left them: one that had changed is still refused.
    pub fn follow(&mut self, renewed: &[Renewed]) {
        for step in &mut self.steps {
            let (path, stat) = match step {
                Step::Move { to, stat, .. } => (&*to, stat),
                Step::Create { path, stat, .. } | Step::MakeDir { path, stat } => (&*path, stat),
                Step::RemoveDir { .. } => continue,
            };
            if let Some(new) = renewed
                .iter()
                .find(|r| r.path == *path && r.was.same_file(stat) && r.was.mtime == stat.mtime)
            {
                *stat = new.is;
            }
        }
    }

    /// Checks that every step can be undone, without touching anything.
    pub fn check(&self) -> Result<(), String> {
        let mut future = Future::default();
        for step in self.steps.iter().rev() {
            match step {
                Step::Move { from, to, stat, .. } => {
                    future.intact(to, stat)?;
                    future.free(from)?;
                    future.vanish(to);
                    future.appear(from);
                }
                Step::Create { path, stat, limit } => {
                    future.intact(path, stat)?;
                    // An empty one has nothing to lose, whatever its date: what
                    // went in and out of it changed that.
                    let empty = || fs::read_dir(path).is_ok_and(|mut d| d.next().is_none());
                    if stat.is_dir() && !empty() {
                        let now = Stat::of(path).map_err(|e| explain(&e))?;
                        if now.mtime != stat.mtime {
                            return Err(format!("{} ha cambiado", path.display()));
                        }
                        match newer_inside(path, *limit) {
                            Ok(None) => {}
                            Ok(Some(p)) => return Err(format!("{} ha cambiado", p.display())),
                            Err(e) => return Err(explain(&e)),
                        }
                    }
                    future.vanish(path);
                }
                Step::RemoveDir { path, .. } => {
                    future.free(path)?;
                    future.appear(path);
                }
                Step::MakeDir { path, stat } => {
                    future.intact(path, stat)?;
                    future.vanish(path);
                }
            }
        }
        Ok(())
    }
}
