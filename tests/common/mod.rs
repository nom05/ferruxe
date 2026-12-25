//! Drives the state as the program does, but one effect after another and
//! only inside a temporary directory.
#![allow(dead_code)]

pub mod session;

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime};

use ferruxe::claude::Order;
use ferruxe::config::{self, Loaded, state as saved};
use ferruxe::core::{Effect, JobOrder, Message, Question, State};
use ferruxe::find;
use ferruxe::fs::{FsInfo, Kind, Listing, Users, compare, gather_within, list_within, offered};
use ferruxe::i18n::Lang;
use ferruxe::input::parse_keys;
use ferruxe::ops::{
    Event, JobView, Queue, Real, Report, Request, Step, Trash, check_names, explain,
};
use ferruxe::preview;
use ferruxe::ui::{self, Depth, Screen};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;

pub struct Harness {
    pub state: State,
    pub home: PathBuf,
    /// Effects that belong to the rest of the program.
    pub others: Vec<Effect>,
    pub trash: PathBuf,
    queue: Queue,
    events: Receiver<Event>,
    /// What Claude needs from the disk stays in `others`.
    pub hold: bool,
    /// What the clock of the state says.
    pub now: Duration,
    /// Conflicts that got their answer, as job and conflict.
    answered: HashSet<(u64, u64)>,
    /// In another file system.
    pub far: TempDir,
    tmp: TempDir,
}

/// 2026/12/21 10:00:00 UTC.
pub const TIME: u64 = 1_797_847_200;

pub fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = fs::File::create(path).unwrap();
    std::io::Write::write_all(&mut &file, content.as_bytes()).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(TIME))
        .unwrap();
}

/// Without what depends on the machine that runs the test.
fn alike(mut listing: Listing) -> Arc<Listing> {
    for e in &mut listing.entries {
        (e.uid, e.gid) = (1000, 1000);
        if e.kind == Kind::Symlink {
            e.mtime = (TIME as i64, 0);
        }
        if e.kind == Kind::Dir {
            e.size = 4096;
            e.mode = 0o040_755;
            e.mtime = (TIME as i64, 0);
        } else if e.kind == Kind::File {
            let run = e.mode & 0o100 != 0;
            e.mode = if run { 0o100_755 } else { 0o100_644 };
        }
    }
    Arc::new(listing)
}

/// A configuration, with the home of the test in the place of `@home@`.
fn loaded(text: &str, home: &Path) -> Loaded {
    let text = text.replace("@home@", home.to_str().unwrap());
    let (config, diagnostics) = config::parse(&text, Path::new("config.toml"), home);
    Loaded {
        lang: config.language.unwrap_or(Lang::Es),
        config,
        diagnostics,
        ..Loaded::default()
    }
}

impl Harness {
    /// `f01` to `f20`, with the cursor on `f01`.
    pub fn twenty() -> Self {
        Self::new((120, 40), "", |home| {
            for i in 1..=20 {
                write(&home.join(format!("d/f{i:02}")), &format!("fichero {i}\n"));
            }
            home.join("d")
        })
    }

