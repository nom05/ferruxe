//! Claude at the side: what it sees, when it may change something and what
//! happens then. The time comes from outside, as everything else.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::{Effect, Mode, Pane, State};
use crate::claude::request::Request;
use crate::claude::{Call, News, Order, Reply, VERSION, describe};
use crate::config::View;
use crate::config::state::encode;
use crate::input::{Key, keys_to_string};
use crate::ops::JobState;

/// Files that are named of the marked ones, and of the selected ones.
const NAMED: usize = 200;
/// What their paths may take, so that the whole fits in a line.
const NAMED_BYTES: usize = 100 * 1024;
/// How long nothing has to happen before a change is told.
const CALM: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
struct Wait {
    call: Call,
    revision: u64,
    until: Duration,
}

/// What there is to know about whoever is at the side.
#[derive(Debug, Default)]
pub(super) struct Aside {
    /// Since some moment that does not matter.
    now: Duration,
    client: Option<u64>,
    /// Goes up when what Claude sees is found to be other.
    revision: u64,
    /// What it saw with that revision.
    seen: u64,
    /// When something last happened, and how things were then.
    stirred: Duration,
    glimpse: u64,
    /// Nobody has looked since then.
    unseen: bool,
    waits: Vec<Wait>,
    /// The directories to practise in made in this session.
    practice: Vec<PathBuf>,
    /// The last command of Normal mode, only if it was typed in one of them.
    last_command: Option<String>,
}

impl State {
    /// Whether Claude is connected.
    pub fn has_claude(&self) -> bool {
        self.aside.client.is_some()
    }

    /// Says what time it is, and gives what was waiting for it.
    pub fn tick(&mut self, now: Duration) -> Vec<Effect> {
        self.aside.now = now;
        self.serve_waits();
        std::mem::take(&mut self.effects)
    }

    /// When `tick` has something to do.
    pub fn deadline(&self) -> Option<Duration> {
        let aside = &self.aside;
        let first = aside.waits.iter().map(|w| w.until).min()?;
        let look = aside.unseen && self.is_quiet();
        Some(if look {
            first.min(aside.stirred + CALM)
        } else {
            first
        })
    }

    /// Nothing is half done.
    fn is_quiet(&self) -> bool {
        self.typeahead.is_empty() && !self.parser.is_pending() && !self.is_busy()
    }

    // --- News ------------------------------------------------------------

    pub(super) fn claude_news(&mut self, news: News) {
        match news {
            News::Connected(client) => {
                self.aside.client = Some(client);
                self.aside.glimpse = self.glimpse();
                self.aside.unseen = true;
            }
            News::Gone(client) => {
                self.aside.waits.retain(|w| w.call.client != client);
                if self.aside.client == Some(client) {
                    self.aside.client = None;
                }
            }
            News::Cancelled(call) => self.aside.waits.retain(|w| w.call != call),
            News::Asked { call, tool, args } => match Request::parse(&tool, args) {
                Ok(request) => self.asked(call, request),
                Err(why) => self.reply(call, Err(why)),
            },
        }
    }

    fn reply(&mut self, call: Call, reply: Reply) {
        let order = Order::Reply { call, reply };
        self.effects.push(Effect::Claude(order));
    }

    fn asked(&mut self, call: Call, request: Request) {
        match request {
            Request::State => {
                let state = self.look();
                self.reply(call, Ok(state));
            }
            Request::Wait { revision, seconds } => {
                let until = self.aside.now + Duration::from_secs(seconds);
                self.aside.waits.push(Wait {
                    call,
                    revision,
                    until,
                });
                // This one may be about something that others have seen.
                self.aside.unseen = true;
                self.serve_waits();
            }
        }
    }

    // --- Waiting ---------------------------------------------------------

    /// Something happened. A key counts even if nothing changed with it.
    pub(super) fn stir(&mut self, key: bool) {
        if !self.has_claude() {
            return;
        }
        let glimpse = self.glimpse();
        if key || glimpse != self.aside.glimpse {
            self.aside.glimpse = glimpse;
            self.aside.stirred = self.aside.now;
            self.aside.unseen = true;
        }
    }

