//! Lists of files from any directories: what they remember and how they keep
//! up with the operations.

use std::collections::{BTreeSet, HashSet};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::pane::{Goal, Pending, Repathed};
use super::{Mode, Source, State};
use crate::fs::compare::{Comparison, Side};
use crate::fs::{Listing, Member};
use crate::i18n::Text;
use crate::input::Target;
use crate::ops::Moved;

/// Entries of a list that comes from a command. More are left out.
pub const LIMIT: usize = 10_000;

/// How much of what there was is in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Extent {
    Whole,
    /// The best of so many, that may be more if the search was not over.
    Of {
        total: usize,
        unfinished: bool,
    },
    /// Nobody knows how many were left out.
    Cut,
}

#[derive(Debug, Clone)]
pub struct FileList {
    /// What it is, for its title.
    pub what: Text,
    pub extent: Extent,
    /// Shared with whoever reads them. They keep their order.
    pub(super) members: Arc<Vec<Member>>,
    /// They came from a command and nobody has looked at them yet.
    pub(super) unread: bool,
    /// How many are beyond the limit, as far as the user knows.
    pub(super) outside: usize,
}

/// `path` is `dir` or is inside it.
fn covers(dir: &[u8], path: &[u8]) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.is_empty() || rest[0] == b'/')
}

impl FileList {
    pub fn members(&self) -> &Arc<Vec<Member>> {
        &self.members
    }

    pub fn remembers(&self, path: &Path) -> bool {
        self.members.iter().any(|m| m.path == path)
    }

