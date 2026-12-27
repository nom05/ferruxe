//! Claude at the side: what it sees, when it may change something and what
//! happens then. The time comes from outside, as everything else.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::files::Extent;
use super::{Effect, Goal, MindMenu, Mode, Pane, Pending, Question, Source, State, Tab};
use crate::claude::errand::{Errand, Outcome, What};
use crate::claude::mind::{Model, Pick};
use crate::claude::open::{Multiplexer, Opened, Start, Wanted};
use crate::claude::request::Request;
use crate::claude::{Call, News, Order, Reply, VERSION, describe, manual, say};
use crate::config::View;
use crate::config::state::encode;
use crate::fs::Member;
use crate::i18n::{Lang, Text};
use crate::input::{Key, KeyCode, keys_to_string};
use crate::ops::JobState;

/// Files that are named of the marked ones, and of the selected ones.
const NAMED: usize = 200;
/// What their paths may take, so that the whole fits in a line.
const NAMED_BYTES: usize = 100 * 1024;
/// How long nothing has to happen before a change is told.
const CALM: Duration = Duration::from_millis(500);

/// How long the user must have been without typing for Claude to act.
const REST: Duration = Duration::from_secs(1);
/// After Claude acts, keys were meant for what there was before.
const STUNNED: Duration = Duration::from_millis(500);
/// How long a disk may take.
const PATIENCE: Duration = Duration::from_secs(30);
/// Searches at the same time.
const SEARCHES: usize = 4;

#[derive(Debug, Clone)]
struct Wait {
    call: Call,
    revision: u64,
    until: Duration,
}

/// A change of Claude that is under way: there is one at a time.
#[derive(Debug)]
struct Doing {
    call: Call,
    until: Duration,
    stage: Stage,
}

#[derive(Debug)]
enum Stage {
    /// A worker looks at the disk.
    Looking { id: u64, wish: Wish },
    /// The active pane reads the place.
    Arriving { to: Source, wish: Wish },
}

#[derive(Debug, Clone)]
enum Wish {
    Go {
        file: Option<PathBuf>,
    },
    /// The new tab is there already.
    Practice,
    List {
        title: String,
        missing: usize,
        outside: usize,
    },
}

/// What there is to know about whoever is at the side.
#[derive(Debug, Default)]
pub(super) struct Aside {
    /// Since some moment that does not matter.
    pub(super) now: Duration,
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
    last_key: Option<Duration>,
    /// Until when keys are discarded.
    stunned: Option<Duration>,
    doing: Option<Doing>,
    finding: HashMap<u64, Call>,
    /// The files that Claude marked.
    marked: HashSet<PathBuf>,
    /// The user knows what Claude sees and agrees.
    pub(super) agreed: bool,
    /// What was last picked to open it with.
    pub(super) pick: Option<Pick>,
}

impl State {
    /// Whether Claude is connected.
    pub fn has_claude(&self) -> bool {
        self.aside.client.is_some()
    }

    /// Says what time it is, and gives what was waiting for it.
    pub fn tick(&mut self, now: Duration) -> Vec<Effect> {
        self.aside.now = now;
        self.tick_window();
        if self.aside.doing.as_ref().is_some_and(|d| now >= d.until) {
            self.give_up(say::SLOW);
        }
        self.serve_waits();
        std::mem::take(&mut self.effects)
    }

    /// When `tick` has something to do.
    pub fn deadline(&self) -> Option<Duration> {
        let aside = &self.aside;
        let look = !aside.waits.is_empty() && aside.unseen && self.is_quiet();
        let waits = aside.waits.iter().map(|w| w.until);
        waits
            .chain(aside.doing.iter().map(|d| d.until))
            .chain(look.then_some(aside.stirred + CALM))
            .chain(self.window_deadline())
            .min()
    }

    /// Nothing is half done.
    fn is_quiet(&self) -> bool {
        self.typeahead.is_empty() && !self.parser.is_pending() && !self.is_busy()
    }

    // --- News ------------------------------------------------------------

