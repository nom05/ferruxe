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

/// Where to go instead of a place that turns out to be beyond the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detour {
    None,
    /// One directory less up: the file that the cursor would go to.
    Lower,
    /// The next one in the history that is inside.
    History {
        steps: usize,
        back: bool,
    },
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
    pub detour: Detour,
}

impl Pending {
    pub fn new(place: impl Into<Source>, goal: Goal) -> Self {
        Self {
            id: 0,
            source: place.into(),
            goal,
            history: None,
            climb: false,
            detour: Detour::None,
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
    pub(super) at: usize,
}

impl History {
    pub fn new(dirs: Vec<PathBuf>, at: usize) -> Self {
        let places: Vec<Source> = dirs.into_iter().take(HISTORY).map(Source::Dir).collect();
        Self {
            at: at.min(places.len().saturating_sub(1)),
            places,
        }
    }

    /// As it was, with its lists.
    pub fn restored(places: Vec<Source>, at: usize) -> Self {
        let at = at.min(places.len().saturating_sub(1));
        Self { places, at }
    }

    pub fn places(&self) -> &[Source] {
        &self.places
    }

    /// The directories of the history, and which is the one shown. A list
    /// counts as the directory it was made from.
    pub fn dirs(&self) -> (Vec<PathBuf>, usize) {
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut at = 0;
        for (i, place) in self.places.iter().enumerate() {
            if dirs.last().is_none_or(|last| last != place.dir()) {
                dirs.push(place.dir().to_path_buf());
            }
            if i == self.at {
                at = dirs.len() - 1;
            }
        }
        (dirs, at)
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
        self.peek_among(steps, back, |_| true)
    }

    /// The same, as if the places that do not count were not there.
    pub fn peek_among(
        &self,
        steps: usize,
        back: bool,
        counts: impl Fn(&Source) -> bool,
    ) -> Option<(usize, Source)> {
        let ahead: Vec<usize> = if back {
            (0..self.at).rev().collect()
        } else {
            (self.at + 1..self.places.len()).collect()
        };
        let to = ahead
            .into_iter()
            .filter(|&i| counts(&self.places[i]))
            .take(steps)
            .last()?;
        Some((to, self.places[to].clone()))
    }
}

/// The old path of some files of a list and the new one. `None` for those that
/// are gone because another took their name.
pub type Repathed = HashMap<PathBuf, Option<PathBuf>>;

/// How a list was left, to find it the same on the way back.
#[derive(Debug, Clone)]
pub(super) struct ListView {
    pub sort: Sort,
    pub filter: Filter,
    pub marked: HashSet<PathBuf>,
    pub file: Option<PathBuf>,
    pub cursor: usize,
    pub top: usize,
}

/// What a list had before a reading that did not find some of it. Another
/// program may have renamed it, and the watcher takes a moment to say so.
#[derive(Debug, Clone)]
struct Lost {
    listing: Arc<Listing>,
    marked: HashSet<PathBuf>,
    /// The file that the cursor was on, and the one it is on since then.
    cursor: [Option<PathBuf>; 2],
    /// The same for the start of the selection.
    anchor: [Option<PathBuf>; 2],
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
    pub(super) positions: HashMap<PathBuf, OsString>,
    /// The lists left behind that the history leads to.
    pub(super) views: HashMap<u64, ListView>,
    lost: Option<Lost>,
    /// The order of directories, while a list is shown.
    pub(super) dir_sort: Sort,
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

    /// Whether what is shown are files of any directories.
    pub fn is_list(&self) -> bool {
        self.source.list().is_some()
    }

    /// The order that a place has, or will have when it is shown.
    pub fn sort_for(&self, place: &Source) -> Sort {
        match place.list() {
            _ if *place == self.source => self.sort,
            Some(id) => self.views.get(&id).map_or(Sort::ORIGINAL, |v| v.sort),
            None => self.dir_sort(),
        }
    }

    pub fn dir_sort(&self) -> Sort {
        if self.is_list() {
            self.dir_sort
        } else {
            self.sort
        }
    }

    pub fn forget_views(&mut self, wanted: &HashSet<u64>) {
        self.views.retain(|id, _| wanted.contains(id));
    }

    /// Where the way out leads: the directory above or, from a list, the one
    /// it was made from.
    pub fn above(&self) -> Option<&Path> {
        if self.is_list() {
            Some(self.dir())
        } else {
            self.dir().parent()
        }
    }

    /// The file that the cursor will be on there.
    pub fn name_above(&self) -> Option<&OsStr> {
        if self.is_list() {
            self.dir_cursor()
        } else {
            self.dir().file_name()
        }
    }

    /// The name of the file under the cursor in the directory shown or, in a
    /// list, in the one it was made from.
    pub fn dir_cursor(&self) -> Option<&OsStr> {
        if self.is_list() {
            self.positions.get(self.dir()).map(OsString::as_os_str)
        } else {
            self.current().map(|e| e.name.as_os_str())
        }
    }

    /// Whether some row is of this directory.
    pub fn shows(&self, dir: &Path) -> bool {
        match &self.listing {
            Some(listing) if self.is_list() => {
                let mut dirs = listing.entries.iter().filter_map(|e| e.dir.as_deref());
                dirs.any(|d| d == dir)
            }
            _ => self.dir() == dir,
        }
    }

    /// The real directory of the file under the cursor.
    pub fn current_dir(&self) -> &Path {
        self.current().map_or(self.dir(), |e| self.dir_of(e))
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

    /// The one shown or, in an archive, the one that has it.
    pub fn outer_dir(&self) -> &Path {
        self.archive_dir().unwrap_or(self.dir())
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
        // The path of the old entries, before the place is another.
        let current = self.current_path();
        let anchor = self.anchor.and_then(|a| self.path(a));
        if left {
            let filter = std::mem::take(&mut self.filter);
            let marked = std::mem::take(&mut self.marked);
            if let Some(id) = self.source.list() {
                let view = ListView {
                    sort: self.sort,
                    filter,
                    marked,
                    file: current.clone(),
                    cursor: self.cursor,
                    top: self.top,
                };
                self.views.insert(id, view);
            } else {
                self.dir_sort = self.sort;
                if let Some(name) = self.current().map(|e| e.name.clone()) {
                    self.positions.insert(self.dir().to_path_buf(), name);
                }
            }
            self.anchor = None;
            self.last_visual = None;
            self.lost = None;
            self.info = None;
        }
        let before = self.listing.clone().filter(|_| !left && self.is_list());
        let before = before.map(|listing| (listing, self.marked.clone()));
        let was = [current.clone(), anchor.clone()];
        self.source = source;
        let view = self.source.list().filter(|_| left);
        let view = view.and_then(|id| self.views.remove(&id));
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
                    self.cursor = view.as_ref().map_or(0, |v| v.cursor);
                    self.top = view.as_ref().map_or(0, |v| v.top);
                }
                if self.is_list() {
                    view.as_ref().and_then(|v| v.file.clone())
                } else {
                    let name = self.positions.get(self.dir());
                    name.map(|name| self.dir().join(name))
                }
            }
            Goal::Refresh => current,
        };
        if let Some(view) = view {
            self.filter = view.filter;
            self.marked = view.marked;
        }
        self.sort = listing.sort;
        self.listing = Some(listing);
        self.forget_missing_marks();
        self.refilter(goal.as_deref(), anchor.as_deref());
        self.forget_found();
        if let Some((listing, mut marked)) = before {
            marked.retain(|path| !self.marked.contains(path));
            let gone = |path: &PathBuf| self.position(path).is_none();
            if !marked.is_empty() || was.iter().flatten().any(gone) {
                let [cursor, anchor] = was;
                self.lost = Some(Lost {
                    listing,
                    marked,
                    cursor: [cursor, self.current_path()],
                    anchor: [anchor, self.anchor.and_then(|a| self.path(a))],
                });
            }
        }
    }