    /// Goes after the files that an operation moved. A new name is the same
    /// entry; what went to another directory, or to the trash, is remembered
    /// where it was, in case it comes back. Says which entries are others.
    fn follow(&mut self, moved: &[Moved]) -> Repathed {
        let place = |m: &Member| {
            let path = m.away.as_ref().unwrap_or(&m.path);
            path.as_os_str().as_bytes().to_vec()
        };
        // By bytes, what is inside a directory comes in one stretch after it.
        let mut places: BTreeSet<(Vec<u8>, usize)> = self
            .members
            .iter()
            .enumerate()
            .map(|(i, m)| (place(m), i))
            .collect();
        let mut changes: Vec<(usize, PathBuf, bool)> = Vec::new();
        let mut forgotten: HashSet<usize> = HashSet::new();
        for step in moved {
            let from = step.from.as_os_str().as_bytes();
            let inside: Vec<(Vec<u8>, usize)> = [from.to_vec(), [from, b"/"].concat()]
                .into_iter()
                .flat_map(|start| {
                    let exact = start == from;
                    places
                        .range((start.clone(), 0)..)
                        .take_while(move |(path, _)| {
                            if exact {
                                *path == start
                            } else {
                                path.starts_with(&start)
                            }
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .collect();
            if inside.is_empty() {
                continue;
            }
            let to = step.to.as_os_str().as_bytes();
            // Whoever had that name is gone: names are never covered.
            let old: Vec<(Vec<u8>, usize)> = places
                .range((to.to_vec(), 0)..=(to.to_vec(), usize::MAX))
                .cloned()
                .collect();
            for (path, i) in old {
                forgotten.insert(i);
                places.remove(&(path, i));
            }
            let renamed = !step.trashed && step.from.parent() == step.to.parent();
            for (path, i) in inside {
                if !places.remove(&(path.clone(), i)) {
                    continue;
                }
                debug_assert!(covers(from, &path));
                let new = [to, &path[from.len()..]].concat();
                places.insert((new.clone(), i));
                changes.push((i, PathBuf::from(std::ffi::OsString::from_vec(new)), renamed));
            }
        }
        let mut repathed = Repathed::new();
        if changes.is_empty() {
            return repathed;
        }
        let members = Arc::make_mut(&mut self.members);
        for &i in &forgotten {
            if members[i].away.is_none() {
                repathed.insert(members[i].path.clone(), None);
            }
        }
        for (i, new, renamed) in changes {
            let member = &mut members[i];
            if new == member.path {
                member.away = None;
            } else if renamed && member.away.is_none() {
                let old = std::mem::replace(&mut member.path, new.clone());
                repathed.insert(old, Some(new));
            } else {
                member.away = Some(new);
            }
        }
        if !forgotten.is_empty() {
            let mut i = 0;
            members.retain(|_| {
                i += 1;
                !forgotten.contains(&(i - 1))
            });
        }
        repathed
    }
}

impl State {
    pub fn file_list(&self, id: u64) -> Option<&FileList> {
        self.lists.get(&id)
    }

    /// Asks for a list to be read, to be shown in a pane.
    pub(super) fn open_list(
        &mut self,
        pane: usize,
        what: Text,
        extent: Extent,
        origin: PathBuf,
        members: Vec<Member>,
        unread: bool,
    ) {
        self.forget_lists();
        let id = self.fresh_id();
        let list = FileList {
            what,
            extent,
            members: Arc::new(members),
            unread,
            outside: 0,
        };
        self.lists.insert(id, list);
        let place = Source::List { id, origin };
        self.request(self.tab, pane, Pending::new(place, Goal::Remembered));
    }

    /// Leaves only the lists that some pane shows or can go back to.
    fn forget_lists(&mut self) {
        let mut wanted = HashSet::new();
        for pane in self.tabs.iter().flat_map(|t| &t.panes) {
            let pending = pane.pending.as_ref().map(|p| &p.source);
            let places = pane.history.places().iter().chain([&pane.source]);
            wanted.extend(places.chain(pending).filter_map(Source::list));
        }
        self.lists.retain(|id, _| wanted.contains(id));
        for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
            pane.forget_views(&wanted);
        }
    }

    /// What was read of a list. `None` if it is not worth opening.
    /// `stale` if some may have been taken out of it since it was asked for.
    pub(super) fn gathered(
        &mut self,
        id: u64,
        listing: Arc<Listing>,
        stale: bool,
    ) -> Option<Arc<Listing>> {
        let limit = self.config.confine.as_ref();
        let list = self.lists.get_mut(&id)?;
        let known = std::mem::replace(&mut list.outside, listing.outside.len());
        // Of those that the user has not been told about.
        let outside = limit
            .filter(|_| listing.outside.len() > known)
            .map(|limit| {
                Text::new("list-outside")
                    .with("n", listing.outside.len())
                    .with("limit", limit.shown())
            });
        if !std::mem::take(&mut list.unread) {
            let listing = if stale {
                without_strangers(listing, &list.members)
            } else {
                listing
            };
            if let Some(text) = outside {
                self.warn(text);
            }
            return Some(listing);
        }
        let beyond: HashSet<&PathBuf> = listing.outside.iter().collect();
        let what = list.what.clone();
        let there: HashSet<PathBuf> = listing.entries.iter().filter_map(path_of).collect();
        let lines = list.members.len();
        let mut seen = HashSet::new();
        let members = Arc::make_mut(&mut list.members);
        let mut found = 0;
        members.retain(|m| {
            let real = there.contains(&m.path);
            found += usize::from(real || beyond.contains(&m.path));
            real && seen.insert(m.path.clone())
        });
        if there.is_empty() {
            self.lists.remove(&id);
            self.warn(match outside {
                Some(text) => text,
                None => Text::new("list-no-files").with("what", what),
            });
            return None;
        }
        // They are out of the list, and not only of what it shows.
        list.outside = 0;
        let not_files = Text::new("list-not-files").with("n", lines - found);
        match outside {
            Some(text) if found < lines => {
                let both = Text::new("list-outside-too");
                self.warn(both.with("what", text).with("also", not_files));
            }
            Some(text) => self.warn(text),
            None if found < lines => self.warn(not_files),
            None => {}
        }
        Some(listing)
    }

    /// Goes after what an operation moved, in every list.
    pub(super) fn follow_in_lists(&mut self, moved: &[Moved]) {
        if !moved.is_empty() {
            for list in self.lists.values_mut() {
                list.follow(moved);
            }
        }
    }

    /// Goes after the files that another program gave a new name, in the
    /// lists and in the panes that show or remember them.
    pub(super) fn renamed_outside(&mut self, pairs: Vec<(PathBuf, PathBuf)>) {
        // The watcher tells what we rename too. After the operation it changes
        // nothing: nobody has the old name. Before, it would be done twice.
        let ours = |from: &PathBuf| self.operations.values().any(|o| o.renames.contains(from));
        let moved: Vec<Moved> = pairs
            .into_iter()
            .filter(|(from, _)| !ours(from))
            .map(|(from, to)| Moved {
                from,
                to,
                trashed: false,
            })
            .collect();
        if moved.is_empty() {
            return;
        }
        let mut changed = HashSet::new();
        for (&id, list) in &mut self.lists {
            let repathed = list.follow(&moved);
            if !repathed.is_empty() {
                changed.insert(id);
                for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
                    pane.follow(id, &repathed);
                }
            }
        }
        // What is being read has the old names: it is asked for again.
        for t in 0..self.tabs.len() {
            for p in 0..2 {
                let of_these = |w: &mut Pending| {
                    let list = w.source.list();
                    list.is_some_and(|id| changed.contains(&id))
                };
                if let Some(pending) = self.tabs[t].panes[p].pending.take_if(of_these) {
                    let awaited = self.settling == Some(pending.id);
                    self.request(t, p, pending);
                    if awaited {
                        self.settling = Some(self.next_id);
                    }
                }
            }
        }
    }

    /// `zd`: out of the list, and the files stay where they are.
    pub(super) fn drop_entries(&mut self, count: usize) {
        let Some(id) = self.pane().source.list() else {
            return self.warn("list-only");
        };
        let target = if matches!(self.mode, Mode::Visual) {
            Target::Selection
        } else {
            Target::Lines(count)
        };
        let paths: HashSet<PathBuf> = match self.take(target) {
            Ok(paths) => paths.into_iter().collect(),
            Err(message) => return self.warn(message),
        };
        if let Some(list) = self.lists.get_mut(&id) {
            Arc::make_mut(&mut list.members).retain(|m| !paths.contains(&m.path));
        }
        for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
            if pane.source.list() == Some(id) {
                pane.drop_entries(&paths);
            }
        }
        self.info(Text::new("list-dropped").with("n", paths.len()));
    }

    /// Warns, and leaves Visual, if the pane shows a list.
    pub(super) fn refuse_in_list(&mut self) -> bool {
        let inside = self.pane().is_list();
        if inside {
            self.refuse_list();
        }
        inside
    }

    pub(super) fn refuse_list(&mut self) {
        if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
        }
        self.warn("list-not-a-dir");
    }

