//! The fuzzy finder: what is typed, what was found and where to go.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use super::{Effect, Mode, State};
use crate::find::{Found, Hit, Query};
use crate::i18n::Text;
use crate::input::{Key, KeyCode, LineEdit, LineOutcome};
use crate::text;

#[derive(Debug, Clone)]
pub struct Finder {
    pub id: u64,
    pub root: PathBuf,
    pub line: LineEdit,
    pub hidden: bool,
    pub hits: Vec<Hit>,
    pub cursor: usize,
    pub matched: usize,
    pub total: usize,
    pub done: bool,
    /// The query that the hits answer.
    answered: Option<(String, bool)>,
}

impl Finder {
    fn query(&self) -> Query {
        Query {
            id: self.id,
            root: self.root.clone(),
            text: self.line.text().to_string(),
            hidden: self.hidden,
        }
    }

    pub fn current(&self) -> Option<&Hit> {
        self.hits.get(self.cursor)
    }

    /// Whether a key that acts on the results has to wait for them.
    pub(super) fn must_wait_for(&self, key: Key) -> bool {
        let acts = matches!(
            (key.code, key.ctrl),
            (KeyCode::Enter, _) | (KeyCode::Char('v' | 'q'), true)
        );
        let current = self
            .answered
            .as_ref()
            .is_some_and(|(text, hidden)| text == self.line.text() && *hidden == self.hidden);
        acts && (!current || (self.hits.is_empty() && !self.done))
    }
}

impl State {
    pub(super) fn open_finder(&mut self) {
        let finder = Finder {
            id: self.fresh_id(),
            root: self.pane().dir.clone(),
            line: LineEdit::default(),
            hidden: false,
            hits: Vec::new(),
            cursor: 0,
            matched: 0,
            total: 0,
            done: false,
            answered: None,
        };
        self.effects.push(Effect::Find(finder.query()));
        self.mode = Mode::Find(finder);
    }

    pub(super) fn found(&mut self, found: Found) {
        let Mode::Find(finder) = &mut self.mode else {
            return;
        };
        if finder.id != found.id {
            return;
        }
        finder.answered = Some((found.text, found.hidden));
        finder.hits = found.hits;
        finder.matched = found.matched;
        finder.total = found.total;
        finder.done = found.done;
        finder.cursor = finder.cursor.min(finder.hits.len().saturating_sub(1));
    }

    fn close_finder(&mut self) {
        self.mode = Mode::Normal;
        self.effects.push(Effect::FindStop);
    }

    pub(super) fn finder_key(&mut self, key: Key) {
        let page = self.layout().rows.saturating_sub(1).max(1);
        let Mode::Find(finder) = &mut self.mode else {
            return;
        };
        let last = finder.hits.len().saturating_sub(1);
        match (key.code, key.ctrl) {
            (KeyCode::Down, _) | (KeyCode::Char('n' | 'j'), true) => {
                finder.cursor = (finder.cursor + 1).min(last);
            }
            (KeyCode::Up, _) | (KeyCode::Char('p' | 'k'), true) => {
                finder.cursor = finder.cursor.saturating_sub(1);
            }
            (KeyCode::PageDown, _) => finder.cursor = (finder.cursor + page).min(last),
            (KeyCode::PageUp, _) => finder.cursor = finder.cursor.saturating_sub(page),
            // Before the line: there `<c-h>` erases.
            (KeyCode::Char('h'), true) => {
                finder.hidden = !finder.hidden;
                finder.cursor = 0;
                let query = finder.query();
                self.effects.push(Effect::Find(query));
            }
            (KeyCode::Enter, _) => self.choose(false),
            (KeyCode::Char('v'), true) => self.choose(true),
            (KeyCode::Char('q'), true) => self.list_results(),
            _ => match finder.line.feed(key) {
                LineOutcome::Changed => {
                    finder.cursor = 0;
                    let query = finder.query();
                    self.effects.push(Effect::Find(query));
                }
                LineOutcome::Cancel => self.close_finder(),
                LineOutcome::Accept | LineOutcome::Moved | LineOutcome::Ignored => {}
            },
        }
    }

    /// Goes to the chosen result, and marks it if asked to.
    fn choose(&mut self, mark: bool) {
        let Mode::Find(finder) = &self.mode else {
            return;
        };
        let Some(hit) = finder.current() else {
            return;
        };
        let path = finder.root.join(&hit.path);
        // Whatever hides it on the way has to give way.
        let dotted = hit
            .path
            .file_name()
            .is_some_and(|n| n.as_bytes().starts_with(b"."));
        self.close_finder();
        self.pane_mut().update_filter(|p| {
            p.show_hidden |= dotted;
            p.filter = Default::default();
        });
        let name = path.file_name().map(OsStr::to_os_string);
        if path.parent() == Some(&self.pane().dir) {
            let pane = self.pane_mut();
            if let Some(name) = name
                && let Some(at) = pane.find(&name)
            {
                pane.cursor = at;
                if mark {
                    pane.marked.insert(name);
                }
            }
        } else {
            self.mark_on_arrival = mark.then(|| path.clone());
            self.go_to(&path);
        }
    }

    fn list_results(&mut self) {
        let Mode::Find(finder) = &self.mode else {
            return;
        };
        if finder.hits.is_empty() {
            return;
        }
        let shown = finder.hits.len();
        let title = if finder.matched > shown {
            Text::new("finder-title-some")
                .with("shown", shown)
                .with("total", finder.matched)
        } else {
            Text::new("finder-title")
        }
        .with("text", finder.line.text());
        let title = self.catalog().text(&title);
        let lines = finder
            .hits
            .iter()
            .map(|h| text::sanitize(&h.path.to_string_lossy()).into_owned())
            .collect();
        let paths = finder
            .hits
            .iter()
            .map(|h| Some(finder.root.join(&h.path)))
            .collect();
        self.close_finder();
        self.mode = Mode::List {
            title,
            lines,
            paths,
            cursor: 0,
        };
    }
}