    pub fn new(size: (u16, u16), config: &str, fill: impl FnOnce(&Path) -> PathBuf) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap().join("nom05");
        fs::create_dir(&home).unwrap();
        let start = fill(&home);
        let loaded = loaded(config, &home);
        let mut state = State::new(loaded, home.clone(), size);
        state.trash_dir = fs::canonicalize(tmp.path()).unwrap().join("Trash");
        state.claude_dir = home.join(".local/state/ferruxe/claude");
        state.users = Users::parse(b"nom05:x:1000:1000::/:/bin/sh", b"nom05:x:1000:");
        let effects = state.start(&[start], &saved::State::default(), &home);
        let trash = fs::canonicalize(tmp.path()).unwrap().join("Trash");
        let (sender, events) = channel();
        let far = tempfile::tempdir_in("/dev/shm").unwrap();
        let place = Trash::new(trash.clone()).with_ceiling(far.path().into());
        let queue = Queue::start(Arc::new(Real), place, move |event| {
            let _ = sender.send(event);
        });
        let mut harness = Self {
            state,
            home,
            others: Vec::new(),
            trash,
            queue,
            events,
            hold: false,
            now: Duration::ZERO,
            answered: HashSet::new(),
            far,
            tmp,
        };
        harness.carry_out(effects);
        harness
    }

    pub fn carry_out(&mut self, effects: Vec<Effect>) {
        let mut queue = VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            let message = match effect {
                Effect::List {
                    id,
                    dir,
                    sort,
                    limit,
                } => Message::Listed {
                    id,
                    result: list_within(&dir, sort, limit.as_ref()).map(alike),
                },
                Effect::Offer { id, dir, limit } => Message::Listed {
                    id,
                    result: offered(&dir, limit.as_ref()).map(alike),
                },
                Effect::FindStrays { limit, dirs } => {
                    let dirs = limit.strays(dirs);
                    Message::Strays { limit, dirs }
                }
                Effect::Admit {
                    id,
                    limit,
                    paths,
                    then,
                } => {
                    let wrong = limit.objects_to(&paths);
                    Message::Admitted {
                        id,
                        limit,
                        paths,
                        then,
                        wrong,
                    }
                }
                Effect::Gather {
                    id,
                    origin,
                    members,
                    sort,
                    limit,
                } => Message::Listed {
                    id,
                    result: gather_within(&origin, &members, sort, limit.as_ref()).map(alike),
                },
                Effect::CheckNames { id, pairs } => Message::NamesChecked {
                    id,
                    wrong: check_names(&pairs),
                },
                Effect::FsInfo(dir) => Message::FsInfo {
                    dir,
                    info: FsInfo {
                        kind: "btrfs".into(),
                        free: 412_000_000_000,
                    },
                },
                Effect::Preview(request) => Message::Previewed(
                    preview::compute(&request, &mut None, &|| false).expect("not cancelled"),
                ),
                // Random keys may climb out of the test, and a search from up
                // there would read everything.
                Effect::Find(query) => {
                    if !query.root.starts_with(&self.home) {
                        continue;
                    }
                    Message::Found(find::search(&query))
                }
                Effect::CompareDirs {
                    id,
                    left,
                    right,
                    hidden,
                } => {
                    let result = compare::compare(&left, &right, hidden, &|| false)
                        .map(|found| found.expect("not cancelled"))
                        .map_err(|e| explain(&e));
                    Message::Compared { id, result }
                }
                Effect::Submit { id, title, request } => {
                    if !self.is_inside(&request) {
                        // Random keys may climb out of the test.
                        let report = Report {
                            errors: vec![(PathBuf::new(), "fuera de la prueba".into())],
                            failed: 1,
                            ..Report::default()
                        };
                        let report = Box::new(report);
                        queue.extend(self.state.message(Message::Job(Event::Done { id, report })));
                        continue;
                    }
                    self.queue.submit(id, title, request);
                    let effects = self.wait(id);
                    queue.extend(effects);
                    continue;
                }
                Effect::Job(order) => {
                    match order {
                        JobOrder::Answer(id, answer) => {
                            // As the state does: late news may still list it.
                            let jobs = self.state.jobs.iter().filter(|j| j.id == id);
                            let settled = jobs.flat_map(|j| &j.conflicts).filter(|c| {
                                c.id == answer.conflict || (answer.all && c.allows(answer.choice))
                            });
                            self.answered.extend(settled.map(|c| (id, c.id)));
                            self.queue.answer(id, answer);
                            let effects = self.wait(id);
                            queue.extend(effects);
                        }
                        JobOrder::Cancel(id) => {
                            self.queue.cancel(id);
                            let effects = self.wait(id);
                            queue.extend(effects);
                        }
                        JobOrder::TogglePause(id) => self.queue.toggle_pause(id),
                        JobOrder::Shift { id, up } => self.queue.shift(id, up),
                        JobOrder::Dismiss(id) => self.queue.dismiss(id),
                    }
                    continue;
                }
                Effect::Claude(Order::Run(errand)) if !self.hold => Message::Claude(errand.run()),
                Effect::Watch(_) | Effect::CancelPreview | Effect::FindStop => continue,
                other => {
                    self.others.push(other);
                    continue;
                }
            };
            queue.extend(self.state.message(message));
        }
    }

    /// Nothing outside the temporary directory is ever touched.
    fn is_inside(&self, request: &Request) -> bool {
        let root = fs::canonicalize(self.tmp.path()).unwrap();
        // Inside an archive the parent is not a directory: the nearest one
        // that exists counts.
        let inside = |path: &Path| {
            let plain = !path.components().any(|c| c == Component::ParentDir);
            path.ancestors()
                .skip(1)
                .find(|a| a.is_dir())
                .filter(|_| plain)
                .and_then(|dir| fs::canonicalize(dir).ok())
                .is_some_and(|dir| dir.starts_with(&root) || dir.starts_with(self.far.path()))
        };
        match request {
            Request::Transfer(items) => items.iter().all(|i| inside(&i.from) && inside(&i.to)),
            Request::Trash(paths) | Request::Delete(paths) => paths.iter().all(|p| inside(p)),
            Request::Rename { from, to } => inside(from) && inside(to),
            Request::RenameMany(pairs) => pairs.iter().all(|(a, b)| inside(a) && inside(b)),
            Request::Link { items, .. } => items.iter().all(|(a, b)| inside(a) && inside(b)),
            // The parents may be missing: the nearest one that exists counts.
            Request::MakeDir { paths, .. } => paths.iter().all(|p| {
                let plain = !p.components().any(|c| c == Component::ParentDir);
                let there = p.ancestors().skip(1).find(|a| a.exists());
                plain
                    && there
                        .and_then(|a| fs::canonicalize(a).ok())
                        .is_some_and(|a| a.starts_with(&root))
            }),
            Request::Touch(paths) | Request::Chmod { paths, .. } => paths.iter().all(|p| inside(p)),
            Request::Into { files, dest, .. } => {
                files.iter().all(|(p, _)| inside(p)) && inside(dest)
            }
            // That they are gone is what is tested: the request decides.
            Request::Checked { request, .. } | Request::Confined { request, .. } => {
                self.is_inside(request)
            }
            // The trash of the test is its own.
            Request::EmptyTrash { near } => inside(&near.join("x")),
            // The steps come from operations that passed this same check; a
            // parent that is gone makes the engine refuse them.
            Request::Invert(journal) => journal.steps.iter().all(|step| match step {
                Step::Move { from, to, .. } => from.starts_with(&root) && to.starts_with(&root),
                Step::Create { path, .. }
                | Step::RemoveDir { path, .. }
                | Step::MakeDir { path, .. } => path.starts_with(&root),
            }),
        }
    }

    /// Until the job ends or asks something new.
    fn wait(&mut self, id: u64) -> Vec<Effect> {
        let mut effects = Vec::new();
        loop {
            let event = self
                .events
                .recv_timeout(Duration::from_secs(20))
                .expect("the job ends or asks");
            let over = match &event {
                Event::Done { id: done, .. } => *done == id,
                Event::Jobs(jobs) => jobs.iter().any(|j| j.id == id && self.asks(j)),
                Event::Synced { .. } => false,
            };
            effects.extend(self.state.message(Message::Job(event)));
            if over {
                return effects;
            }
        }
    }

    fn asks(&self, job: &JobView) -> bool {
        use ferruxe::ops::JobState;
        // Behind a paused one, a queued job would never end either.
        matches!(job.state, JobState::Paused | JobState::Queued)
            || (job.state == JobState::Waiting
                && job
                    .conflicts
                    .iter()
                    .any(|c| !self.answered.contains(&(job.id, c.id))))
    }

    /// Names in the directory of the test, in order.
    pub fn names(&self, dir: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.home.join(dir))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Names in the list on screen, in its order.
    pub fn names_shown(&self) -> Vec<String> {
        let pane = self.state.pane();
        (0..pane.len())
            .filter_map(|i| pane.entry(i))
            .map(|e| e.name.to_string_lossy().into_owned())
            .collect()
    }

    /// Names held by a register.
    pub fn register(&self, name: char) -> Vec<String> {
        self.state.registers.get(&name).map_or(Vec::new(), |held| {
            held.iter()
                .map(|h| h.name.to_string_lossy().into_owned())
                .collect()
        })
    }

    pub fn keys(&mut self, text: &str) -> &mut Self {
        for key in parse_keys(text).unwrap() {
            self.state.push_key(key);
            while let Some(effects) = self.state.step(true) {
                self.carry_out(effects);
            }
        }
        self
    }

    /// The clock goes on.
    pub fn advance(&mut self, by: Duration) -> &mut Self {
        self.now += by;
        let effects = self.state.tick(self.now);
        self.carry_out(effects);
        self
    }

    /// Saves the configuration.
    /// Another ferruxe goes on from here, as when `:claude` needs it.
    pub fn moves(&mut self) -> &mut Self {
        let text = serde_json::to_string(&self.state.pack()).unwrap();
        let loaded = loaded("", &self.home);
        let mut state = State::new(loaded, self.home.clone(), self.state.size);
        state.config = self.state.config.clone();
        state.users = Users::parse(b"nom05:x:1000:1000::/:/bin/sh", b"nom05:x:1000:");
        state.trash_dir.clone_from(&self.state.trash_dir);
        state.claude_dir.clone_from(&self.state.claude_dir);
        self.state = state;
        let luggage = serde_json::from_str(&text).unwrap();
        let effects = self.state.unpack(luggage, &self.home);
        self.carry_out(effects);
        self
    }

    pub fn configure(&mut self, text: &str) -> &mut Self {
        let loaded = loaded(text, &self.home);
        self.state.notice = None;
        let effects = self.state.message(Message::Config(Box::new(loaded)));
        self.carry_out(effects);
        self
    }

    pub fn timeout(&mut self) -> &mut Self {
        let effects = self.state.timeout();
        self.carry_out(effects);
        self
    }

    pub fn changed(&mut self, dir: &Path) {
        let effects = self.state.message(Message::DirChanged(dir.to_path_buf()));
        self.carry_out(effects);
    }

    /// What the watcher says of files with a new name.
    pub fn renamed(&mut self, pairs: Vec<(PathBuf, PathBuf)>) {
        let effects = self.state.message(Message::Renamed(pairs));
        self.carry_out(effects);
    }

    pub fn cursor(&self) -> String {
        self.state
            .pane()
            .current()
            .map(|e| e.name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The directory shown, from the home of the test.
    pub fn dir(&self) -> String {
        self.state.display_path(self.state.pane().dir())
    }

    pub fn notice(&self) -> String {
        self.state
            .notice
            .as_ref()
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    }

    pub fn asked(&self, question: &Question) -> String {
        self.state
            .catalog()
            .text(&self.state.question(question, 60))
    }

    pub fn terminal(&self, depth: Depth) -> Terminal<TestBackend> {
        let (width, height) = self.state.size;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let screen = Screen {
            depth,
            zone: jiff::tz::TimeZone::UTC,
        };
        terminal
            .draw(|frame| ui::draw(frame, &self.state, &screen))
            .unwrap();
        terminal
    }

    pub fn screen(&self) -> String {
        self.terminal(Depth::True).backend().to_string()
    }
}