    fn serve_waits(&mut self) {
        let now = self.aside.now;
        if self.aside.waits.is_empty() {
            return;
        }
        let calm = self.is_quiet() && now >= self.aside.stirred + CALM;
        let mut state = None;
        if calm && self.aside.unseen {
            state = Some(self.look());
        }
        let revision = self.aside.revision;
        let mut waits = std::mem::take(&mut self.aside.waits);
        let ready = |w: &mut Wait| now >= w.until || (calm && w.revision != revision);
        let over: Vec<Wait> = waits.extract_if(.., ready).collect();
        self.aside.waits = waits;
        for wait in over {
            let mut state = state.clone().unwrap_or_else(|| self.look());
            // At the end of its time, looking may have found something.
            state["changed"] = json!(self.aside.revision != wait.revision);
            self.reply(wait.call, Ok(state));
        }
    }

    /// Enough to notice that something may have changed, and cheap: it is done
    /// after each key.
    fn glimpse(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        let tab = self.current_tab();
        (self.tab, self.tabs.len(), tab.active).hash(&mut hash);
        std::mem::discriminant(&self.mode).hash(&mut hash);
        std::mem::discriminant(&tab.view).hash(&mut hash);
        for pane in &tab.panes {
            let listing = pane.listing.as_ref().map(std::sync::Arc::as_ptr);
            (pane.dir(), pane.source.list(), listing).hash(&mut hash);
            (pane.cursor, pane.anchor, pane.len()).hash(&mut hash);
            (pane.marked.len(), pane.filter.text(), pane.sort).hash(&mut hash);
        }
        for job in &self.jobs {
            job.id.hash(&mut hash);
            std::mem::discriminant(&job.state).hash(&mut hash);
        }
        hash.finish()
    }

    // --- What it sees ----------------------------------------------------

    /// What `state` gives. If it is not what it was, it has a new revision.
    fn look(&mut self) -> Value {
        let mut state = self.view_for_claude();
        let mut hash = DefaultHasher::new();
        state.to_string().hash(&mut hash);
        // A file more and one less, far from the cursor, are a change too.
        for pane in &self.current_tab().panes {
            for entry in pane.listing.iter().flat_map(|l| &l.entries) {
                (&entry.dir, &entry.name).hash(&mut hash);
            }
        }
        let seen = hash.finish();
        if self.aside.revision == 0 || seen != self.aside.seen {
            self.aside.revision += 1;
            self.aside.seen = seen;
        }
        self.aside.unseen = false;
        state["revision"] = json!(self.aside.revision);
        // It moves all the time: it is told, but it is not a change.
        for (shown, job) in state["jobs"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .zip(&self.jobs)
        {
            let progress = job.progress;
            if progress.counted && progress.total_bytes > 0 {
                let percent = progress.bytes.saturating_mul(100) / progress.total_bytes;
                shown["percent"] = json!(percent.min(100));
            }
        }
        state
    }

    fn view_for_claude(&self) -> Value {
        let tab = self.current_tab();
        let on_screen = self.layout().panes;
        let panes: Vec<Value> = (0..2)
            .map(|side| {
                let shown = on_screen.iter().any(|(p, _)| *p == side);
                self.pane_for_claude(&tab.panes[side], side, shown)
            })
            .collect();
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|tab| json!(encode(tab.panes[tab.active].dir())))
            .collect();
        let jobs: Vec<Value> = self
            .jobs
            .iter()
            .map(|job| {
                json!({
                    "title": self.catalog().text(&job.title),
                    "state": job_state(job.state),
                    "conflicts": job.conflicts.len(),
                    "errors": job.failed,
                })
            })
            .collect();
        let mut state = json!({
            "ferruxe": VERSION,
            "language": self.lang.code(),
            "mode": mode_name(&self.mode),
            "view": match tab.view {
                View::Miller => "miller",
                View::Dual => "dual",
                View::Single => "single",
            },
            "tab": self.tab + 1,
            "tabs": tabs,
            "active_pane": side_name(tab.active),
            "panes": panes,
            "jobs": jobs,
        });
        if let Some(limit) = &self.config.confine {
            state["limit"] = json!(encode(limit.path()));
        }
        if let Some(dir) = self.practising() {
            let marks: Map<String, Value> = self
                .marks
                .iter()
                .filter(|(_, mark)| mark.dir.starts_with(dir))
                .map(|(name, mark)| {
                    let path = match &mark.file {
                        Some(file) => mark.dir.join(file),
                        None => mark.dir.clone(),
                    };
                    (name.to_string(), json!(encode(&path)))
                })
                .collect();
            state["practice"] = json!({
                "directory": encode(dir),
                "last_command": self.aside.last_command,
                "marks": marks,
            });
        }
        state
    }