    pub(super) fn claude_news(&mut self, news: News) {
        if matches!(&news, News::Opened(how) if !matches!(how, Ok(Opened::Here(_)))) {
            self.opening = None;
        }
        match news {
            News::Connected(client) => {
                self.aside.client = Some(client);
                self.aside.glimpse = self.glimpse();
                self.aside.unseen = true;
            }
            News::Gone(client) => self.claude_gone(client),
            News::Cancelled(call) => {
                self.aside.waits.retain(|w| w.call != call);
                self.aside.finding.retain(|_, c| *c != call);
                if matches!(&self.aside.doing, Some(d) if d.call == call) {
                    self.give_up(say::BUSY);
                }
            }
            News::Done { id, outcome } => self.errand_done(id, outcome),
            News::Output { id, bytes } => self.window_output(id, &bytes),
            News::Ended { id, well } => self.window_ended(id, well),
            News::Opened(Ok(Opened::Listening)) => self.info("claude-on"),
            News::Opened(Ok(Opened::Here(id))) => self.open_window(id),
            News::Opened(Ok(Opened::Launched)) => self.info("claude-opened"),
            News::Opened(Ok(Opened::Outside(one, start))) => self.needs_to_move(one, start),
            News::Opened(Err(why)) => self.error(why),
            News::Asked { call, tool, args } => match Request::parse(&tool, args) {
                Ok(request) => self.asked(call, request),
                Err(why) => self.reply(call, Err(why)),
            },
        }
    }

    fn claude_gone(&mut self, client: u64) {
        self.aside.waits.retain(|w| w.call.client != client);
        self.aside.finding.retain(|_, c| c.client != client);
        if matches!(&self.aside.doing, Some(d) if d.call.client == client) {
            self.give_up(say::BUSY);
        }
        if self.aside.client == Some(client) {
            self.aside.client = None;
        }
    }

    // --- `:claude` -------------------------------------------------------

    pub(super) fn start_claude(&mut self, start: Start) {
        if self.is_claude_there(start) {
            return;
        }
        if !self.aside.agreed {
            self.mode = Mode::Confirm(Question::Claude(start));
        } else if start != Start::Listen && self.config.claude_model.is_none() {
            let pick = self.aside.pick.unwrap_or_default();
            self.mode = Mode::Mind(MindMenu { start, pick });
        } else {
            self.launch_claude(start);
        }
    }

    /// There is nothing to start, and the user knows why.
    fn is_claude_there(&mut self, start: Start) -> bool {
        let opens = start != Start::Listen;
        if self.window.as_ref().is_some_and(|w| w.ended) {
            self.window = None;
        }
        if opens && self.show_window() {
            if start == Start::Course {
                self.info("claude-course-inside");
            }
        } else if self.window.is_some() || self.has_claude() {
            self.info("claude-already");
        } else if opens && self.opening.is_some() {
            self.info("claude-opened");
        } else {
            return false;
        }
        true
    }

    fn launch_claude(&mut self, start: Start) {
        if start != Start::Listen {
            self.opening = Some(self.pushed - self.typeahead.len().min(self.pushed));
        }
        self.effects.push(Effect::Claude(Order::Start(start)));
    }

    pub(super) fn mind_key(&mut self, key: Key) {
        let asks_effort = self.config.claude_effort.is_none();
        let Mode::Mind(MindMenu { start, pick }) = &mut self.mode else {
            return;
        };
        // The effort of the one that Claude Code has is its own too.
        let moves_effort = asks_effort && pick.model != Model::Own;
        match key.code {
            KeyCode::Char('c') if key.ctrl => self.mode = Mode::Normal,
            KeyCode::Char('j') | KeyCode::Down => pick.move_model(1),
            KeyCode::Char('k') | KeyCode::Up => pick.move_model(-1),
            KeyCode::Char('g') | KeyCode::Home => pick.model = Model::ALL[0],
            KeyCode::Char('G') | KeyCode::End => pick.model = Model::Own,
            KeyCode::Char('h') | KeyCode::Left if moves_effort => pick.move_effort(-1),
            KeyCode::Char('l') | KeyCode::Right if moves_effort => pick.move_effort(1),
            KeyCode::Enter => {
                let (start, pick) = (*start, *pick);
                self.mode = Mode::Normal;
                if self.aside.pick != Some(pick) {
                    self.aside.pick = Some(pick);
                    self.effects.push(Effect::Claude(Order::Remember(pick)));
                }
                // Another one may have connected meanwhile.
                if !self.is_claude_there(start) {
                    self.launch_claude(start);
                }
            }
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            _ => {}
        }
    }

