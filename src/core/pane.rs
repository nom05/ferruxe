use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::Source;
use crate::fs::{Entry, Filter, FsInfo, Listing, Sort};

const HISTORY: usize = 100;

/// Where the cursor goes once a listing arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    /// Where it was the last time in this place.
    Remembered,
    File(PathBuf),
    /// The same place again: stay on the same file.
    Refresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub id: u64,
    pub source: Source,
    pub goal: Goal,
    /// Position in the history to move to, instead of adding an entry.
    pub history: Option<usize>,
    /// If the directory is gone, try the ones above.
    pub climb: bool,
}

impl Pending {
    pub fn new(place: impl Into<Source>, goal: Goal) -> Self {
        Self {
            id: 0,
            source: place.into(),
            goal,
            history: None,
            climb: false,
        }
    }

    /// Of a place that may have gone since it was shown.
    pub fn climbing(place: impl Into<Source>, goal: Goal) -> Self {
        Self {
            climb: true,
            ..Self::new(place, goal)
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct History {
    places: Vec<Source>,
    at: usize,
}

impl History {
    pub fn new(dirs: Vec<PathBuf>, at: usize) -> Self {
        let places: Vec<Source> = dirs.into_iter().take(HISTORY).map(Source::Dir).collect();
        Self {
            at: at.min(places.len().saturating_sub(1)),
            places,
        }
    }

    pub fn places(&self) -> &[Source] {
        &self.places
    }

    pub fn position(&self) -> usize {
        self.at
    }

    fn visit(&mut self, place: &Source) {
        if self.places.get(self.at) == Some(place) {
            return;
        }
        self.places.truncate(self.at + 1);
        self.places.push(place.clone());
        if self.places.len() > HISTORY {
            self.places.remove(0);
        }
        self.at = self.places.len() - 1;
    }

    /// The place `steps` away, stopping at either end. `None` when there is
    /// nowhere to go.
    pub fn peek(&self, steps: usize, back: bool) -> Option<(usize, Source)> {
        let to = if back {
            self.at.saturating_sub(steps)
        } else {
            self.at
                .saturating_add(steps)
                .min(self.places.len().saturating_sub(1))
        };
        (to != self.at).then(|| (to, self.places[to].clone()))
    }
}

/// One file list. Its files are known by their whole path: in a list two of
/// them may have the same name.
#[derive(Debug, Clone, Default)]
pub struct Pane {
    pub source: Source,
    pub listing: Option<Arc<Listing>>,
    /// Indices into the listing that pass the filters.
    pub visible: Vec<u32>,
    pub cursor: usize,
    pub top: usize,
    pub filter: Filter,
    pub show_hidden: bool,
    pub sort: Sort,
    pub marked: HashSet<PathBuf>,
    /// Start of the Visual selection, as a visible index.
    pub anchor: Option<usize>,
    pub last_visual: Option<(PathBuf, PathBuf)>,
    pub history: History,
    /// The file under the cursor in each directory.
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
            source: Source::Dir(dir),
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

    /// The directory shown or, in a list, the one it was made from.
    pub fn dir(&self) -> &Path {
        self.source.dir()
    }

    /// Whether what is shown is inside an archive.
    pub fn is_archive(&self) -> bool {
        matches!(self.source, Source::Archive { .. })
    }

    /// The directory of the archive shown.
    pub fn archive_dir(&self) -> Option<&Path> {
        match &self.source {
            Source::Archive { file, .. } => file.parent(),
            _ => None,
        }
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

    /// The real directory of an entry.
    pub fn dir_of<'a>(&'a self, entry: &'a Entry) -> &'a Path {
        entry.dir.as_deref().unwrap_or(self.dir())
    }

    pub fn path_of(&self, entry: &Entry) -> PathBuf {
        self.dir_of(entry).join(&entry.name)
    }

    /// The path of a visible entry.
    pub fn path(&self, index: usize) -> Option<PathBuf> {
        Some(self.path_of(self.entry(index)?))
    }

    pub fn current_path(&self) -> Option<PathBuf> {
        self.path(self.cursor)
    }

    /// What the row of an entry says: its path from `dir`, or the whole one
    /// if it is elsewhere.
    pub fn label<'a>(&self, entry: &'a Entry) -> Cow<'a, OsStr> {
        let Some(dir) = &entry.dir else {
            return Cow::Borrowed(&entry.name);
        };
        let dir = dir.strip_prefix(self.dir()).unwrap_or(dir);
        Cow::Owned(dir.join(&entry.name).into_os_string())
    }

    /// Where a file is among those visible.
    pub fn position(&self, path: &Path) -> Option<usize> {
        let (dir, name) = (path.parent()?, path.file_name()?);
        let here = dir == self.dir();
        let entries = &self.listing.as_ref()?.entries;
        self.visible.iter().position(|&i| {
            let entry = &entries[i as usize];
            entry.name == name && entry.dir.as_deref().map_or(here, |d| d == dir)
        })
    }

    pub fn is_marked(&self, entry: &Entry) -> bool {
        !self.marked.is_empty() && self.marked.contains(&self.path_of(entry))
    }

    /// The marked files that are visible, in order.
    pub fn marked_entries(&self) -> impl Iterator<Item = &Entry> {
        (0..self.len())
            .filter_map(|i| self.entry(i))
            .filter(|e| self.is_marked(e))
    }

    /// Waiting for a place other than the one shown.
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
        let source = match (pending.source, &listing.archive) {
            (list @ Source::List { .. }, _) => list,
            (place, Some(file)) => Source::Archive {
                file: file.clone(),
                dir: place.dir().to_path_buf(),
            },
            (place, None) => Source::Dir(place.dir().to_path_buf()),
        };
        let left = self.source != source;
        let moved = left || self.listing.is_none();
        if left {
            if let Some(name) = self.current().map(|e| e.name.clone()) {
                self.positions.insert(self.dir().to_path_buf(), name);
            }
            self.filter = Filter::default();
            self.marked.clear();
            self.anchor = None;
            self.last_visual = None;
            self.info = None;
        }
        // The path of the old entries, before the place is another.
        let current = self.current_path();
        let anchor = self.anchor.and_then(|a| self.path(a));
        self.source = source;
        if moved {
            match pending.history {
                Some(at) => self.history.at = at.min(self.history.places.len().saturating_sub(1)),
                None => self.history.visit(&self.source),
            }
        }
        let goal = match pending.goal {
            Goal::File(path) => Some(path),
            Goal::Remembered => {
                if moved {
                    self.cursor = 0;
                    self.top = 0;
                }
                let name = self.positions.get(self.dir());
                name.map(|name| self.dir().join(name))
            }
            Goal::Refresh => current,
        };
        self.sort = listing.sort;
        self.listing = Some(listing);
        self.forget_missing_marks();
        self.refilter(goal.as_deref(), anchor.as_deref());
    }

    /// Leaves the marks of the files that are still listed.
    fn forget_missing_marks(&mut self) {
        let Some(listing) = self.listing.clone().filter(|_| !self.marked.is_empty()) else {
            return;
        };
        let names: HashSet<&OsStr> = self.marked.iter().filter_map(|p| p.file_name()).collect();
        let listed = listing.entries.iter();
        let there: HashSet<PathBuf> = listed
            .filter(|e| names.contains(e.name.as_os_str()))
            .map(|e| self.path_of(e))
            .collect();
        self.marked.retain(|path| there.contains(path));
    }

    /// Applies the filters again, following the given files. One that is gone
    /// leaves the position as it was.
    fn refilter(&mut self, cursor: Option<&Path>, anchor: Option<&Path>) {
        self.visible = match &self.listing {
            Some(listing) => self.filter.apply(&listing.entries, self.show_hidden),
            None => Vec::new(),
        };
        let last = self.len().saturating_sub(1);
        if let Some(at) = cursor.and_then(|path| self.position(path)) {
            self.cursor = at;
        }
        self.cursor = self.cursor.min(last);
        if self.anchor.is_some() {
            if let Some(at) = anchor.and_then(|path| self.position(path)) {
                self.anchor = Some(at);
            }
            self.anchor = self.anchor.map(|a| a.min(last));
        }
    }

    pub fn update_filter(&mut self, change: impl FnOnce(&mut Self)) {
        let cursor = self.current_path();
        let anchor = self.anchor.and_then(|a| self.path(a));
        change(self);
        self.refilter(cursor.as_deref(), anchor.as_deref());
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