    fn pane_for_claude(&self, pane: &Pane, side: usize, shown: bool) -> Value {
        let mut out = json!({
            "side": side_name(side),
            "on_screen": shown,
            "directory": encode(pane.dir()),
            "loading": pane.is_navigating() || pane.listing.is_none(),
            "entries": pane.listing.as_ref().map_or(0, |l| l.entries.len()),
            "visible": pane.len(),
            "sort": { "by": pane.sort.key.id(), "reverse": pane.sort.reverse },
            "marked": few(pane.marked.len(), pane.marked_entries().map(|e| pane.path_of(e))),
        });
        out["kind"] = json!(if pane.is_list() {
            "list"
        } else if pane.is_archive() {
            "archive"
        } else {
            "directory"
        });
        if let super::Source::Archive { file, .. } = &pane.source {
            out["archive"] = json!(encode(file));
        }
        if let Some((what, count)) = self.list_title(pane) {
            out["title"] = json!(format!("{what} · {count}"));
        } else {
            // In a list they are always shown.
            out["shows_hidden"] = json!(pane.show_hidden);
        }
        if !pane.filter.is_empty() {
            out["filter"] = json!({
                "text": pane.filter.text(),
                "hides_what_matches": pane.filter.is_excluding(),
            });
        }
        if let (Some(entry), Some(path)) = (pane.current(), pane.current_path()) {
            let mut file = describe(&path, entry);
            file["position"] = json!(pane.cursor + 1);
            out["cursor"] = file;
        }
        if let Some((from, to)) = pane.selection() {
            let paths = (from..=to).filter_map(|i| pane.path(i));
            out["selection"] = few(to - from + 1, paths);
        }
        out
    }

    // --- Practising ------------------------------------------------------

    /// The directory to practise in where the active pane is.
    fn practising(&self) -> Option<&Path> {
        let dir = self.pane().dir();
        let mut made = self.aside.practice.iter();
        made.find(|made| dir.starts_with(made))
            .map(PathBuf::as_path)
    }

    /// Before a key of Normal mode: what is typed, if it can be told later.
    pub(super) fn typed_in_practice(&self, key: Option<Key>) -> Option<String> {
        self.practising()?;
        let key = key.map(|key| keys_to_string(&[key]));
        Some(self.parser.pending() + &key.unwrap_or_default())
    }

    /// After it. Outside, what was typed before is forgotten too.
    pub(super) fn remember_typed(&mut self, typed: Option<String>) {
        if typed.is_none() || !self.parser.is_pending() {
            self.aside.last_command = typed;
        }
    }
}

fn side_name(side: usize) -> &'static str {
    if side == 0 { "left" } else { "right" }
}

/// The first ones, how many there are, and whether some are left out.
fn few(count: usize, paths: impl Iterator<Item = PathBuf>) -> Value {
    let mut room = NAMED_BYTES;
    let named: Vec<String> = paths
        .take(NAMED)
        .map(|path| encode(&path))
        .take_while(|path| {
            // As it is written: some characters take six.
            let size = json!(path).to_string().len() + 1;
            let fits = size <= room;
            room = room.saturating_sub(size);
            fits
        })
        .collect();
    json!({ "count": count, "cut": named.len() < count, "paths": named })
}

fn job_state(state: JobState) -> &'static str {
    match state {
        JobState::Queued => "queued",
        JobState::Running => "running",
        JobState::Paused => "paused",
        JobState::Waiting => "waiting",
        JobState::Syncing => "syncing",
        JobState::Done => "done",
        JobState::Failed => "failed",
        JobState::Cancelled => "cancelled",
    }
}

fn mode_name(mode: &Mode) -> &'static str {
    match mode {
        Mode::Normal => "normal",
        Mode::Visual => "visual",
        Mode::Filter { .. } => "filter",
        Mode::Menu(_) | Mode::Programs { .. } => "menu",
        Mode::Rename(_) => "rename",
        Mode::MakeDir { .. } => "mkdir",
        Mode::Confirm(_) => "question",
        Mode::Conflict { .. } => "conflict",
        Mode::Jobs { .. } => "jobs",
        Mode::Errors { .. } => "errors",
        Mode::Command(_) => "command",
        Mode::Comparing { .. } => "comparing",
        Mode::Find(_) => "finder",
        Mode::List { .. } => "window",
    }
}
