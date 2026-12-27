use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use rustix::fs::{Access, AtFlags, CWD, OFlags, accessat};
use rustix::io::Errno;

use super::control::{Answer, Choice, Conflict, Control};
use super::copy::{Copied, Copier, Fail, Refused};
use super::explain;
use super::journal::{Journal, Step};
use super::meta::{Losses, Object, Stat, preserve};
use super::mode::ModeChange;
use super::rename;
use super::sys::Sys;
use super::trash::{Info, Trash};
use super::unpack::Staging;
use super::within::check;
use crate::confine::Limit;
use crate::i18n::{Text, failure};

/// Files from this size on are copied one at a time.
const LARGE: u64 = 4 << 20;
/// How far ahead of the copy the tree is walked.
const AHEAD: usize = 100_000;
/// Errors kept with their text; the rest are only counted.
const MAX_ERRORS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Copy,
    Move,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub from: PathBuf,
    pub to: PathBuf,
    pub mode: Mode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Transfer(Vec<Item>),
    Trash(Vec<PathBuf>),
    /// For good.
    Delete(Vec<PathBuf>),
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    /// All the pairs or none, even if they swap names.
    RenameMany(Vec<(PathBuf, PathBuf)>),
    /// Symbolic links named `to` that lead to `from`.
    Link {
        items: Vec<(PathBuf, PathBuf)>,
        relative: bool,
    },
    MakeDir {
        paths: Vec<PathBuf>,
        /// With the directories above that are missing, as `mkdir -p`.
        parents: bool,
    },
    /// Empty files, or a new date for those that exist.
    Touch(Vec<PathBuf>),
    Chmod {
        paths: Vec<PathBuf>,
        change: ModeChange,
    },
    /// Into `dest`, each with its name, if it is a directory; else one file,
    /// that takes the name of `dest`.
    Into {
        files: Vec<(PathBuf, OsString)>,
        dest: PathBuf,
        mode: Mode,
    },
    /// Delete for good what is in the trash, and in that of `near`.
    EmptyTrash {
        near: PathBuf,
    },
    /// Undo, or redo what was undone.
    Invert(Journal),
    /// Only if all these files are still there.
    Checked {
        paths: Vec<PathBuf>,
        request: Box<Request>,
    },
    /// Only if everything is within the limit that there was when it was
    /// asked for.
    Confined {
        limit: Limit,
        request: Box<Request>,
    },
}

impl Request {
    /// The files it takes, for those that were chosen one by one.
    pub fn sources(&self) -> Vec<PathBuf> {
        match self {
            Self::Transfer(items) => items.iter().map(|i| i.from.clone()).collect(),
            Self::Trash(paths) | Self::Delete(paths) | Self::Chmod { paths, .. } => paths.clone(),
            Self::Rename { from, .. } => vec![from.clone()],
            Self::RenameMany(pairs) | Self::Link { items: pairs, .. } => {
                pairs.iter().map(|(from, _)| from.clone()).collect()
            }
            Self::Into { files, .. } => files.iter().map(|(from, _)| from.clone()).collect(),
            Self::Checked { paths, .. } => paths.clone(),
            Self::Confined { request, .. } => request.sources(),
            Self::MakeDir { .. } | Self::Touch(_) | Self::EmptyTrash { .. } | Self::Invert(_) => {
                Vec::new()
            }
        }
    }
}

impl Request {
    /// If files are copied or moved with this, and which of the two.
    pub fn moves(&self) -> Option<bool> {
        match self {
            Self::Transfer(items) => Some(items.iter().any(|i| i.mode == Mode::Move)),
            Self::Into { mode, .. } => Some(*mode == Mode::Move),
            Self::Checked { request, .. } | Self::Confined { request, .. } => request.moves(),
            _ => None,
        }
    }

    /// The files that may get another name in their own directory.
    pub fn renamed(&self) -> HashSet<PathBuf> {
        let same_dir = |from: &Path, to: &Path| from.parent() == to.parent();
        match self {
            Self::Rename { from, .. } => HashSet::from([from.clone()]),
            Self::RenameMany(pairs) => pairs.iter().map(|(from, _)| from.clone()).collect(),
            Self::Transfer(items) => items
                .iter()
                .filter(|i| i.mode == Mode::Move && same_dir(&i.from, &i.to))
                .map(|i| i.from.clone())
                .collect(),
            Self::Into {
                files,
                mode: Mode::Move,
                ..
            } => files.iter().map(|(from, _)| from.clone()).collect(),
            Self::Invert(journal) => journal
                .steps
                .iter()
                .filter_map(|step| match step {
                    Step::Move { from, to, .. } if same_dir(from, to) => Some(to.clone()),
                    _ => None,
                })
                .collect(),
            Self::Checked { request, .. } | Self::Confined { request, .. } => request.renamed(),
            _ => HashSet::new(),
        }
    }
}

/// A file that is now somewhere else, for whoever remembers its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub from: PathBuf,
    pub to: PathBuf,
    pub trashed: bool,
}

/// What an operation did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub steps: Vec<Step>,
    pub errors: Vec<(PathBuf, Text)>,
    /// How many there were, kept or not.
    pub failed: u64,
    pub warnings: Vec<Text>,
    /// Files, links and directories asked for that are where they should.
    pub done: u64,
    pub skipped: u64,
    pub cancelled: bool,
    /// Left alone because their file system has no trash.
    pub no_trash: Vec<PathBuf>,
    /// Files that were gone before starting: nothing was touched.
    pub missing: Vec<PathBuf>,
    /// Some of it is beyond the limit: nothing was touched.
    pub refused: bool,
    /// The trashes that were not emptied, for the same reason.
    pub spared: Vec<PathBuf>,
}

impl Report {
    pub fn moved(&self) -> impl Iterator<Item = Moved> + '_ {
        self.steps.iter().filter_map(|step| match step {
            Step::Move {
                from, to, added, ..
            } => Some(Moved {
                from: from.clone(),
                to: to.clone(),
                trashed: added.is_some(),
            }),
            _ => None,
        })
    }

    /// The first thing that appeared outside the trash.
    pub fn arrived(&self) -> Option<&Path> {
        // A name that was only passed through does not count.
        let left = |path: &Path| {
            self.steps
                .iter()
                .any(|s| matches!(s, Step::Move { from, .. } if from == path))
        };
        let several = self.steps.len() > 1;
        self.steps.iter().find_map(|step| match step {
            Step::Move {
                to, added: None, ..
            } if !(several && left(to)) => Some(to.as_path()),
            Step::Create { path, .. } => Some(path.as_path()),
            _ => None,
        })
    }

    pub(super) fn fail(&mut self, path: &Path, message: impl Into<Text>) {
        self.failed += 1;
        if self.errors.len() < MAX_ERRORS {
            self.errors.push((path.to_path_buf(), message.into()));
        }
    }
}

#[derive(Clone)]
pub struct Engine {
    pub sys: Arc<dyn Sys>,
    pub trash: Trash,
    /// Workers for small files.
    pub threads: usize,
}

impl Engine {
    /// Runs an operation to its end. Blocks: call it from a worker.
    pub fn run(&self, request: &Request, control: &Control) -> Report {
        self.run_within(request, None, control)
    }

