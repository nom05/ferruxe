//! Staying within `confine`. Here there is only the text of the paths, so
//! this answers at once in the clear cases and otherwise asks whoever can look
//! at the disk.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rustix::fs::FileType;

use super::{Detour, Effect, Goal, Mode, Pane, Pending, State};
use crate::confine::Limit;
use crate::i18n::Text;
use crate::ops::Conflict;

impl State {
    /// Where the way out of a pane leads, if it is not beyond the limit.
    pub fn above<'a>(&self, pane: &'a Pane) -> Option<&'a Path> {
        let limit = self.config.confine.as_ref();
        let last = |dir: &Path| limit.is_some_and(|l| l.is_itself(dir) || l.is_under(dir));
        pane.above().filter(|_| pane.is_list() || !last(pane.dir()))
    }

    /// Asks which directories of the panes, and of their histories, are
    /// beyond the limit.
    pub(super) fn find_strays(&mut self) {
        let Some(limit) = self.config.confine.clone() else {
            return;
        };
        let panes = self.tabs.iter().flat_map(|t| &t.panes);
        let dirs = panes.flat_map(|pane| {
            let places = pane.history.places().iter().map(|place| place.dir());
            places.chain([pane.dir()]).map(Path::to_path_buf)
        });
        let dirs = dirs.collect();
        self.effects.push(Effect::FindStrays { limit, dirs });
    }

    /// The answer: the panes that show one of them go to the limit, on the
    /// screen or not.
    pub(super) fn strays_found(&mut self, limit: &Limit, dirs: HashSet<PathBuf>) {
        if self.config.confine.as_ref() != Some(limit) {
            return;
        }
        self.strays.extend(dirs);
        for t in 0..self.tabs.len() {
            for p in 0..2 {
                let pane = &mut self.tabs[t].panes[p];
                let coming = |w: &Pending| limit.is_itself(w.source.dir());
                if !self.strays.contains(pane.dir()) || pane.pending.as_ref().is_some_and(coming) {
                    continue;
                }
                if pane.listing.is_none() {
                    // Read when it is on the screen, as the others.
                    pane.source = limit.path().to_path_buf().into();
                    pane.pending = None;
                    self.warn(moved(limit));
                } else {
                    self.expel(t, p, limit);
                }
            }
        }
    }

    fn expel(&mut self, tab: usize, pane: usize, limit: &Limit) {
        self.warn(moved(limit));
        let pending = Pending::climbing(limit.path().to_path_buf(), Goal::Remembered);
        self.request(tab, pane, pending);
    }

    /// There is a limit, or another, or none any more.
    pub(super) fn limit_changed(&mut self) {
        // It may be about the one that there was.
        self.notice = None;
        self.strays.clear();
        self.find_strays();
        if let Mode::Command(mode) = &mut self.mode {
            mode.listing = None;
        }
        for t in 0..self.tabs.len() {
            for p in 0..2 {
                let pane = &mut self.tabs[t].panes[p];
                pane.parent = None;
                pane.parent_pending = None;
                // What is being read was asked for with the old one.
                if let Some(pending) = pane.pending.take() {
                    let settling = self.settling == Some(pending.id);
                    self.request(t, p, pending);
                    if settling {
                        self.settling = Some(self.next_id);
                    }
                } else if self.shown.contains(&(t, p)) {
                    self.refresh(t, p);
                }
            }
        }
    }

    /// `h` in the limit. From a list, the way out is still inside.
    pub(super) fn at_the_top(&mut self) {
        if self.pane().is_list() {
            let origin = self.pane().dir().to_path_buf();
            let active = self.current_tab().active;
            let pending = Pending::climbing(origin, Goal::Remembered);
            return self.request(self.tab, active, pending);
        }
        if let Some(limit) = &self.config.confine {
            self.warn(limit.refusal());
        }
    }

    /// What a pane asked for is beyond the limit.
    pub(super) fn refused(&mut self, tab: usize, pane: usize, pending: Pending) {
        let Some(limit) = self.config.confine.clone() else {
            return;
        };
        // The rest of a command line was meant for that directory.
        self.script.clear();
        let dir = pending.source.dir().to_path_buf();
        self.strays.insert(dir.clone());
        if limit.is_itself(&dir) {
            // The path of the limit leads now to somewhere else.
            self.warn(limit.refusal());
            return self.show_empty(tab, pane, pending);
        }
        let here = &self.tabs[tab].panes[pane];
        let is_out = pending.source == here.source || self.strays.contains(here.dir());
        if pending.climb || is_out {
            return self.expel(tab, pane, &limit);
        }
        match (pending.detour, pending.goal) {
            (Detour::Lower, Goal::File(child)) if child != here.dir() || here.is_list() => {
                let next = here.dir().ancestors();
                let next = next.take_while(|d| **d != *child).last();
                let lower = match next.map(Path::to_path_buf) {
                    Some(next) => Pending {
                        detour: Detour::Lower,
                        ..Pending::new(child, Goal::File(next))
                    },
                    // The directory that a list was made from.
                    None => Pending::climbing(child, Goal::Remembered),
                };
                self.request(tab, pane, lower);
            }
            (Detour::History { steps, back }, _) => self.history_of(tab, pane, steps, back),
            _ => self.warn(limit.refusal()),
        }
    }

    /// Carries out an effect that opens files, once it is known that what they
    /// lead to is inside. So must be their directory, where programs start.
    pub(super) fn open(&mut self, effect: Effect) {
        let files: Vec<&PathBuf> = match &effect {
            Effect::EditAll(paths) | Effect::Beside { paths, .. } => paths.iter().collect(),
            Effect::Open(path)
            | Effect::Edit(path)
            | Effect::Page(path)
            | Effect::Extract { path, .. }
            | Effect::Programs { path, .. } => vec![path],
            _ => Vec::new(),
        };
        let dirs = files.iter().filter_map(|path| path.parent());
        let mut paths: Vec<PathBuf> = dirs.map(Path::to_path_buf).collect();
        paths.dedup();
        paths.extend(files.into_iter().cloned());
        self.admit(paths, effect);
    }

    fn admit(&mut self, paths: Vec<PathBuf>, effect: Effect) {
        let Some(limit) = self.config.confine.clone() else {
            return self.effects.push(effect);
        };
        let id = self.fresh_id();
        self.awaited = Some(id);
        self.effects.push(Effect::Admit {
            id,
            limit,
            paths,
            then: Box::new(effect),
        });
    }

    pub(super) fn admitted(
        &mut self,
        id: u64,
        limit: &Limit,
        paths: Vec<PathBuf>,
        effect: Effect,
        wrong: Option<Text>,
    ) {
        if self.awaited == Some(id) {
            self.awaited = None;
        }
        let of_script = self.script_job == Some(id);
        if of_script {
            self.script_job = None;
        }
        if self.config.confine.as_ref().is_some_and(|now| now != limit) {
            // It was asked with another one.
            self.admit(paths, effect);
            if of_script {
                self.script_job = self.awaited;
            }
        } else if let Some(why) = wrong.filter(|_| self.config.confine.is_some()) {
            if of_script {
                self.script.clear();
            }
            self.warn(why);
        } else {
            self.effects.push(effect);
        }
    }

    /// Both files are where they should, or the operation would not be under
    /// way. What a link leads to is another matter.
    pub(super) fn compare_conflict(&mut self, conflict: Conflict) {
        let is_link = |stat: &crate::ops::Stat| stat.kind() == FileType::Symlink;
        let ends = [
            (&conflict.to, &conflict.target),
            (&conflict.from, &conflict.source),
        ];
        let links = ends.into_iter().filter(|(_, stat)| is_link(stat));
        let links: Vec<PathBuf> = links.map(|(path, _)| path.clone()).collect();
        let effect = Effect::Compare(conflict.to, conflict.from);
        if links.is_empty() {
            self.effects.push(effect);
        } else {
            self.admit(links, effect);
        }
    }
}

fn moved(limit: &Limit) -> Text {
    Text::new("outside-limit-moved").with("limit", limit.shown())
}