    /// How Claude Code is to be opened. What the configuration says is not
    /// asked, and comes first.
    pub fn wanted(&self, start: Start) -> Wanted {
        let pick = self.aside.pick.filter(|p| p.model != Model::Own);
        let (model, effort) = match &self.config.claude_model {
            Some(model) => (Some(model.clone()), None),
            None => (pick.map(|p| p.model.name().into()), pick.map(|p| p.effort)),
        };
        let mut welcome = self.catalog().get("claude-welcome");
        if start != Start::Course {
            welcome.push('\n');
            welcome.push_str(&self.catalog().get("claude-welcome-course"));
        }
        Wanted {
            start,
            model,
            effort: self.config.claude_effort.or(effort),
            welcome,
        }
    }

    /// There is no side where to open it until ferruxe is in a multiplexer.
    fn needs_to_move(&mut self, one: Multiplexer, start: Start) {
        if !self.operations.is_empty() {
            return self.error("claude-move-busy");
        }
        if !matches!(self.mode, Mode::Normal) {
            // The user is with something else by now.
            return self.info("nothing-done");
        }
        self.effects.push(Effect::Claude(Order::Move(one, start)));
    }

    /// This is where another ferruxe has moved to open Claude Code.
    pub fn moved(&mut self, start: Start) -> Vec<Effect> {
        if self.aside.agreed {
            // It was picked there.
            self.launch_claude(start);
        } else {
            self.start_claude(start);
        }
        std::mem::take(&mut self.effects)
    }

    pub(super) fn agree_with_claude(&mut self, start: Start) {
        self.aside.agreed = true;
        self.effects.push(Effect::Claude(Order::Agree));
        self.start_claude(start);
    }

    /// Nobody is there any more.
    pub(super) fn forget_claude(&mut self) {
        if let Some(client) = self.aside.client {
            self.claude_gone(client);
        }
    }