    fn run_within(&self, request: &Request, limit: Option<&Limit>, control: &Control) -> Report {
        if let Request::Confined { limit, request } = request {
            return match check(request, limit, &self.trash) {
                Ok(()) => self.run_within(request, Some(limit), control),
                Err(why) => {
                    let mut report = Report {
                        refused: true,
                        ..Report::default()
                    };
                    report.fail(Path::new(""), why);
                    report
                }
            };
        }
        if let Request::Checked { paths, request } = request {
            let gone = |e: io::Error| {
                matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                )
            };
            let missing: Vec<PathBuf> = paths
                .iter()
                .filter(|path| path.symlink_metadata().is_err_and(gone))
                .cloned()
                .collect();
            if missing.is_empty() {
                return self.run_within(request, limit, control);
            }
            // Those that are left may not be the ones that were wanted.
            return Report {
                missing,
                ..Report::default()
            };
        }
        let run = Run {
            sys: &*self.sys,
            trash: &self.trash,
            limit,
            threads: self.threads.max(1),
            control,
            refused: Refused::default(),
            report: Mutex::default(),
            losses: Mutex::default(),
            staged: Mutex::default(),
        };
        match request {
            Request::Transfer(items) => run.transfer(items),
            Request::Trash(paths) => run.send_to_trash(paths),
            Request::Delete(paths) => run.delete(paths),
            Request::Rename { from, to } => run.rename(from, to),
            Request::RenameMany(pairs) => run.rename_many(pairs),
            Request::Link { items, relative } => run.link(items, *relative),
            Request::MakeDir { paths, parents } => run.make_dirs(paths, *parents),
            Request::Touch(paths) => run.touch(paths),
            Request::Chmod { paths, change } => run.chmod(paths, change),
            Request::Into { files, dest, mode } => run.put_into(files, dest, *mode),
            Request::EmptyTrash { near } => run.empty_trash(near),
            Request::Invert(journal) => run.invert(journal),
            // Seen to above.
            Request::Checked { .. } | Request::Confined { .. } => {}
        }
        let losses = run.losses.into_inner().unwrap_or_else(|e| e.into_inner());
        let mut report = run.report.into_inner().unwrap_or_else(|e| e.into_inner());
        report.warnings.extend(losses.describe());
        report.cancelled = control.is_cancelled();
        report
    }
}

pub(super) struct Run<'a> {
    sys: &'a dyn Sys,
    trash: &'a Trash,
    limit: Option<&'a Limit>,
    threads: usize,
    pub(super) control: &'a Control,
    refused: Refused,
    report: Mutex<Report>,
    losses: Mutex<Losses>,
    /// Where what came out of archives waits to be moved.
    pub(super) staged: Mutex<Staging>,
}

/// An item with nothing left to decide.
struct Ready {
    item: Item,
    stat: Stat,
    /// Send to the trash what is at the destination.
    replace: bool,
}

/// First copy of each file with several names, to link the others to it.
type Links = HashMap<((u32, u32), u64), PathBuf>;

/// What each worker keeps between files.
#[derive(Default)]
struct Scratch {
    buffer: Vec<u8>,
    losses: Losses,
}

/// A copied file at its destination; its source, if it moves, still there.
struct Landed {
    ready: Ready,
    replaced: Option<Box<Step>>,
    copied: Copied,
}

enum Placed {
    Done(Option<Box<Step>>),
    /// Something took the name meanwhile.
    Occupied,
}

/// A directory copied under a temporary name.
#[derive(Default)]
struct Tree {
    /// What was copied, parents first, to delete it when moving.
    manifest: Vec<(PathBuf, Stat)>,
    complete: bool,
    newest: (i64, u32),
}

pub(super) fn now() -> (i64, u32) {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or((0, 0), |d| (d.as_secs() as i64, d.subsec_nanos()))
}

pub(super) fn temporary(near: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Relaxed);
    near.with_file_name(format!(".ferruxe-{}-{n}.part", std::process::id()))
}

/// `foto (2).jpg`, `datos (2).tar.gz`.
pub fn with_number(path: &Path, n: u64) -> PathBuf {
    let name = path.file_name().unwrap_or_default().as_bytes();
    let mut dot = name
        .iter()
        .rposition(|&b| b == b'.')
        .filter(|&i| i > 0)
        .unwrap_or(name.len());
    if name[..dot].ends_with(b".tar") && dot > 4 {
        dot -= 4;
    }
    let mut out = name[..dot].to_vec();
    out.extend(format!(" ({n})").bytes());
    out.extend(&name[dot..]);
    path.with_file_name(OsString::from_vec(out))
}

fn free_name(path: &Path) -> PathBuf {
    (2..)
        .map(|n| with_number(path, n))
        .find(|p| Stat::of(p).is_err())
        .expect("some number is free")
}

/// Gives other names to those that would land on another of the same request,
/// or on one that is in its place already. `None` if there are none.
pub fn told_apart(pairs: &[(PathBuf, PathBuf)], moves: bool) -> Option<Vec<PathBuf>> {
    let mut times: HashMap<&Path, usize> = HashMap::new();
    for (_, to) in pairs {
        *times.entry(to).or_default() += 1;
    }
    if times.values().all(|n| *n == 1) {
        return None;
    }
    let mut taken: HashSet<PathBuf> = pairs
        .iter()
        .filter(|(from, to)| from == to || times[to.as_path()] == 1)
        .map(|(_, to)| to.clone())
        .collect();
    let named = pairs.iter().map(|(from, to)| {
        let stays = times[to.as_path()] == 1 || (moves && from == to);
        if stays || taken.insert(to.clone()) {
            return to.clone();
        }
        (2..)
            .map(|n| with_number(to, n))
            .find(|to| taken.insert(to.clone()))
            .expect("some number is free")
    });
    Some(named.collect())
}

/// The destination is the directory itself or something inside it. Compares
/// files and not names, so links and bind mounts do not fool it.
fn inside_itself(from: &Stat, to: &Path) -> bool {
    let Some(parent) = to.parent().and_then(|p| fs::canonicalize(p).ok()) else {
        return false;
    };
    from.is_dir()
        && parent
            .ancestors()
            .any(|dir| Stat::of(dir).is_ok_and(|s| s.same_file(from)))
}

/// Errors after which going on makes no sense.
fn is_fatal(e: &io::Error) -> bool {
    e.raw_os_error().is_some_and(|code| {
        matches!(
            Errno::from_raw_os_error(code),
            Errno::NOSPC | Errno::DQUOT | Errno::ROFS
        )
    })
}

fn is_code(e: &io::Error, errno: Errno) -> bool {
    e.raw_os_error() == Some(errno.raw_os_error())
}

/// Removes our own temporary tree, even with read-only directories in it.
pub(super) fn remove_temporary(path: &Path) {
    let Ok(stat) = Stat::of(path) else { return };
    if !stat.is_dir() {
        let _ = fs::remove_file(path);
        return;
    }
    if fs::remove_dir_all(path).is_ok() {
        return;
    }
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(entry.path());
            }
        }
    }
    let _ = fs::remove_dir_all(path);
}