    /// What was lost and is listed again is not lost.
    fn forget_found(&mut self) {
        let (Some(mut lost), Some(listing)) = (self.lost.take(), &self.listing) else {
            return;
        };
        let listed: HashSet<PathBuf> = listing.entries.iter().map(|e| self.path_of(e)).collect();
        lost.marked.retain(|path| !listed.contains(path));
        for end in [&mut lost.cursor, &mut lost.anchor] {
            if end[0].as_ref().is_some_and(|path| listed.contains(path)) {
                *end = [None, None];
            }
        }
        if !lost.marked.is_empty() || lost.cursor[0].is_some() || lost.anchor[0].is_some() {
            self.lost = Some(lost);
        }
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
            // Somebody asked for those files: none is hidden by its name.
            Some(listing) if self.is_list() => (0..)
                .zip(&listing.entries)
                .filter(|(_, e)| self.filter.is_empty() || self.filter.passes(&self.label(e)))
                .map(|(i, _)| i)
                .collect(),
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

    /// Puts the cursor on a file of the listing, whatever hides it.
    pub fn reveal(&mut self, path: &Path) {
        if self.position(path).is_none() {
            let name = path.file_name().unwrap_or_default();
            self.show_hidden |= name.as_encoded_bytes().starts_with(b".");
            self.refilter(Some(path), None);
        }
        if self.position(path).is_none() {
            self.filter = Filter::default();
        }
        self.refilter(Some(path), None);
    }

    /// Takes files out of the list, without asking the disk.
    pub fn drop_entries(&mut self, paths: &HashSet<PathBuf>) {
        // What is being read has them still.
        self.stale |= self.pending.is_some();
        self.marked.retain(|path| !paths.contains(path));
        self.update_filter(|pane| {
            if let Some(listing) = &mut pane.listing {
                Arc::make_mut(listing).entries.retain(|e| {
                    let dir = e.dir.as_deref().unwrap_or(Path::new(""));
                    !paths.contains(&dir.join(&e.name))
                });
            }
        });
    }

    /// Goes after the files of a list that have another path.
    pub fn follow(&mut self, id: u64, repathed: &Repathed) {
        let after = |path: PathBuf| match repathed.get(&path) {
            Some(Some(new)) => new.clone(),
            _ => path,
        };
        let marks = |marked: &mut HashSet<PathBuf>| {
            // The mark of a file that is gone is not for the one that has its
            // name now.
            marked.retain(|path| repathed.get(path) != Some(&None));
            *marked = marked.drain().map(after).collect();
        };
        if let Some(view) = self.views.get_mut(&id) {
            marks(&mut view.marked);
            view.file = view.file.take().map(after);
        }
        if let Some(pending) = &mut self.pending
            && pending.source.list() == Some(id)
            && let Goal::File(path) = &mut pending.goal
        {
            *path = after(std::mem::take(path));
        }
        if self.source.list() != Some(id) {
            return;
        }
        let mut cursor = self.current_path();
        let mut anchor = self.anchor.and_then(|a| self.path(a));
        let renamed = |path: &PathBuf| matches!(repathed.get(path), Some(Some(_)));
        let found = |lost: &mut Lost| {
            let ends = [&lost.cursor[0], &lost.anchor[0]];
            lost.marked.iter().any(renamed) || ends.into_iter().flatten().any(renamed)
        };
        if let Some(lost) = self.lost.take_if(found) {
            // The next reading, that comes now, takes out the rest.
            self.listing = Some(lost.listing);
            self.marked
                .extend(lost.marked.into_iter().filter(|path| renamed(path)));
            for (now, [was, since]) in [(&mut cursor, lost.cursor), (&mut anchor, lost.anchor)] {
                // Unless it was moved meanwhile.
                if *now == since && was.as_ref().is_some_and(renamed) {
                    *now = was;
                }
            }
        }
        let (cursor, anchor) = (cursor.map(after), anchor.map(after));
        marks(&mut self.marked);
        self.last_visual = (self.last_visual.take()).map(|(from, to)| (after(from), after(to)));
        if let Some(listing) = &mut self.listing {
            Arc::make_mut(listing).entries.retain_mut(|e| {
                let dir = e.dir.as_deref().unwrap_or(Path::new(""));
                let Some(new) = repathed.get(&dir.join(&e.name)) else {
                    return true;
                };
                if let Some(new) = new {
                    e.name = new.file_name().unwrap_or_default().to_os_string();
                    e.dir = new.parent().map(Arc::from);
                }
                new.is_some()
            });
        }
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