    /// `gf`: where the file really is.
    pub(super) fn go_to_real_dir(&mut self) {
        if !self.pane().is_list() {
            return self.warn("list-only");
        }
        let Some(path) = self.pane().current_path() else {
            return self.warn("no-file");
        };
        let name = path.file_name().unwrap_or_default();
        if name.as_bytes().starts_with(b".") {
            // The list shows it either way.
            self.pane_mut().show_hidden = true;
        }
        self.go_to(&path);
    }

    /// The differences of a comparison, each side in the pane that shows it.
    pub(super) fn open_differences(&mut self, found: &Comparison, dirs: [&Path; 2]) {
        let extent = if found.truncated {
            Extent::Cut
        } else {
            Extent::Whole
        };
        let mut counts = [0; 2];
        for (side, absent) in [(0, Side::OnlyRight), (1, Side::OnlyLeft)] {
            let (dir, other) = (dirs[side], dirs[1 - side]);
            let members: Vec<Member> = found
                .differences
                .iter()
                .filter(|d| d.side != absent)
                .map(|d| Member::new(dir.join(&d.path), Some(d.side)))
                .collect();
            counts[side] = members.len();
            let panes = &self.current_tab().panes;
            let Some(pane) = panes.iter().position(|p| p.dir() == dir) else {
                continue;
            };
            if !members.is_empty() {
                let what = Text::new("list-compare").with("path", self.display_path(other));
                self.open_list(pane, what, extent, dir.to_path_buf(), members, false);
            }
        }
        let text = Text::new("compare-done")
            .with("here", counts[0])
            .with("there", counts[1]);
        self.info(text);
    }