/// Something about a file.
fn at(path: &Path, why: &'static str) -> Text {
    Text::new("error-at")
        .with("path", path.to_string_lossy())
        .with("why", Text::new(why))
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Run<'_> {
    pub(super) fn report(&self) -> MutexGuard<'_, Report> {
        lock(&self.report)
    }

    pub(super) fn fail(&self, path: &Path, error: &io::Error) {
        self.report().fail(path, explain(error));
    }

    fn copier(&self) -> Copier<'_> {
        Copier {
            sys: self.sys,
            control: self.control,
            refused: &self.refused,
        }
    }

    // --- Copy and move ---------------------------------------------------

    fn transfer(&self, items: &[Item]) {
        let items = self.unpack(items);
        self.transfer_real(&items);
        self.forget_stages();
    }

    fn transfer_real(&self, items: &[Item]) {
        let mut todo: VecDeque<(Item, Option<Choice>)> = VecDeque::new();
        let mut directories = 0;
        for item in items {
            match Stat::of(&item.from) {
                Ok(stat) if inside_itself(&stat, &item.to) => {
                    self.report().fail(&item.from, "ops-inside-itself");
                }
                Ok(stat) => {
                    if stat.is_dir() {
                        directories += 1;
                    } else if !self.is_staged(&item.from) {
                        self.control.expect(1, stat.size);
                    }
                    todo.push_back((item.clone(), None));
                }
                Err(e) => self.fail(&item.from, &e),
            }
        }
        self.control.set_counted(directories == 0);

        let mut links = Links::new();
        let mut policy: Option<Choice> = None;
        let mut deferred: HashMap<u64, Item> = HashMap::new();
        let mut next_id = 0;
        // Directories merged into others, to remove once they are empty.
        let mut emptied: Vec<PathBuf> = Vec::new();
        loop {
            if self.control.check().is_err() {
                break;
            }
            let answer = if todo.is_empty() && !deferred.is_empty() {
                self.control.set_counted(true);
                match self.control.wait_answer() {
                    Ok(answer) => Some(answer),
                    Err(_) => break,
                }
            } else {
                self.control.try_answer()
            };
            if let Some(answer) = answer {
                self.settle(answer, &mut policy, &mut deferred, &mut todo);
                continue;
            }
            if todo.is_empty() {
                break;
            }

            // As many files as there are in a row, or one directory.
            let mut batch = Vec::new();
            let mut tree = None;
            while let Some((item, choice)) = todo.pop_front() {
                match self.prepare(item, choice, policy) {
                    Prepared::Ready(ready) if ready.stat.is_dir() => {
                        tree = Some(ready);
                        break;
                    }
                    Prepared::Ready(ready) => batch.push(ready),
                    Prepared::Conflict(item, source, target) => {
                        next_id += 1;
                        self.control.add_conflict(Conflict {
                            id: next_id,
                            from: item.from.clone(),
                            origin: self.origin(&item.from),
                            to: item.to.clone(),
                            source,
                            target,
                        });
                        deferred.insert(next_id, item);
                    }
                    Prepared::Expand(item, children) => {
                        if item.mode == Mode::Move {
                            emptied.push(item.from);
                        }
                        for child in children.into_iter().rev() {
                            todo.push_front((child, None));
                        }
                    }
                    Prepared::Nothing => {}
                }
                if batch.len() >= 4096 {
                    break;
                }
            }
            let mut taken = Vec::new();
            let batch = self.rename_all(batch, &mut taken);
            taken.extend(self.copy_files(batch, &mut links));
            if let Some(ready) = tree
                && self.control.check().is_ok()
                && let Some(ready) = self.rename_all(vec![ready], &mut taken).pop()
            {
                taken.extend(self.copy_directory(ready, &mut links));
            }
            // They are in conflict now: the next round asks.
            for item in taken {
                todo.push_front((item, None));
            }
        }
        self.control.set_counted(true);
        // Children were expanded after their parents.
        for dir in emptied.iter().rev() {
            if let Ok(stat) = Stat::of(dir)
                && fs::remove_dir(dir).is_ok()
            {
                self.report().steps.push(Step::RemoveDir {
                    path: dir.clone(),
                    stat,
                });
            }
        }
    }

    fn settle(
        &self,
        answer: Answer,
        policy: &mut Option<Choice>,
        deferred: &mut HashMap<u64, Item>,
        todo: &mut VecDeque<(Item, Option<Choice>)>,
    ) {
        let conflicts = self.control.conflicts();
        let mut accept = |conflict: &Conflict| {
            if conflict.allows(answer.choice)
                && let Some(item) = deferred.remove(&conflict.id)
            {
                self.control.remove_conflict(conflict.id);
                todo.push_back((item, Some(answer.choice)));
            }
        };
        if answer.all {
            *policy = Some(answer.choice);
            conflicts.iter().for_each(accept);
        } else if let Some(conflict) = conflicts.iter().find(|c| c.id == answer.conflict) {
            accept(conflict);
        }
    }

    fn prepare(&self, mut item: Item, choice: Option<Choice>, policy: Option<Choice>) -> Prepared {
        let stat = match Stat::of(&item.from) {
            Ok(stat) => stat,
            Err(e) => {
                self.fail(&item.from, &e);
                return Prepared::Nothing;
            }
        };
        let target = match Stat::of(&item.to) {
            Ok(target) => target,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Prepared::Ready(Ready {
                    item,
                    stat,
                    replace: false,
                });
            }
            Err(e) => {
                self.fail(&item.to, &e);
                return Prepared::Nothing;
            }
        };
        let conflict = Conflict {
            id: 0,
            from: item.from.clone(),
            origin: self.origin(&item.from),
            to: item.to.clone(),
            source: stat,
            target,
        };
        let Some(choice) = choice.or(policy).filter(|c| conflict.allows(*c)) else {
            return Prepared::Conflict(item, stat, target);
        };
        let replace = match choice {
            Choice::Skip => false,
            Choice::Newest => stat.mtime > target.mtime,
            Choice::Overwrite => true,
            Choice::Rename => {
                item.to = free_name(&item.to);
                return Prepared::Ready(Ready {
                    item,
                    stat,
                    replace: false,
                });
            }
            Choice::Merge => {
                let entries =
                    fs::read_dir(&item.from).and_then(Iterator::collect::<io::Result<Vec<_>>>);
                return match entries {
                    Ok(entries) => {
                        let mut names: Vec<OsString> =
                            entries.into_iter().map(|e| e.file_name()).collect();
                        names.sort_unstable();
                        let children = names.iter().map(|name| Item {
                            from: item.from.join(name),
                            to: item.to.join(name),
                            mode: item.mode,
                        });
                        let children: Vec<Item> = children.collect();
                        for child in &children {
                            if let Ok(stat) = Stat::of(&child.from)
                                && !stat.is_dir()
                                && !self.is_staged(&child.from)
                            {
                                self.control.expect(1, stat.size);
                            }
                        }
                        Prepared::Expand(item, children)
                    }
                    Err(e) => {
                        self.fail(&item.from, &e);
                        Prepared::Nothing
                    }
                };
            }
        };
        if !replace {
            self.report().skipped += 1;
            if !stat.is_dir() && !self.is_staged(&item.from) {
                self.control.add_file();
                self.control.add_bytes(stat.size);
            }
            return Prepared::Nothing;
        }
        // Replacing a directory that holds the source would take it along.
        if inside_itself(&target, &item.from) {
            self.report().fail(&item.to, "ops-holds-source");
            return Prepared::Nothing;
        }
        Prepared::Ready(Ready {
            item,
            stat,
            replace,
        })
    }

    /// Moves what a rename can move, and gives back the rest. `taken` gets
    /// those whose name was taken meanwhile.
    fn rename_all(&self, batch: Vec<Ready>, taken: &mut Vec<Item>) -> Vec<Ready> {
        let mut rest = Vec::new();
        for ready in batch {
            if ready.item.mode == Mode::Copy || self.control.check().is_err() {
                rest.push(ready);
                continue;
            }
            let Item { from, to, .. } = &ready.item;
            let note = Trash::info(from).filter(|_| self.trash.holds(from));
            match self.place(from, to, ready.replace) {
                Ok(Placed::Done(replaced)) => {
                    if let Some(note) = &note {
                        let _ = fs::remove_file(&note.path);
                    }
                    let stat = Stat::of(to).unwrap_or(ready.stat);
                    if !stat.is_dir() && !self.is_staged(from) {
                        self.control.add_file();
                        self.control.add_bytes(stat.size);
                    }
                    let mut report = self.report();
                    report.done += 1;
                    report.steps.extend(replaced.map(|step| *step));
                    report.steps.push(Step::Move {
                        from: from.clone(),
                        to: to.clone(),
                        was: ready.stat,
                        stat,
                        added: None,
                        removed: note,
                    });
                }
                Ok(Placed::Occupied) => taken.push(ready.item),
                Err(e) if is_code(&e, Errno::XDEV) => rest.push(ready),
                Err(e) => self.fail(from, &e),
            }
        }
        rest
    }

    /// Gives a file its final name. What was there goes to the trash first,
    /// and comes back if the name cannot be given after all.
    fn place(&self, from: &Path, to: &Path, replace: bool) -> io::Result<Placed> {
        let replaced = if replace && Stat::of(to).is_ok() {
            let (target, info) = self
                .trash
                .put(self.sys, to)
                .map_err(|e| failure(Text::new("ops-cannot-trash-old").with("why", explain(&e))))?;
            let stat = Stat::of(&target)?;
            Some((target, info, stat))
        } else {
            None
        };
        match self.sys.rename(from, to) {
            Ok(()) => Ok(Placed::Done(replaced.map(|(target, info, stat)| {
                Box::new(Step::Move {
                    from: to.to_path_buf(),
                    to: target,
                    was: stat,
                    stat,
                    added: Some(info),
                    removed: None,
                })
            }))),
            Err(e) => {
                if let Some((target, info, _)) = replaced
                    && self.sys.rename(&target, to).is_ok()
                {
                    let _ = fs::remove_file(&info.path);
                }
                if is_code(&e, Errno::EXIST) {
                    return Ok(Placed::Occupied);
                }
                Err(e)
            }
        }
    }

    /// Runs `work` on what `feed` hands out: small tasks in several threads,
    /// large ones in one.
    fn pool<T: Send>(
        &self,
        feed: impl FnOnce(&mut dyn FnMut(T, u64)),
        work: impl Fn(T, &mut Scratch) + Sync,
    ) {
        let work = &work;
        let ahead = &AtomicUsize::new(0);
        let drain = move |tasks: &Mutex<Receiver<T>>| {
            let mut scratch = Scratch::default();
            loop {
                let next = lock(tasks).recv();
                let Ok(task) = next else { break };
                ahead.fetch_sub(1, Relaxed);
                work(task, &mut scratch);
            }
            lock(&self.losses).merge(scratch.losses);
        };
        let (small, small_tasks) = channel();
        let (large, large_tasks) = channel();
        let (small_tasks, large_tasks) = (&Mutex::new(small_tasks), &Mutex::new(large_tasks));
        std::thread::scope(|scope| {
            for _ in 0..self.threads {
                scope.spawn(move || drain(small_tasks));
            }
            if self.threads > 1 {
                scope.spawn(move || drain(large_tasks));
            }
            feed(&mut |task, size| {
                // Memory, not speed, is why this has a limit.
                while ahead.load(Relaxed) >= AHEAD {
                    std::thread::sleep(Duration::from_millis(1));
                }
                ahead.fetch_add(1, Relaxed);
                let is_large = size >= LARGE && self.threads > 1;
                let lane = if is_large { &large } else { &small };
                let _ = lane.send(task);
            });
            drop(small);
            drop(large);
        });
    }

    /// Copies files, each through its temporary. Gives back those whose name
    /// was taken meanwhile.
    fn copy_files(&self, batch: Vec<Ready>, links: &mut Links) -> Vec<Item> {
        if batch.is_empty() {
            return Vec::new();
        }
        let copier = self.copier();
        let landed: Mutex<Vec<Landed>> = Mutex::default();
        let occupied: Mutex<Vec<Item>> = Mutex::default();
        // Those that found no room while others were taking it.
        let crowded: Mutex<Vec<Ready>> = Mutex::default();
        let single = |ready: Ready, first: Option<&Path>, scratch: &mut Scratch, alone: bool| {
            let Item { from, to, mode } = &ready.item;
            let part = temporary(to);
            let linked = first.is_some_and(|f| fs::hard_link(f, &part).is_ok());
            let copied = if linked {
                self.control.add_bytes(ready.stat.size);
                Ok(Copied {
                    stat: ready.stat,
                    changed: false,
                })
            } else {
                copier.copy(
                    from,
                    &ready.stat,
                    &part,
                    *mode == Mode::Move,
                    &mut scratch.buffer,
                    &mut scratch.losses,
                )
            };
            let copied = match copied {
                Ok(copied) => copied,
                Err(Fail::Cancelled) => return,
                Err(Fail::Io(e)) if !alone && is_fatal(&e) && !is_code(&e, Errno::ROFS) => {
                    return lock(&crowded).push(ready);
                }
                Err(Fail::Io(e)) => return self.fail(from, &e),
            };
            match self.place(&part, to, ready.replace) {
                Ok(Placed::Done(replaced)) => {
                    self.control.add_file();
                    lock(&landed).push(Landed {
                        ready,
                        replaced,
                        copied,
                    });
                }
                Ok(Placed::Occupied) => {
                    remove_temporary(&part);
                    lock(&occupied).push(ready.item);
                }
                Err(e) => {
                    remove_temporary(&part);
                    self.fail(to, &e);
                }
            }
        };

        let mut later = Vec::new();
        self.pool(
            |send| {
                for ready in batch {
                    if self.control.check().is_err() {
                        break;
                    }
                    if ready.stat.is_file() && ready.stat.links > 1 {
                        let key = (ready.stat.dev, ready.stat.ino);
                        if links.contains_key(&key) {
                            later.push(ready);
                            continue;
                        }
                        links.insert(key, ready.item.to.clone());
                    }
                    let size = ready.stat.size;
                    send(ready, size);
                }
            },
            |ready, scratch| single(ready, None, scratch, false),
        );
        let mut scratch = Scratch::default();
        let again = std::mem::take(&mut *lock(&crowded));
        for ready in again {
            if self.control.check().is_err() {
                break;
            }
            single(ready, None, &mut scratch, true);
        }
        for ready in later {
            if self.control.check().is_err() {
                break;
            }
            let first = links.get(&(ready.stat.dev, ready.stat.ino)).cloned();
            single(ready, first.as_deref(), &mut scratch, true);
        }
        lock(&self.losses).merge(scratch.losses);
        self.finish_files(landed.into_inner().unwrap_or_else(|e| e.into_inner()));
        occupied.into_inner().unwrap_or_else(|e| e.into_inner())
    }

    /// Notes the copies, and deletes the sources of what was moved once the
    /// names of the copies are on the disk.
    fn finish_files(&self, landed: Vec<Landed>) {
        let mut synced: HashMap<PathBuf, bool> = HashMap::new();
        for Landed {
            ready,
            replaced,
            copied,
        } in landed
        {
            let Item { from, to, mode } = ready.item;
            let stat = Stat::of(&to).unwrap_or(copied.stat);
            let mut step = Step::Create {
                path: to.clone(),
                stat,
                limit: now().max(copied.stat.mtime),
            };
            let mut warning = None;
            if mode == Mode::Move {
                let parent = to.parent().unwrap_or(Path::new("/"));
                let safe = *synced
                    .entry(parent.to_path_buf())
                    .or_insert_with(|| self.sync_dir(parent).is_ok());
                let same =
                    !copied.changed && Stat::of(&from).is_ok_and(|now| now.unchanged(&copied.stat));
                let note = Trash::info(&from).filter(|_| self.trash.holds(&from));
                if !safe {
                    warning = Some("ops-not-synced");
                } else if !same {
                    warning = Some("ops-changed-kept");
                } else if let Err(e) = fs::remove_file(&from) {
                    self.fail(&from, &e);
                } else {
                    if let Some(note) = &note {
                        let _ = fs::remove_file(&note.path);
                    }
                    step = Step::Move {
                        from: from.clone(),
                        to,
                        was: copied.stat,
                        stat,
                        added: None,
                        removed: note,
                    };
                }
            } else if copied.changed {
                warning = Some("ops-changed");
            }
            let mut report = self.report();
            report.done += 1;
            report.steps.extend(replaced.map(|step| *step));
            report.steps.push(step);
            if let Some(warning) = warning {
                report.warnings.push(at(from.as_ref(), warning));
            }
        }
    }

    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        self.sys.sync(&File::open(dir)?)
    }

    /// Copies a directory under a temporary name and then gives it its own.
    /// Gives the item back if the name was taken meanwhile.
    fn copy_directory(&self, ready: Ready, links: &mut Links) -> Option<Item> {
        let Item { from, to, mode } = &ready.item;
        let part = temporary(to);
        self.control.set_counted(false);
        let tree = match self.copy_tree(from, &ready.stat, &part, links) {
            Ok(tree) => tree,
            Err(fail) => {
                remove_temporary(&part);
                links.retain(|_, path| !path.starts_with(&part));
                if let Fail::Io(e) = fail {
                    self.fail(from, &e);
                }
                return None;
            }
        };
        // One call for the whole tree: the alternative is one per file.
        let durable = *mode == Mode::Copy
            || File::open(&part)
                .and_then(|f| self.sys.sync_fs(&f))
                .inspect_err(|e| self.fail(to, e))
                .is_ok();
        let replaced = match self.place(&part, to, ready.replace) {
            Ok(Placed::Done(replaced)) => replaced,
            Ok(Placed::Occupied) => {
                remove_temporary(&part);
                links.retain(|_, path| !path.starts_with(&part));
                return Some(ready.item);
            }
            Err(e) => {
                remove_temporary(&part);
                links.retain(|_, path| !path.starts_with(&part));
                self.fail(to, &e);
                return None;
            }
        };
        for path in links.values_mut() {
            if let Ok(rest) = path.strip_prefix(&part) {
                *path = to.join(rest);
            }
        }
        let stat = Stat::of(to).unwrap_or(ready.stat);
        let mut step = Step::Create {
            path: to.clone(),
            stat,
            limit: now().max(tree.newest),
        };
        let mut warning = None;
        if *mode == Mode::Move {
            let parent = to.parent().unwrap_or(Path::new("/"));
            if !durable || !tree.complete || self.sync_dir(parent).is_err() {
                warning = Some("ops-incomplete-kept");
            } else {
                let note = Trash::info(from).filter(|_| self.trash.holds(from));
                let closed = self.closed(&tree.manifest);
                if let Err(path) = closed {
                    self.report()
                        .warnings
                        .push(at(&path, "ops-undeletable-kept"));
                } else if self.delete_copied(&tree.manifest, &closed.unwrap_or_default()) {
                    if let Some(note) = &note {
                        let _ = fs::remove_file(&note.path);
                    }
                    step = Step::Move {
                        from: from.clone(),
                        to: to.clone(),
                        was: ready.stat,
                        stat,
                        added: None,
                        removed: note,
                    };
                } else {
                    warning = Some("ops-changed-partly-kept");
                }
            }
        }
        let mut report = self.report();
        report.done += 1;
        report.steps.extend(replaced.map(|step| *step));
        report.steps.push(step);
        if let Some(warning) = warning {
            report.warnings.push(at(from.as_ref(), warning));
        }
        None
    }

    /// Read-only directories of the tree that must be opened to empty them.
    /// Only their owner may do that, and not even root on behalf of others:
    /// the error is the first path that cannot be deleted.
    fn closed<'m>(
        &self,
        manifest: &'m [(PathBuf, Stat)],
    ) -> Result<Vec<&'m (PathBuf, Stat)>, PathBuf> {
        let writable = |path: &Path| {
            let wanted = Access::WRITE_OK | Access::EXEC_OK;
            accessat(CWD, path, wanted, AtFlags::EACCESS).is_ok()
        };
        // The directory that holds the tree was not asked to be moved.
        if let Some((top, _)) = manifest.first()
            && !top.parent().is_some_and(writable)
        {
            return Err(top.clone());
        }
        let mut closed = Vec::new();
        for item in manifest.iter().filter(|(_, stat)| stat.is_dir()) {
            let (path, stat) = item;
            if stat.uid == self.sys.user() {
                if stat.mode & 0o300 != 0o300 {
                    closed.push(item);
                }
            } else if stat.mode & 0o222 == 0 || !writable(path) {
                return Err(path.clone());
            }
        }
        Ok(closed)
    }

    /// Deletes exactly what was copied and has not changed since. `closed`
    /// are the directories to open first.
    fn delete_copied(&self, manifest: &[(PathBuf, Stat)], closed: &[&(PathBuf, Stat)]) -> bool {
        let set_mode = |path: &Path, stat: &Stat, mode: u32| {
            // Through the directory itself: the name may lead elsewhere now.
            let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW;
            let dir = fs::OpenOptions::new()
                .read(true)
                .custom_flags(flags.bits() as i32)
                .open(path);
            if let Ok(dir) = dir
                && Stat::of_file(&dir).is_ok_and(|now| now.same_file(stat))
            {
                let _ = dir.set_permissions(fs::Permissions::from_mode(mode & 0o7777));
            }
        };
        for (path, stat) in closed {
            set_mode(path, stat, stat.mode | 0o300);
        }
        let mut all = true;
        for (path, stat) in manifest.iter().rev() {
            let removed = if stat.is_dir() {
                fs::remove_dir(path).is_ok()
            } else {
                Stat::of(path).is_ok_and(|now| now.unchanged(stat)) && fs::remove_file(path).is_ok()
            };
            all &= removed;
        }
        if !all {
            for (path, stat) in closed.iter().rev() {
                set_mode(path, stat, stat.mode);
            }
        }
        all
    }

    /// Walks and copies at the same time. The error is one that leaves no
    /// tree at all; those of single files are noted apart.
    fn copy_tree(
        &self,
        from: &Path,
        stat: &Stat,
        to: &Path,
        links: &mut Links,
    ) -> Result<Tree, Fail> {
        struct Task {
            from: PathBuf,
            to: PathBuf,
            stat: Stat,
        }
        let copier = self.copier();
        let fatal: Mutex<Option<io::Error>> = Mutex::default();
        let stop = AtomicBool::new(false);
        let manifest: Mutex<Vec<(PathBuf, Stat)>> = Mutex::default();
        let incomplete = AtomicBool::new(false);
        let failed = |path: &Path, e: io::Error| {
            incomplete.store(true, Relaxed);
            if is_fatal(&e) {
                stop.store(true, Relaxed);
                lock(&fatal).get_or_insert(e);
            } else {
                self.fail(path, &e);
            }
        };
        let copy = |task: Task, scratch: &mut Scratch| {
            if stop.load(Relaxed) {
                return;
            }
            let copied = copier.copy(
                &task.from,
                &task.stat,
                &task.to,
                false,
                &mut scratch.buffer,
                &mut scratch.losses,
            );
            match copied {
                Ok(copied) => {
                    self.control.add_file();
                    if copied.changed {
                        incomplete.store(true, Relaxed);
                        self.report().warnings.push(at(&task.from, "ops-changed"));
                    }
                    lock(&manifest).push((task.from, copied.stat));
                }
                Err(Fail::Cancelled) => stop.store(true, Relaxed),
                Err(Fail::Io(e)) => failed(&task.from, e),
            }
        };

        // Parents first; metadata goes in the other order, at the end.
        let mut directories: Vec<(PathBuf, PathBuf, Stat)> = Vec::new();
        let mut later: Vec<(PathBuf, Task)> = Vec::new();
        let mut newest = stat.mtime;
        DirBuilder::new().mode(0o700).create(to)?;
        self.pool(
            |send| {
                let mut stack = vec![(from.to_path_buf(), to.to_path_buf(), *stat)];
                while let Some((from, to, stat)) = stack.pop() {
                    if stop.load(Relaxed) || self.control.check().is_err() {
                        return;
                    }
                    let entries = match fs::read_dir(&from) {
                        Ok(entries) => entries,
                        Err(e) => {
                            failed(&from, e);
                            directories.push((from, to, stat));
                            continue;
                        }
                    };
                    directories.push((from.clone(), to.clone(), stat));
                    for entry in entries {
                        let entry = match entry {
                            Ok(entry) => entry,
                            Err(e) => {
                                failed(&from, e);
                                break;
                            }
                        };
                        let name = entry.file_name();
                        let task = |stat| Task {
                            from: from.join(&name),
                            to: to.join(&name),
                            stat,
                        };
                        let path = from.join(&name);
                        let stat = match Stat::of(&path) {
                            Ok(stat) => stat,
                            Err(e) => {
                                failed(&path, e);
                                continue;
                            }
                        };
                        newest = newest.max(stat.mtime);
                        if stat.is_dir() {
                            let to = to.join(&name);
                            match DirBuilder::new().mode(0o700).create(&to) {
                                Ok(()) => stack.push((path, to, stat)),
                                Err(e) => failed(&path, e),
                            }
                            continue;
                        }
                        self.control.expect(1, stat.size);
                        if stat.is_file() && stat.links > 1 {
                            let key = (stat.dev, stat.ino);
                            if let Some(first) = links.get(&key) {
                                later.push((first.clone(), task(stat)));
                                continue;
                            }
                            links.insert(key, to.join(&name));
                        }
                        send(task(stat), stat.size);
                    }
                }
                self.control.set_counted(true);
            },
            copy,
        );
        let mut scratch = Scratch::default();
        for (first, task) in later {
            if stop.load(Relaxed) || self.control.check().is_err() {
                break;
            }
            if fs::hard_link(&first, &task.to).is_ok() {
                self.control.add_file();
                self.control.add_bytes(task.stat.size);
                lock(&manifest).push((task.from, task.stat));
            } else {
                copy(task, &mut scratch);
            }
        }
        if let Some(e) = lock(&fatal).take() {
            return Err(Fail::Io(e));
        }
        self.control.check()?;
        for (from, to, stat) in directories.iter().rev() {
            match (File::open(from), File::open(to)) {
                (Ok(source), Ok(target)) => {
                    let created = Stat::of_file(&target)?;
                    preserve(
                        &Object::File(&source),
                        stat,
                        &target,
                        &created,
                        &mut scratch.losses,
                    );
                }
                _ => scratch.losses.add("ops-lost-mode"),
            }
        }
        lock(&self.losses).merge(scratch.losses);
        let mut all: Vec<(PathBuf, Stat)> = directories
            .into_iter()
            .map(|(from, _, stat)| (from, stat))
            .collect();
        all.append(&mut lock(&manifest));
        Ok(Tree {
            manifest: all,
            complete: !incomplete.load(Relaxed),
            newest,
        })
    }

    // --- Trash, delete, create -------------------------------------------

    fn send_to_trash(&self, paths: &[PathBuf]) {
        self.control.expect(paths.len() as u64, 0);
        self.control.set_counted(true);
        for path in paths {
            if self.control.check().is_err() {
                return;
            }
            if let Err(e) = Stat::of(path) {
                self.fail(path, &e);
                continue;
            }
            if self.trash.holds(path) {
                self.report().fail(path, "ops-already-in-trash");
                continue;
            }
            let (target, info) = match self.trash.reserve(path) {
                Ok(place) => place,
                Err(_) => {
                    self.report().no_trash.push(path.clone());
                    continue;
                }
            };
            match self.sys.rename(path, &target) {
                Ok(()) => {
                    self.control.add_file();
                    let Ok(stat) = Stat::of(&target) else {
                        continue;
                    };
                    let mut report = self.report();
                    report.done += 1;
                    report.steps.push(Step::Move {
                        from: path.clone(),
                        to: target,
                        was: stat,
                        stat,
                        added: Some(info),
                        removed: None,
                    });
                }
                Err(e) => {
                    let _ = fs::remove_file(&info.path);
                    if is_code(&e, Errno::XDEV) {
                        self.report().no_trash.push(path.clone());
                    } else {
                        self.fail(path, &e);
                    }
                }
            }
        }
    }

    fn delete(&self, paths: &[PathBuf]) {
        self.control.expect(paths.len() as u64, 0);
        self.control.set_counted(true);
        for path in paths {
            let note = Trash::info(path).filter(|_| self.trash.holds(path));
            match self.delete_one(path) {
                Ok(true) => {
                    if let Some(note) = note {
                        let _ = fs::remove_file(note.path);
                    }
                    self.control.add_file();
                    self.report().done += 1;
                }
                Ok(false) => return,
                Err(e) => self.fail(path, &e),
            }
        }
    }

    /// False when cancelled. Links are removed and never followed.
    fn delete_one(&self, path: &Path) -> io::Result<bool> {
        if self.control.check().is_err() {
            return Ok(false);
        }
        if !Stat::of(path)?.is_dir() {
            fs::remove_file(path)?;
            return Ok(true);
        }
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if self.control.check().is_err() {
                return Ok(false);
            }
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
        fs::remove_dir(path)?;
        Ok(true)
    }

    fn rename(&self, from: &Path, to: &Path) {
        let result = self.sys.rename(from, to).and_then(|()| Stat::of(to));
        match result {
            Ok(stat) => {
                let mut report = self.report();
                report.done += 1;
                report.steps.push(Step::Move {
                    from: from.to_path_buf(),
                    to: to.to_path_buf(),
                    was: stat,
                    stat,
                    added: None,
                    removed: None,
                });
            }
            Err(e) if is_code(&e, Errno::EXIST) => self.fail(to, &e),
            Err(e) => self.fail(from, &e),
        }
    }

    fn rename_many(&self, pairs: &[(PathBuf, PathBuf)]) {
        let pairs: Vec<(PathBuf, PathBuf)> =
            pairs.iter().filter(|(a, b)| a != b).cloned().collect();
        self.control.expect(pairs.len() as u64, 0);
        self.control.set_counted(true);
        let apart = match rename::check(&pairs) {
            Ok(apart) => apart,
            Err((path, why)) => {
                return self
                    .report()
                    .fail(&path, Text::new("ops-nothing-touched").with("why", why));
            }
        };
        let mut done: Vec<Step> = Vec::new();
        for (from, to) in rename::order(&pairs, &apart) {
            let renamed = self
                .control
                .check()
                .map_err(|_| (from.clone(), None))
                .and_then(|()| {
                    self.sys
                        .rename(&from, &to)
                        .and_then(|()| Stat::of(&to))
                        .map_err(|e| (from.clone(), Some(e)))
                });
            match renamed {
                Ok(stat) => done.push(Step::Move {
                    from,
                    to,
                    was: stat,
                    stat,
                    added: None,
                    removed: None,
                }),
                Err((path, error)) => {
                    if let Some(e) = error {
                        self.fail(&path, &e);
                    }
                    return self.roll_back(done);
                }
            }
        }
        for _ in &pairs {
            self.control.add_file();
        }
        let mut report = self.report();
        report.done = pairs.len() as u64;
        report.steps = done;
    }

    /// Gives the old names back, newest first. What cannot go back stays
    /// noted, to be undone later.
    fn roll_back(&self, mut done: Vec<Step>) {
        while let Some(step) = done.last() {
            let Step::Move { from, to, .. } = step else {
                break;
            };
            if self.sys.rename(to, from).is_err() {
                break;
            }
            done.pop();
        }
        if !done.is_empty() {
            let mut report = self.report();
            report.warnings.push("ops-renamed-partly".into());
            report.steps = done;
        }
    }

    fn created(&self, path: &Path) {
        if let Ok(stat) = Stat::of(path) {
            let mut report = self.report();
            report.done += 1;
            report.steps.push(Step::Create {
                path: path.to_path_buf(),
                stat,
                limit: now(),
            });
        }
    }

    fn make_dirs(&self, paths: &[PathBuf], parents: bool) {
        for path in paths {
            // With `-p` the missing ones above are made first, each one a
            // step, so that undo takes them all away.
            let mut missing: Vec<&Path> = path
                .ancestors()
                .skip(1)
                .take_while(|p| parents && Stat::of(p).is_err())
                .collect();
            missing.reverse();
            if !(parents && path.is_dir()) {
                missing.push(path);
            }
            for dir in missing {
                if let Err(e) = fs::create_dir(dir) {
                    self.fail(dir, &e);
                    break;
                }
                self.created(dir);
            }
        }
    }

    fn touch(&self, paths: &[PathBuf]) {
        for path in paths {
            let new = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path);
            match new {
                Ok(_) => self.created(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let now = SystemTime::now();
                    let times = fs::FileTimes::new().set_accessed(now).set_modified(now);
                    match File::open(path).and_then(|f| f.set_times(times)) {
                        Ok(()) => self.report().done += 1,
                        Err(e) => self.fail(path, &e),
                    }
                }
                Err(e) => self.fail(path, &e),
            }
        }
    }

    fn chmod(&self, paths: &[PathBuf], change: &ModeChange) {
        for path in paths {
            let result = fs::metadata(path).and_then(|m| {
                let mode = change.apply(m.permissions().mode() & 0o7777);
                fs::set_permissions(path, fs::Permissions::from_mode(mode))
            });
            match result {
                Ok(()) => self.report().done += 1,
                Err(e) => self.fail(path, &e),
            }
        }
    }

    fn put_into(&self, files: &[(PathBuf, OsString)], dest: &Path, mode: Mode) {
        let items = landing(files, dest, mode);
        if items.len() > 1 && items.iter().all(|i| i.to == dest) {
            return self.report().fail(dest, "error-not-dir");
        }
        self.transfer(&items);
    }

    /// Only what is inside `files` and `info`, and never through a link.
    fn empty_trash(&self, near: &Path) {
        let inside = |trash: &PathBuf| self.limit.is_none_or(|l| l.admits(trash).is_ok());
        let (all, spared) = self.trash.to_empty(near).into_iter().partition(inside);
        self.report().spared = spared;
        let all: Vec<PathBuf> = all;
        for trash in all {
            for name in ["files", "info"] {
                let dir = trash.join(name);
                if !Stat::of(&dir).is_ok_and(|s| s.is_dir()) {
                    continue;
                }
                let entries = match fs::read_dir(&dir) {
                    Ok(entries) => entries,
                    Err(e) => {
                        self.fail(&dir, &e);
                        continue;
                    }
                };
                for entry in entries.flatten() {
                    // The note of a file that could not go stays with it.
                    let kept = name == "info"
                        && entry
                            .path()
                            .file_stem()
                            .is_some_and(|f| Stat::of(&trash.join("files").join(f)).is_ok());
                    if kept {
                        continue;
                    }
                    match self.delete_one(&entry.path()) {
                        Ok(true) if name == "files" => self.report().done += 1,
                        Ok(true) => {}
                        Ok(false) => return,
                        Err(e) => self.fail(&entry.path(), &e),
                    }
                }
            }
        }
    }

    fn link(&self, items: &[(PathBuf, PathBuf)], relative: bool) {
        for (from, to) in items {
            let target = if relative {
                relative_path(from, to).unwrap_or_else(|| from.clone())
            } else {
                from.clone()
            };
            let result = Stat::of(from).and_then(|_| std::os::unix::fs::symlink(target, to));
            match result {
                Ok(()) => self.created(to),
                Err(e) if e.kind() == io::ErrorKind::NotFound => self.fail(from, &e),
                Err(e) => self.fail(to, &e),
            }
        }
    }

    // --- Undo ------------------------------------------------------------

    fn invert(&self, journal: &Journal) {
        if let Err(why) = journal.check() {
            self.report().fail(
                Path::new(""),
                Text::new("ops-nothing-touched").with("why", why),
            );
            return;
        }
        let mut done = Vec::new();
        for step in journal.steps.iter().rev() {
            match self.undo(step) {
                Ok(step) => done.push(step),
                Err((path, e)) => {
                    self.fail(&path, &e);
                    // Put back what was undone, so that all or nothing is.
                    let mut stuck = false;
                    let mut left = Vec::new();
                    for step in done.iter().rev() {
                        if stuck || self.undo(step).is_err() {
                            stuck = true;
                            left.insert(0, step.clone());
                        }
                    }
                    let mut report = self.report();
                    if stuck {
                        report.warnings.push("ops-undone-partly".into());
                    }
                    report.steps = left;
                    return;
                }
            }
        }
        let mut report = self.report();
        report.done = done.len() as u64;
        report.steps = done;
    }

    fn undo(&self, step: &Step) -> Result<Step, (PathBuf, io::Error)> {
        match step {
            Step::Move {
                from,
                to,
                stat,
                added,
                removed,
                ..
            } => {
                let here = |e| (to.clone(), e);
                if let Some(note) = removed {
                    write_note(note).map_err(here)?;
                }
                if let Err(e) = self.relocate(to, from) {
                    if let Some(note) = removed {
                        let _ = fs::remove_file(&note.path);
                    }
                    return Err(here(e));
                }
                if let Some(note) = added {
                    let _ = fs::remove_file(&note.path);
                }
                Ok(Step::Move {
                    from: to.clone(),
                    to: from.clone(),
                    was: *stat,
                    stat: Stat::of(from).map_err(here)?,
                    added: removed.clone(),
                    removed: added.clone(),
                })
            }
            Step::Create { path, stat, .. } => {
                let here = |e| (path.clone(), e);
                let (target, info) = self.trash.put_apart(self.sys, path).map_err(here)?;
                Ok(Step::Move {
                    from: path.clone(),
                    was: *stat,
                    stat: Stat::of(&target).map_err(here)?,
                    to: target,
                    added: Some(info),
                    removed: None,
                })
            }
            Step::RemoveDir { path, stat } => {
                let here = |e| (path.clone(), e);
                fs::create_dir(path).map_err(here)?;
                let dir = File::open(path).map_err(here)?;
                let created = Stat::of_file(&dir).map_err(here)?;
                let mut losses = Losses::default();
                preserve(&Object::File(&dir), stat, &dir, &created, &mut losses);
                Ok(Step::MakeDir {
                    path: path.clone(),
                    stat: Stat::of(path).map_err(here)?,
                })
            }
            Step::MakeDir { path, stat } => {
                fs::remove_dir(path).map_err(|e| (path.clone(), e))?;
                Ok(Step::RemoveDir {
                    path: path.clone(),
                    stat: *stat,
                })
            }
        }
    }

    /// Moves to a name that is free, copying if it is in another file system.
    fn relocate(&self, from: &Path, to: &Path) -> io::Result<()> {
        match self.sys.rename(from, to) {
            Err(e) if is_code(&e, Errno::XDEV) => {}
            other => return other,
        }
        // A transfer of its own, whose notes stay out of this report.
        let engine = Run {
            sys: self.sys,
            trash: self.trash,
            limit: self.limit,
            threads: self.threads,
            control: self.control,
            refused: Refused::default(),
            report: Mutex::default(),
            losses: Mutex::default(),
            staged: Mutex::default(),
        };
        engine.transfer(&[Item {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            mode: Mode::Move,
        }]);
        let report = engine
            .report
            .into_inner()
            .unwrap_or_else(|e| e.into_inner());
        if self.control.is_cancelled() && report.steps.is_empty() {
            return Err(failure("ops-cancelled"));
        }
        match report.steps.last() {
            Some(Step::Move { .. }) => Ok(()),
            _ => {
                let why = report.errors.first().map(|(_, e)| e.clone());
                let why = why.or(report.warnings.first().cloned());
                Err(failure(why.unwrap_or("ops-not-moved".into())))
            }
        }
    }
}

