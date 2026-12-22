use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};

use super::meta::Stat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// What was there goes to the trash.
    Overwrite,
    Skip,
    /// Under a name that is free.
    Rename,
    /// Overwrite only what is older.
    Newest,
    /// Two directories into one.
    Merge,
}

/// Two files that want the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub id: u64,
    pub from: PathBuf,
    /// Where `from` comes out of, if it is a copy made to copy it again.
    pub origin: Option<PathBuf>,
    pub to: PathBuf,
    pub source: Stat,
    pub target: Stat,
}

impl Conflict {
    /// Both are the same file: it can only be duplicated or left alone.
    pub fn same_file(&self) -> bool {
        self.source.same_file(&self.target)
    }

    pub fn allows(&self, choice: Choice) -> bool {
        match choice {
            Choice::Skip | Choice::Rename => true,
            Choice::Overwrite => !self.same_file(),
            Choice::Newest => !self.same_file() && !self.source.is_dir() && !self.target.is_dir(),
            Choice::Merge => !self.same_file() && self.source.is_dir() && self.target.is_dir(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub conflict: u64,
    pub choice: Choice,
    /// For every conflict of the job, those to come included.
    pub all: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub files: u64,
    pub bytes: u64,
    pub total_files: u64,
    pub total_bytes: u64,
    /// False while the tree is still being walked.
    pub counted: bool,
}

#[derive(Default)]
struct Shared {
    paused: bool,
    conflicts: Vec<Conflict>,
    answers: VecDeque<Answer>,
}

/// How a job is told to pause, stop or decide, and how it tells its progress.
#[derive(Default)]
pub struct Control {
    /// Paused or cancelled: the only thing that the copy loops look at.
    interrupted: AtomicBool,
    cancelled: AtomicBool,
    waiting: AtomicBool,
    files: AtomicU64,
    bytes: AtomicU64,
    total_files: AtomicU64,
    total_bytes: AtomicU64,
    counted: AtomicBool,
    shared: Mutex<Shared>,
    changed: Condvar,
}

/// The job was cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

impl Control {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_paused(&self, paused: bool) {
        let mut shared = self.lock();
        shared.paused = paused;
        self.interrupted
            .store(paused || self.is_cancelled(), Relaxed);
        self.changed.notify_all();
    }

    pub fn is_paused(&self) -> bool {
        self.lock().paused
    }

    pub fn cancel(&self) {
        let _shared = self.lock();
        self.cancelled.store(true, Relaxed);
        self.interrupted.store(true, Relaxed);
        self.changed.notify_all();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    /// Called between chunks: waits while paused.
    pub fn check(&self) -> Result<(), Cancelled> {
        if !self.interrupted.load(Relaxed) {
            return Ok(());
        }
        let mut shared = self.lock();
        while shared.paused && !self.is_cancelled() {
            shared = self.changed.wait(shared).unwrap_or_else(|e| e.into_inner());
        }
        if self.is_cancelled() {
            Err(Cancelled)
        } else {
            Ok(())
        }
    }

    pub fn answer(&self, answer: Answer) {
        self.lock().answers.push_back(answer);
        self.changed.notify_all();
    }

    pub fn conflicts(&self) -> Vec<Conflict> {
        self.lock().conflicts.clone()
    }

    /// Nothing else to do until someone answers.
    pub fn is_waiting(&self) -> bool {
        self.waiting.load(Relaxed)
    }

    pub(super) fn add_conflict(&self, conflict: Conflict) {
        self.lock().conflicts.push(conflict);
    }

    pub(super) fn remove_conflict(&self, id: u64) {
        self.lock().conflicts.retain(|c| c.id != id);
    }

    pub(super) fn try_answer(&self) -> Option<Answer> {
        self.lock().answers.pop_front()
    }

    pub(super) fn wait_answer(&self) -> Result<Answer, Cancelled> {
        let mut shared = self.lock();
        self.waiting.store(true, Relaxed);
        let result = loop {
            if self.is_cancelled() {
                break Err(Cancelled);
            }
            if let Some(answer) = shared.answers.pop_front() {
                break Ok(answer);
            }
            shared = self.changed.wait(shared).unwrap_or_else(|e| e.into_inner());
        };
        self.waiting.store(false, Relaxed);
        result
    }

    pub(super) fn expect(&self, files: u64, bytes: u64) {
        self.total_files.fetch_add(files, Relaxed);
        self.total_bytes.fetch_add(bytes, Relaxed);
    }

    pub(super) fn set_counted(&self, counted: bool) {
        self.counted.store(counted, Relaxed);
    }

    pub(super) fn add_bytes(&self, bytes: u64) {
        self.bytes.fetch_add(bytes, Relaxed);
    }

    pub(super) fn add_file(&self) {
        self.files.fetch_add(1, Relaxed);
    }

    pub fn progress(&self) -> Progress {
        Progress {
            files: self.files.load(Relaxed),
            bytes: self.bytes.load(Relaxed),
            total_files: self.total_files.load(Relaxed),
            total_bytes: self.total_bytes.load(Relaxed),
            counted: self.counted.load(Relaxed),
        }
    }
}
