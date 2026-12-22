use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::fs::{Entry, Filter, FsInfo, Listing, Sort};

const HISTORY: usize = 100;

/// Where the cursor goes once a listing arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    /// Where it was the last time in this directory.
    Remembered,
    Name(OsString),
    /// The same directory again: stay on the same file.
    Refresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub id: u64,
    pub dir: PathBuf,
    pub goal: Goal,
    /// Position in the history to move to, instead of adding an entry.
    pub history: Option<usize>,
    /// If the directory is gone, try the ones above.
    pub climb: bool,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    dirs: Vec<PathBuf>,
    at: usize,
}

impl History {
    pub fn new(mut dirs: Vec<PathBuf>, at: usize) -> Self {
        dirs.truncate(HISTORY);
        Self {
            at: at.min(dirs.len().saturating_sub(1)),
            dirs,
        }
    }

    pub fn dirs(&self) -> &[PathBuf] {
        &self.dirs
    }

    pub fn position(&self) -> usize {
        self.at
    }

    fn visit(&mut self, dir: &Path) {
        if self.dirs.get(self.at).is_some_and(|d| d == dir) {
            return;
        }
        self.dirs.truncate(self.at + 1);
        self.dirs.push(dir.to_path_buf());
        if self.dirs.len() > HISTORY {
            self.dirs.remove(0);
        }
        self.at = self.dirs.len() - 1;
    }

    /// The directory `steps` away, stopping at either end. `None` when there
    /// is nowhere to go.
    pub fn peek(&self, steps: usize, back: bool) -> Option<(usize, PathBuf)> {
        let to = if back {
            self.at.saturating_sub(steps)
        } else {
            self.at
                .saturating_add(steps)
                .min(self.dirs.len().saturating_sub(1))
        };
        (to != self.at).then(|| (to, self.dirs[to].clone()))
    }
}

/// One file list.
#[derive(Debug, Clone, Default)]
pub struct Pane {
    pub dir: PathBuf,
    pub listing: Option<Arc<Listing>>,
    /// Indices into the listing that pass the filters.
    pub visible: Vec<u32>,
    pub cursor: usize,
    pub top: usize,
    pub filter: Filter,
    pub show_hidden: bool,
    pub sort: Sort,
    pub marked: HashSet<OsString>,
    /// Start of the Visual selection, as a visible index.
    pub anchor: Option<usize>,
    pub last_visual: Option<(OsString, OsString)>,
    pub history: History,
    positions: HashMap<PathBuf, OsString>,
    pub pending: Option<Pending>,
    /// The directory changed while it was being read.
    pub stale: bool,
    pub parent: Option<Arc<Listing>>,
    pub parent_pending: Option<(u64, PathBuf)>,
    pub info: Option<FsInfo>,
}

impl Pane {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            ..Self::default()
        }
    }

    /// The same place in a new tab, without marks or requests under way.
    pub fn duplicate(&self) -> Self {
        Self {
            pending: None,
            parent_pending: None,
            stale: false,
            anchor: None,
            marked: HashSet::new(),
            ..self.clone()
        }
    }

    pub fn remember(&mut self, dir: PathBuf, name: OsString) {
        self.positions.insert(dir, name);
    }

    /// Whether what is shown is inside an archive.
    pub fn is_archive(&self) -> bool {
        self.listing.as_ref().is_some_and(|l| l.archive.is_some())
    }

    /// The directory of the archive shown.
    pub fn archive_dir(&self) -> Option<&Path> {
        self.listing.as_ref()?.archive.as_deref()?.parent()
    }

    pub fn len(&self) -> usize {
        self.visible.len()
    }

    pub fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    pub fn entry(&self, index: usize) -> Option<&Entry> {
        let i = *self.visible.get(index)?;
        self.listing.as_ref()?.entries.get(i as usize)
    }

    pub fn current(&self) -> Option<&Entry> {
        self.entry(self.cursor)
    }

    pub fn current_path(&self) -> Option<PathBuf> {
        Some(self.dir.join(&self.current()?.name))
    }

    pub fn find(&self, name: &OsStr) -> Option<usize> {
        let entries = &self.listing.as_ref()?.entries;
        self.visible
            .iter()
            .position(|&i| entries[i as usize].name == name)
    }

    /// Waiting for a directory other than the one shown.
    pub fn is_navigating(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| p.goal != Goal::Refresh)
    }

    /// Both ends of the Visual selection, in order.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        Some((anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    /// Shows a new listing.
    pub fn accept(&mut self, listing: Arc<Listing>, pending: Pending) {
        let moved = self.dir != pending.dir || self.listing.is_none();
        if self.dir != pending.dir {
            if let Some(name) = self.current().map(|e| e.name.clone()) {
                self.positions.insert(self.dir.clone(), name);
            }
            self.filter = Filter::default();
            self.marked.clear();
            self.anchor = None;
            self.last_visual = None;
            self.info = None;
            self.dir.clone_from(&pending.dir);
        }
        if moved {
            match pending.history {
                Some(at) => self.history.at = at.min(self.history.dirs.len().saturating_sub(1)),
                None => self.history.visit(&pending.dir),
            }
        }
        let goal = match pending.goal {
            Goal::Name(name) => Some(name),
            Goal::Remembered => {
                if moved {
                    self.cursor = 0;
                    self.top = 0;
                }
                self.positions.get(&self.dir).cloned()
            }
            Goal::Refresh => self.current().map(|e| e.name.clone()),
        };
        let anchor = self
            .anchor
            .and_then(|a| self.entry(a))
            .map(|e| e.name.clone());
        if !self.marked.is_empty() {
            let names: HashSet<&OsString> = listing.entries.iter().map(|e| &e.name).collect();
            self.marked.retain(|n| names.contains(n));
        }
        self.sort = listing.sort;
        self.listing = Some(listing);
        self.refilter(goal, anchor);
    }

    /// Applies the filters again, following the given names. A name that is
    /// gone leaves the position as it was.
    fn refilter(&mut self, cursor: Option<OsString>, anchor: Option<OsString>) {
        self.visible = match &self.listing {
            Some(listing) => self.filter.apply(&listing.entries, self.show_hidden),
            None => Vec::new(),
        };
        let last = self.len().saturating_sub(1);
        if let Some(at) = cursor.and_then(|n| self.find(&n)) {
            self.cursor = at;
        }
        self.cursor = self.cursor.min(last);
        if self.anchor.is_some() {
            if let Some(at) = anchor.and_then(|n| self.find(&n)) {
                self.anchor = Some(at);
            }
            self.anchor = self.anchor.map(|a| a.min(last));
        }
    }

    pub fn update_filter(&mut self, change: impl FnOnce(&mut Self)) {
        let cursor = self.current().map(|e| e.name.clone());
        let anchor = self
            .anchor
            .and_then(|a| self.entry(a))
            .map(|e| e.name.clone());
        change(self);
        self.refilter(cursor, anchor);
    }

    /// Keeps the cursor on screen with `scrolloff` rows around it.
    pub fn scroll(&mut self, rows: usize, scrolloff: usize) {
        let rows = rows.max(1);
        let margin = scrolloff.min((rows - 1) / 2);
        let max_top = self.len().saturating_sub(rows);
        let low = (self.cursor + margin + 1).saturating_sub(rows);
        let high = self.cursor.saturating_sub(margin);
        self.top = self.top.clamp(low.min(high), high).min(max_top);
    }
}