enum Prepared {
    Ready(Ready),
    Conflict(Item, Stat, Stat),
    Expand(Item, Vec<Item>),
    Nothing,
}

fn write_note(note: &Info) -> io::Result<()> {
    use std::io::Write;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&note.path)?
        .write_all(&note.text)
}

/// The way from the directory of `link` to `target`, through real paths.
fn relative_path(target: &Path, link: &Path) -> Option<PathBuf> {
    let base = fs::canonicalize(link.parent()?).ok()?;
    let target = fs::canonicalize(target.parent()?)
        .ok()?
        .join(target.file_name()?);
    let common = base
        .components()
        .zip(target.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = PathBuf::new();
    for _ in base.components().skip(common) {
        out.push("..");
    }
    out.extend(target.components().skip(common));
    if out.as_os_str().is_empty() {
        out.push(OsStr::new("."));
    }
    Some(out)
}

/// Where each file ends: in `dest` with its name, if it is a directory, or
/// with the name of `dest`.
pub(super) fn landing(files: &[(PathBuf, OsString)], dest: &Path, mode: Mode) -> Vec<Item> {
    let is_dir = fs::metadata(dest).is_ok_and(|m| m.is_dir());
    let to = |name: &OsString| {
        if is_dir {
            dest.join(name)
        } else {
            dest.to_path_buf()
        }
    };
    files
        .iter()
        .map(|(from, name)| Item {
            from: from.clone(),
            to: to(name),
            mode,
        })
        .collect()
}

/// Paths without those that lie inside others of the same list.
pub fn outermost(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let all: HashSet<PathBuf> = paths.iter().cloned().collect();
    paths
        .into_iter()
        .filter(|p| !p.ancestors().skip(1).any(|a| all.contains(a)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(pairs: &[(&str, &str)], moves: bool) -> Option<Vec<String>> {
        let pairs: Vec<_> = pairs.iter().map(|(a, b)| (a.into(), b.into())).collect();
        let to = told_apart(&pairs, moves)?;
        Some(to.iter().map(|p| p.display().to_string()).collect())
    }

    /// A new kind of request does not compile until it has a number here, and
    /// the test fails until it is tried.
    fn number(request: &Request) -> usize {
        match request {
            Request::Transfer(_) => 0,
            Request::Trash(_) => 1,
            Request::Delete(_) => 2,
            Request::Rename { .. } => 3,
            Request::RenameMany(_) => 4,
            Request::Link { .. } => 5,
            Request::MakeDir { .. } => 6,
            Request::Touch(_) => 7,
            Request::Chmod { .. } => 8,
            Request::Into { .. } => 9,
            Request::EmptyTrash { .. } => 10,
            Request::Invert(_) => 11,
            Request::Checked { .. } => 12,
            Request::Confined { .. } => 13,
        }
    }

    #[test]
    fn t07_every_request_is_checked_before_anything_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let top = fs::canonicalize(tmp.path()).unwrap();
        for dir in ["in", "out/d", "Trash/files", "Trash/info"] {
            fs::create_dir_all(top.join(dir)).unwrap();
        }
        for file in ["in/a", "in/b", "out/x", "Trash/files/t"] {
            fs::write(top.join(file), file).unwrap();
        }
        std::os::unix::fs::symlink(top.join("out"), top.join("in/way")).unwrap();
        let limit = Limit::read(top.join("in").to_str().unwrap()).unwrap();
        let engine = Engine {
            sys: Arc::new(crate::ops::Real),
            trash: Trash::new(top.join("Trash")).with_ceiling(top.clone()),
            threads: 1,
        };
        let at = |path: &str| top.join(path);
        let stat = |path: &str| Stat::of(&at(path)).unwrap();
        let item = |from: &str, to: &str, mode| Item {
            from: at(from),
            to: at(to),
            mode,
        };
        let moved = |from: &str, to: &str| Step::Move {
            from: at(from),
            to: at(to),
            was: stat(to),
            stat: stat(to),
            added: None,
            removed: None,
        };
        let undo = |step| {
            Request::Invert(Journal {
                title: Text::raw(""),
                steps: vec![step],
            })
        };
        let named = |path: &str| vec![(at(path), OsString::from("n"))];
        let within = |request| Request::Confined {
            limit: limit.clone(),
            request: Box::new(request),
        };
        let checked = |request| Request::Checked {
            paths: vec![at("in/a")],
            request: Box::new(request),
        };
        let requests = [
            Request::Transfer(vec![
                item("in/a", "in/c", Mode::Move),
                item("in/b", "out/b", Mode::Copy),
            ]),
            Request::Transfer(vec![item("out/x", "in/x", Mode::Move)]),
            Request::Transfer(vec![item("in/a", "in/way/a", Mode::Move)]),
            Request::Trash(vec![at("in/a"), at("out/x")]),
            Request::Delete(vec![at("in/a"), at("in/way/x")]),
            Request::Rename {
                from: at("out/x"),
                to: at("in/x"),
            },
            Request::Rename {
                from: at("in/a"),
                to: at("in/way/a"),
            },
            Request::RenameMany(vec![(at("in/a"), at("in/c")), (at("in/b"), at("out/b"))]),
            Request::Link {
                items: vec![(at("in/a"), at("in/l")), (at("in/b"), at("out/l"))],
                relative: true,
            },
            Request::Link {
                items: vec![(at("out/x"), at("in/l"))],
                relative: false,
            },
            Request::MakeDir {
                paths: vec![at("in/n"), at("in/way/n/m")],
                parents: true,
            },
            Request::Touch(vec![at("in/n"), at("in/way/x")]),
            Request::Touch(vec![at("in/way")]),
            Request::Chmod {
                paths: vec![at("in/a"), at("in/way")],
                change: ModeChange::Set(0o700),
            },
            Request::Into {
                files: named("in/a"),
                dest: at("in/way"),
                mode: Mode::Move,
            },
            Request::Into {
                files: named("out/x"),
                dest: at("in"),
                mode: Mode::Copy,
            },
            Request::EmptyTrash { near: at("in") },
            undo(moved("out/y", "in/a")),
            undo(moved("in/y", "out/x")),
            undo(Step::Create {
                path: at("out/x"),
                stat: stat("out/x"),
                limit: (i64::MAX, 0),
            }),
            undo(Step::MakeDir {
                path: at("out/d"),
                stat: stat("out/d"),
            }),
            undo(Step::RemoveDir {
                path: at("out/n"),
                stat: stat("out/d"),
            }),
            checked(Request::Trash(vec![at("out/x")])),
            within(Request::Trash(vec![at("out/x")])),
        ];
        let picture = || {
            let mut todo = vec![top.clone()];
            let mut seen = Vec::new();
            while let Some(dir) = todo.pop() {
                for entry in fs::read_dir(&dir).unwrap() {
                    let path = entry.unwrap().path();
                    let is = Stat::of(&path).unwrap();
                    if is.is_dir() {
                        todo.push(path.clone());
                    }
                    seen.push((path, is.ino, is.mode, is.size, is.mtime));
                }
            }
            seen.sort();
            seen
        };
        let before = picture();
        let mut tried: Vec<usize> = Vec::new();
        for request in requests {
            tried.push(number(&request));
            let shown = format!("{request:?}");
            let report = engine.run(&within(request), &Control::default());
            assert!(report.refused && report.failed == 1, "{shown}: {report:?}");
            assert!(report.steps.is_empty(), "{shown}");
            assert_eq!(picture(), before, "{shown}");
        }
        tried.dedup();
        assert_eq!(tried, (0..14).collect::<Vec<_>>());
        // Everything inside, or back from the trash.
        for request in [
            Request::Transfer(vec![item("Trash/files/t", "in/t", Mode::Move)]),
            Request::Trash(vec![at("in/way")]),
            Request::MakeDir {
                paths: vec![at("in/p/q")],
                parents: true,
            },
        ] {
            let shown = format!("{request:?}");
            let report = engine.run(&within(request), &Control::default());
            assert!(!report.refused && report.errors.is_empty(), "{report:?}");
            assert_ne!(picture(), before, "{shown}");
        }
        assert!(at("out/x").exists() && at("in/p/q").exists() && at("in/t").exists());
    }

    #[test]
    fn v10_names_are_told_apart() {
        assert_eq!(apart(&[("/a/x", "/d/x"), ("/b/y", "/d/y")], false), None);
        let three = [
            ("/a/x.c", "/d/x.c"),
            ("/b/x.c", "/d/x.c"),
            ("/c/x.c", "/d/x.c"),
        ];
        let wanted = ["/d/x.c", "/d/x (2).c", "/d/x (3).c"];
        assert_eq!(apart(&three, true).unwrap(), wanted);
        // A number that another one has already.
        let taken = [("/a/x", "/d/x"), ("/b/x", "/d/x"), ("/c/x (2)", "/d/x (2)")];
        assert_eq!(
            apart(&taken, true).unwrap(),
            ["/d/x", "/d/x (3)", "/d/x (2)"]
        );
        // One that is in its place stays, or is copied next to itself.
        let there = [("/a/x", "/d/x"), ("/d/x", "/d/x")];
        assert_eq!(apart(&there, true).unwrap(), ["/d/x (2)", "/d/x"]);
        assert_eq!(apart(&there, false).unwrap(), ["/d/x (2)", "/d/x (3)"]);
    }
}