    /// The title of a list: what it is, how many it has and where from.
    pub fn list_title(&self, pane: &super::Pane) -> Option<(String, String)> {
        let list = self.lists.get(&pane.source.list()?)?;
        let n = pane.listing.as_ref().map_or(0, |l| l.entries.len());
        let count = match list.extent {
            Extent::Whole => Text::new("list-count").with("n", n),
            Extent::Of { total, unfinished } => {
                let id = if unfinished {
                    "list-count-unfinished"
                } else {
                    "list-count-of"
                };
                Text::new(id).with("n", n).with("total", total)
            }
            Extent::Cut => Text::new("list-count-cut").with("n", n),
        };
        let catalog = self.catalog();
        Some((catalog.text(&list.what), catalog.text(&count)))
    }
}

fn path_of(entry: &crate::fs::Entry) -> Option<PathBuf> {
    Some(entry.dir.as_ref()?.join(&entry.name))
}

fn without_strangers(mut listing: Arc<Listing>, members: &[Member]) -> Arc<Listing> {
    let known: HashSet<&Path> = members.iter().map(|m| m.path.as_path()).collect();
    Arc::make_mut(&mut listing)
        .entries
        .retain(|e| path_of(e).is_some_and(|path| known.contains(path.as_path())));
    listing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(paths: &[&str]) -> FileList {
        let members = paths.iter().map(|p| Member::new(p.into(), None)).collect();
        FileList {
            what: "".into(),
            extent: Extent::Whole,
            members: Arc::new(members),
            unread: false,
            outside: 0,
        }
    }

    fn step(from: &str, to: &str) -> Moved {
        Moved {
            from: from.into(),
            to: to.into(),
            trashed: to.starts_with("/T/"),
        }
    }

    fn paths(list: &FileList) -> Vec<String> {
        let shown = |m: &Member| {
            let away = m.away.as_ref().map(|a| format!(" > {}", a.display()));
            format!("{}{}", m.path.display(), away.unwrap_or_default())
        };
        list.members.iter().map(shown).collect()
    }

    #[test]
    fn v14_names_and_absences_are_followed() {
        let mut l = list(&["/d", "/d-x/f", "/d/s/f", "/e/f"]);
        l.follow(&[step("/d", "/n")]);
        assert_eq!(paths(&l), ["/n", "/d-x/f", "/n/s/f", "/e/f"]);
        l.follow(&[step("/n", "/T/n"), step("/e/f", "/o/f")]);
        assert_eq!(
            paths(&l),
            ["/n > /T/n", "/d-x/f", "/n/s/f > /T/n/s/f", "/e/f > /o/f"]
        );
        // Renamed where it was taken: it is still away.
        l.follow(&[step("/o/f", "/o/g"), step("/T/n", "/n")]);
        assert_eq!(paths(&l), ["/n", "/d-x/f", "/n/s/f", "/e/f > /o/g"]);
    }

    #[test]
    fn v14_swaps_and_names_left_free() {
        let mut l = list(&["/a", "/b"]);
        l.follow(&[step("/a", "/t"), step("/b", "/a"), step("/t", "/b")]);
        assert_eq!(paths(&l), ["/b", "/a"]);
        l.follow(&[step("/b", "/T/b")]);
        l.follow(&[step("/a", "/b")]);
        assert_eq!(paths(&l), ["/b > /T/b", "/b"]);
        l.follow(&[step("/b", "/a")]);
        l.follow(&[step("/T/b", "/b")]);
        assert_eq!(paths(&l), ["/b", "/a"]);
    }
}
