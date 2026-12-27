//! What a ferruxe takes along when another goes on with its work somewhere
//! else. Besides what is saved for the next session: what can be undone, the
//! lists, the filters and the marked files.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::files::{Extent, FileList};
use super::pane::{Goal, History, ListView, Pane, Pending};
use super::{Effect, Source, State, Tab};
use crate::config::Place;
use crate::config::state::{self, decode, encode};
use crate::fs::compare::Side;
use crate::fs::{Filter, Member, Sort, SortKey};
use crate::i18n::Text;
use crate::ops::{Journal, Step};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Luggage {
    session: state::State,
    /// For each tab of the session.
    panes: Vec<Vec<Packed>>,
    lists: Vec<List>,
    done: Vec<Change>,
    undone: Vec<Change>,
    /// The directories to practise in: whoever has them removes them.
    practice: Vec<String>,
    placing: Option<Place>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Packed {
    /// What is shown, if it is a list, and the file under its cursor.
    list: Option<u64>,
    file: Option<String>,
    view: View,
    dir_sort: (String, bool),
    /// The file under the cursor in each directory.
    positions: Vec<(String, String)>,
    history: Vec<(Option<u64>, String)>,
    history_at: usize,
    /// How the lists that it can go back to were left.
    views: Vec<(u64, View)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct View {
    sort: (String, bool),
    filter: String,
    excluding: bool,
    marked: Vec<String>,
    file: Option<String>,
    cursor: usize,
    top: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct List {
    id: u64,
    /// In the language that there was.
    what: String,
    extent: Extent,
    outside: usize,
    unread: bool,
    /// Path, where it is now and what a comparison said.
    members: Vec<(String, Option<String>, Option<Side>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Change {
    title: String,
    steps: Vec<Step>,
}

fn pack_sort(sort: Sort) -> (String, bool) {
    (sort.key.id().into(), sort.reverse)
}

fn unpack_sort((key, reverse): &(String, bool)) -> Sort {
    Sort {
        key: SortKey::from_id(key).unwrap_or(SortKey::Name),
        reverse: *reverse,
    }
}

fn unpack_filter(view: &View) -> Filter {
    if view.excluding {
        Filter::excluding(&view.filter)
    } else {
        Filter::new(&view.filter)
    }
}

fn pack_all<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> Vec<String> {
    paths.into_iter().map(|path| encode(path)).collect()
}

fn pack_pane(pane: &Pane) -> Packed {
    let views = pane.views.iter().map(|(id, view)| {
        let view = View {
            sort: pack_sort(view.sort),
            filter: view.filter.text().into(),
            excluding: view.filter.is_excluding(),
            marked: pack_all(&view.marked),
            file: view.file.as_deref().map(encode),
            cursor: view.cursor,
            top: view.top,
        };
        (*id, view)
    });
    let positions = pane.positions.iter();
    let places = pane.history.places().iter();
    Packed {
        list: pane.source.list(),
        file: pane.current_path().as_deref().map(encode),
        view: View {
            sort: pack_sort(pane.sort),
            filter: pane.filter.text().into(),
            excluding: pane.filter.is_excluding(),
            marked: pack_all(&pane.marked),
            ..View::default()
        },
        dir_sort: pack_sort(pane.dir_sort()),
        positions: positions
            .map(|(dir, name)| (encode(dir), encode(Path::new(name))))
            .collect(),
        history: places
            .map(|place| (place.list(), encode(place.dir())))
            .collect(),
        history_at: pane.history.at,
        views: views.collect(),
    }
}

/// Over a pane that already is where the session says.
fn unpack_pane(pane: &mut Pane, packed: &Packed) {
    for (dir, name) in &packed.positions {
        let dir = decode(dir);
        // The session knows better where it was in the one shown.
        if dir != pane.dir() || packed.list.is_some() {
            pane.remember(dir, decode(name).into_os_string());
        }
    }
    let places = packed.history.iter().map(|(list, dir)| match list {
        Some(id) => Source::List {
            id: *id,
            origin: decode(dir),
        },
        None => Source::Dir(decode(dir)),
    });
    pane.history = History::restored(places.collect(), packed.history_at);
    for (id, view) in &packed.views {
        let view = ListView {
            sort: unpack_sort(&view.sort),
            filter: unpack_filter(view),
            marked: view.marked.iter().map(|path| decode(path)).collect(),
            file: view.file.as_deref().map(decode),
            cursor: view.cursor,
            top: view.top,
        };
        pane.views.insert(*id, view);
    }
    pane.dir_sort = unpack_sort(&packed.dir_sort);
    pane.sort = unpack_sort(&packed.view.sort);
    pane.filter = unpack_filter(&packed.view);
    pane.marked = packed.view.marked.iter().map(|p| decode(p)).collect();
    if let Some(id) = packed.list {
        let origin = pane.dir().to_path_buf();
        pane.source = Source::List { id, origin };
    }
}

impl State {
    /// All that another needs to go on from here.
    pub fn pack(&self) -> Luggage {
        let changes = |journals: &[Journal]| {
            let change = |journal: &Journal| Change {
                title: self.catalog().text(&journal.title),
                steps: journal.steps.clone(),
            };
            journals.iter().map(change).collect()
        };
        let lists = self.lists.iter().map(|(id, list)| {
            let members = list.members().iter();
            List {
                id: *id,
                what: self.catalog().text(&list.what),
                extent: list.extent,
                outside: list.outside,
                unread: list.unread,
                members: members
                    .map(|m| (encode(&m.path), m.away.as_deref().map(encode), m.sign))
                    .collect(),
            }
        });
        Luggage {
            session: self.snapshot_with(true),
            panes: self
                .tabs
                .iter()
                .map(|tab| tab.panes.iter().map(pack_pane).collect())
                .collect(),
            lists: lists.collect(),
            done: changes(&self.done),
            undone: changes(&self.undone),
            practice: pack_all(self.practice_dirs()),
            placing: self.placing,
        }
    }

    /// Goes on where another was.
    pub fn unpack(&mut self, luggage: Luggage, cwd: &Path) -> Vec<Effect> {
        let practice = luggage.practice.iter().map(|dir| decode(dir));
        self.set_practice(practice.collect());
        self.placing = luggage.placing;
        self.restore(&[], &luggage.session, cwd);
        let changes = |changes: Vec<Change>| {
            let journal = |change: Change| Journal {
                title: Text::raw(change.title),
                steps: change.steps,
            };
            changes.into_iter().map(journal).collect()
        };
        self.done = changes(luggage.done);
        self.undone = changes(luggage.undone);
        for list in luggage.lists {
            let members = list.members.into_iter().map(|(path, away, sign)| Member {
                path: decode(&path),
                away: away.as_deref().map(decode),
                sign,
            });
            self.next_id = self.next_id.max(list.id);
            let known = FileList {
                what: Text::raw(list.what),
                extent: list.extent,
                members: Arc::new(members.collect()),
                unread: list.unread,
                outside: list.outside,
            };
            self.lists.insert(list.id, known);
        }
        // Some tab may make no sense any more, and then nothing fits.
        if luggage.panes.len() == self.tabs.len() {
            for (t, packed) in luggage.panes.iter().enumerate() {
                self.unpack_tab(t, packed);
            }
        }
        self.finish();
        std::mem::take(&mut self.effects)
    }

    fn unpack_tab(&mut self, t: usize, packed: &[Packed]) {
        let Tab { panes, .. } = &mut self.tabs[t];
        for (pane, packed) in panes.iter_mut().zip(packed) {
            unpack_pane(pane, packed);
        }
        for (p, packed) in packed.iter().enumerate().take(2) {
            let place = self.tabs[t].panes[p].source.clone();
            if place.list().is_some() {
                let file = packed.file.as_deref().map(decode);
                let goal = file.map_or(Goal::Remembered, Goal::File);
                self.request(t, p, Pending::new(place, goal));
            }
        }
    }
}