    pub(super) fn stop_claude(&mut self) {
        self.forget_claude();
        self.window = None;
        self.opening = None;
        self.effects.push(Effect::Claude(Order::Stop));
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
            Request::Find(_) if self.aside.finding.len() >= SEARCHES => {
                self.reply(call, Err(say::MANY_SEARCHES.into()));
            }
            Request::Find(search) => {
                let what = What::Find(search, call.cancel.clone());
                let id = self.send(what);
                self.aside.finding.insert(id, call);
            }
            Request::Manual { chapter, lang } => {
                // Galician reads Spanish better than English.
                let theirs = usize::from(!matches!(self.lang, Lang::Es | Lang::Gl));
                let page = manual::read(chapter.as_deref(), lang.unwrap_or(theirs));
                self.reply(call, page.map(Value::String));
            }
            Request::Go(_) | Request::Mark(_) | Request::ShowList { .. } | Request::Practice
                if !self.may_act() =>
            {
                self.reply(call, Err(say::BUSY.into()));
            }
            Request::Practice => {
                let base = self.claude_dir.clone();
                self.look_first(call, What::Practice(base), Wish::Practice);
            }
            Request::Go(path) => {
                self.look_first(call, What::Place(path), Wish::Go { file: None });
            }
            Request::Mark(paths) => {
                let reply = self.mark_for_claude(paths);
                self.reply(call, reply);
            }
            Request::ShowList { title, paths } => {
                let wish = Wish::List {
                    title,
                    missing: 0,
                    outside: 0,
                };
                self.look_first(call, What::Sift(paths), wish);
            }
        }
    }

    // --- Changing what the user sees -------------------------------------

    /// The user is not in the middle of anything. The danger is that the
    /// cursor moves when they are about to press `dd`.
    fn may_act(&self) -> bool {
        let aside = &self.aside;
        matches!(self.mode, Mode::Normal)
            && self.is_quiet()
            && aside.doing.is_none()
            && self.renaming.is_none()
            && self.checking.is_none()
            && aside.last_key.is_none_or(|key| aside.now >= key + REST)
    }

    /// The user is there: a key was pressed, or a program gave the terminal
    /// back.
    pub(super) fn noticed_user(&mut self) {
        self.aside.last_key = Some(self.aside.now);
    }

    fn send(&mut self, what: What) -> u64 {
        let id = self.fresh_id();
        let limit = self.config.confine.clone();
        let errand = Errand { id, limit, what };
        self.effects.push(Effect::Claude(Order::Run(errand)));
        id
    }

    fn look_first(&mut self, call: Call, what: What, wish: Wish) {
        let id = self.send(what);
        self.aside.doing = Some(Doing {
            call,
            until: self.aside.now + PATIENCE,
            stage: Stage::Looking { id, wish },
        });
    }

    fn errand_done(&mut self, id: u64, outcome: Result<Outcome, String>) {
        if let Ok(Outcome::Practice(dir)) = &outcome {
            // It is there, whatever happens now.
            self.aside.practice.push(dir.clone());
        }
        if let Some(call) = self.aside.finding.remove(&id) {
            let reply = outcome.map(|outcome| match outcome {
                Outcome::Found(found) => found,
                _ => Value::Null,
            });
            return self.reply(call, reply);
        }
        let is_it = |d: &mut Doing| matches!(&d.stage, Stage::Looking { id: i, .. } if *i == id);
        // The user may have typed since then: then nobody waits for this.
        let Some(doing) = self.aside.doing.take_if(is_it) else {
            return;
        };
        let Doing { call, until, stage } = doing;
        let Stage::Looking { wish, .. } = stage else {
            return;
        };
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(why) => return self.reply(call, Err(why)),
        };
        // Something else may have happened.
        if !self.may_act() {
            return self.reply(call, Err(say::BUSY.into()));
        }
        let wish = match (outcome, wish) {
            (Outcome::Place { dir, file }, _) => {
                let goal = file.clone().map_or(Goal::Remembered, Goal::File);
                self.navigate(dir, goal);
                Wish::Go { file }
            }
            (
                Outcome::Sifted {
                    there,
                    missing,
                    outside,
                },
                Wish::List { title, .. },
            ) => {
                if there.is_empty() {
                    let limit = self.config.confine.as_ref();
                    let why = say::nothing_to_list(missing, outside, limit);
                    return self.reply(call, Err(why));
                }
                // An archive is not a directory to go back to.
                let pane = self.pane();
                let origin = pane.archive_dir().unwrap_or(pane.dir()).to_path_buf();
                let members = there.into_iter().map(|path| Member::new(path, None));
                let (what, active) = (Text::raw(title.clone()), self.current_tab().active);
                let members = members.collect();
                self.open_list(active, what, Extent::Whole, origin, members, false);
                Wish::List {
                    title,
                    missing,
                    outside,
                }
            }
            (Outcome::Practice(dir), _) => {
                let panes = [(); 2].map(|()| Pane::new(dir.clone()));
                let tab = Tab::new(panes, self.current_tab().view);
                self.tab += 1;
                self.tabs.insert(self.tab, tab);
                self.navigate(dir, Goal::Remembered);
                Wish::Practice
            }
            (Outcome::Sifted { .. } | Outcome::Found(_), _) => return,
        };
        let Some(pending) = &self.pane().pending else {
            // The limit changed meanwhile.
            return self.reply(call, Err(say::NOT_SHOWN.into()));
        };
        let to = pending.source.clone();
        self.aside.doing = Some(Doing {
            call,
            until,
            stage: Stage::Arriving { to, wish },
        });
    }

    /// After each message: whether the place that Claude asked for is there.
    pub(super) fn follow_claude(&mut self) {
        if self.pane().is_navigating() {
            return;
        }
        let arriving = |d: &mut Doing| matches!(d.stage, Stage::Arriving { .. });
        let Some(doing) = self.aside.doing.take_if(arriving) else {
            return;
        };
        let Stage::Arriving { to, wish } = doing.stage else {
            return;
        };
        if self.pane().source != to {
            let why = self.notice.as_ref().map_or("", |(_, text)| text);
            return self.reply(doing.call, Err(say::failed(why)));
        }
        let reply = match wish {
            Wish::Practice => {
                let shown = self.display_path(to.dir());
                self.acted(Text::new("claude-practice").with("path", shown));
                Ok(json!({
                    "directory": encode(to.dir()),
                    "first_lesson": encode(&to.dir().join("1")),
                }))
            }
            Wish::Go { file } => {
                if let Some(file) = &file {
                    self.pane_mut().reveal(file);
                }
                let at = self.pane().current_path();
                let shown = file.as_deref().unwrap_or(to.dir());
                let shown = self.display_path(shown);
                self.acted(Text::new("claude-went").with("path", shown));
                if file.is_some() && file != at {
                    Err(say::FILE_GONE.into())
                } else {
                    Ok(json!({
                        "directory": encode(to.dir()),
                        "cursor": at.map(|path| encode(&path)),
                    }))
                }
            }
            Wish::List {
                title,
                missing,
                outside,
            } => {
                let listed = self.pane().listing.as_ref().map_or(0, |l| l.entries.len());
                let mut text = Text::new("claude-listed")
                    .with("title", title)
                    .with("n", listed);
                if let Some(limit) = self.config.confine.as_ref().filter(|_| outside > 0) {
                    let also = Text::new("list-outside")
                        .with("n", outside)
                        .with("limit", limit.shown());
                    let both = Text::new("list-outside-too");
                    text = both.with("what", text).with("also", also);
                }
                self.acted(text);
                let mut reply = json!({ "listed": listed, "missing": missing });
                if let Some(limit) = &self.config.confine {
                    reply["outside_the_limit"] = json!(outside);
                    reply["limit"] = json!(encode(limit.path()));
                }
                reply["keys"] = self.keys_to_say(listed, true);
                Ok(reply)
            }
        };
        let reply = reply.map(|value| self.with_revision(value));
        self.reply(doing.call, reply);
    }

    /// All of them or none.
    fn mark_for_claude(&mut self, paths: Vec<PathBuf>) -> Reply {
        let pane = self.pane();
        let theirs = pane.marked != self.aside.marked;
        if theirs && !pane.marked.is_empty() {
            return Err(say::THEIR_MARKS.into());
        }
        let mut missing: HashSet<PathBuf> = paths.into_iter().collect();
        let wanted = missing.clone();
        for path in (0..pane.len()).filter_map(|i| pane.path(i)) {
            missing.remove(&path);
        }
        if !missing.is_empty() {
            let missing = missing.iter().map(PathBuf::as_path);
            return Err(say::not_visible(missing));
        }
        let n = wanted.len();
        self.aside.marked.clone_from(&wanted);
        self.pane_mut().marked = wanted;
        self.acted(Text::new("claude-marked").with("n", n));
        let mut reply = json!({ "marked": n });
        if n > 0 {
            reply["keys"] = self.keys_to_say(n, false);
        }
        Ok(self.with_revision(reply))
    }

    fn keys_to_say(&self, n: usize, list: bool) -> Value {
        say::keys(n, list, self.config.trash, &self.config.normal)
    }

    fn with_revision(&mut self, mut value: Value) -> Value {
        value["revision"] = self.look()["revision"].clone();
        value
    }

    /// Something has just changed because of Claude. It is told, and the keys
    /// that were on their way are not for this.
    fn acted(&mut self, text: Text) {
        // What an operation of the user leaves does not move the cursor now.
        self.typed += 1;
        self.aside.stunned = Some(self.aside.now + STUNNED);
        self.info(text);
    }

    /// Whether the next key is discarded.
    pub(super) fn is_stunned(&self) -> bool {
        self.aside.stunned.is_some_and(|end| self.aside.now < end)
    }

    /// A key arrives while a change is under way: the user goes first.
    pub(super) fn yield_to_user(&mut self) {
        if self.aside.doing.is_some() {
            self.give_up(say::BUSY);
        }
    }

    /// Leaves the change that is under way. The pane stays as it is.
    fn give_up(&mut self, why: &str) {
        let Some(doing) = self.aside.doing.take() else {
            return;
        };
        let wish = match &doing.stage {
            Stage::Arriving { wish, .. } => Some(wish),
            Stage::Looking { .. } => None,
        };
        if let Some(Wish::Practice) = wish {
            // The tabs have not changed since: that takes a key.
            self.tabs.remove(self.tab);
            self.tab -= 1;
        } else if wish.is_some() {
            let active = self.current_tab().active;
            self.pane_mut().pending = None;
            // It may have missed something in the meantime.
            let place = self.pane().source.clone();
            self.request(self.tab, active, Pending::climbing(place, Goal::Refresh));
        }
        self.reply(doing.call, Err(why.into()));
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
        // Nor is it a change that the user hides Claude or moves it.
        state["claude_window"] = self.window_for_claude();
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

    /// The directories to practise in made in this session, to remove them.
    pub fn practice_dirs(&self) -> &[PathBuf] {
        &self.aside.practice
    }

    pub(super) fn is_practice(&self, dir: &Path) -> bool {
        self.aside.practice.iter().any(|made| dir.starts_with(made))
    }

    /// The directory to leave the shell in. Those to practise in will be gone.
    pub fn last_dir(&self) -> &Path {
        let tabs = self.tabs.iter().map(|tab| tab.panes[tab.active].dir());
        let mut dirs = std::iter::once(self.pane().dir()).chain(tabs);
        dirs.find(|dir| !self.is_practice(dir))
            .unwrap_or(&self.home)
    }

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

    pub(super) fn last_command(&self) -> Option<String> {
        self.aside.last_command.clone()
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
        Mode::Menu(_) | Mode::Mind(_) | Mode::Programs { .. } => "menu",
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
