//! The event loop and everything that touches the system on its behalf.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::panic::{AssertUnwindSafe, UnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use crossterm::event::{self, Event, KeyEventKind};
use jiff::tz::TimeZone;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::tcgetwinsize;
use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGTSTP, SIGWINCH};
use signal_hook::low_level::{emulate_default_handler, pipe};

use crate::claude::note::{Conversation, Last, Note};
use crate::claude::open::{self as launch, Opened, Start, Talk, Wanted};
use crate::claude::pty::{Ending, Pty};
use crate::claude::server::Server;
use crate::claude::{News, Order, practice, say};
use crate::cli::{Options, absolute};
use crate::config::{self, Paths, state as saved};
use crate::confine::Refused;
use crate::core::{Effect, JobOrder, Message, Purpose, Run, Severity, State, Then};
use crate::find;
use crate::fs::{
    Change, Listing, Users, Watcher, archive, compare, directory_size, fs_info, gather_within,
    list_within, offered,
};
use crate::i18n::{Text, failure};
use crate::input::macros::Output;
use crate::multiplexer::travel::{self, Claude, Outcome};
use crate::multiplexer::{Around, Multiplexer, Spot, choose, is_fragile, side};
use crate::open;
use crate::open::editor::{Editors, exec};
use crate::ops::{Queue, Real, Trash, check_names, explain};
use crate::preview;
use crate::term::{self, Term};
use crate::ui::{Depth, Screen};

const HINTS_AFTER: Duration = Duration::from_millis(300);
/// How long keys wait for the directory they were typed for. Beyond this the
/// disk is slow and the interface must answer.
const PATIENCE: Duration = Duration::from_millis(250);

/// What a signal waits for the temporaries of cancelled copies to go.
const CLEAN_UP: Duration = Duration::from_secs(2);
/// What is kept of the output of a command.
const FRAME: Duration = Duration::from_micros(16_667);
/// What is taken at once of what Claude Code writes.
const BITE: usize = 64 * 1024;
const OUTPUT_LIMIT: u64 = 1024 * 1024;
/// Of a command that prints files: more than its list can have.
const LIST_LIMIT: u64 = 16 * 1024 * 1024;

/// Sends messages to the main loop and wakes it.
#[derive(Clone)]
struct Mailbox {
    messages: Sender<Message>,
    wake: Arc<UnixStream>,
}

impl Mailbox {
    fn send(&self, message: Message) {
        if self.messages.send(message).is_ok() {
            // A full pipe already wakes the loop.
            self.nudge();
        }
    }

    /// Makes the loop go round, without anything to say.
    fn nudge(&self) {
        let _ = (&*self.wake).write(&[0]);
    }

    fn spawn(&self, name: &str, work: impl FnOnce(&Mailbox) + Send + 'static) {
        self.try_spawn(name, work);
    }

    /// Says whether there is somebody to do it.
    fn try_spawn(
        &self,
        name: &str,
        work: impl FnOnce(&Mailbox) + Send + 'static,
    ) -> Option<JoinHandle<()>> {
        let mailbox = self.clone();
        let started = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || work(&mailbox));
        if let Err(e) = &started {
            let text = Text::new("app-no-thread").with("why", explain(e));
            self.send(Message::Notice(Severity::Error, text));
        }
        started.ok()
    }
}

/// Where Claude is attended, if it is. Its workers may be late: each one has
/// its turn, and one of before does not undo what was asked for later.
struct Desk {
    slot: Mutex<Option<(u64, Server)>>,
    /// Claude Code in terminals of ours, until the main loop takes them: the turn
    /// that each one was opened in, its number, and the terminal.
    begun: Mutex<Vec<(u64, u64, Pty)>>,
}

impl Desk {
    fn lock(&self) -> MutexGuard<'_, Option<(u64, Server)>> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The socket of the server of this turn, that may be there already.
    /// `None` if the turn is over.
    fn open(
        &self,
        ours: u64,
        turn: &AtomicU64,
        start: impl FnOnce() -> Result<Server, Text>,
    ) -> Option<Result<PathBuf, Text>> {
        let mut slot = self.lock();
        if turn.load(Ordering::Relaxed) != ours {
            return None;
        }
        if slot.as_ref().is_some_and(|(of, _)| *of != ours) {
            // Both would have the same name: that one goes first.
            *slot = None;
        }
        if slot.is_none() {
            match start() {
                Ok(server) => *slot = Some((ours, server)),
                Err(why) => return Some(Err(why)),
            }
        }
        slot.as_ref().map(|(_, server)| Ok(server.path().into()))
    }

    fn begun(&self) -> MutexGuard<'_, Vec<(u64, u64, Pty)>> {
        self.begun.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ends those of before a turn. Says whether there was one.
    fn close(&self, turn: u64) -> bool {
        let mut slot = self.lock();
        let is_old = slot.as_ref().is_some_and(|(of, _)| *of < turn);
        if is_old {
            *slot = None;
        }
        is_old
    }
}

/// Lets Claude connect.
fn listen(dir: PathBuf, mailbox: &Mailbox) -> Result<Server, Text> {
    let runtime = environment("XDG_RUNTIME_DIR").map(PathBuf::from);
    let runtime = runtime.filter(|dir| dir.is_absolute());
    let runtime = runtime.ok_or("claude-no-runtime")?;
    let reports = mailbox.clone();
    let report = move |news| reports.send(Message::Claude(news));
    Server::start(&runtime, dir, report)
        .map_err(|e| Text::new("claude-not-listening").with("why", explain(&e)))
}

type Stamp = Option<(SystemTime, u64)>;

/// Follows the configuration files, and reads them again when they change.
struct ConfigWatch {
    paths: Paths,
    dirs: Vec<PathBuf>,
    stamps: Arc<Mutex<Vec<Stamp>>>,
}

fn stamps(paths: &Paths, theme: &str) -> Vec<Stamp> {
    [
        paths.config.clone(),
        paths.themes_dir().join(format!("{theme}.toml")),
    ]
    .iter()
    .map(|p| {
        let meta = fs::metadata(p).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    })
    .collect()
}

impl ConfigWatch {
    fn new(paths: Paths, theme: &str) -> Self {
        let mut dirs = vec![paths.config_dir().to_path_buf(), paths.themes_dir()];
        // The configuration may be a link into a repository of dotfiles.
        if let Some(real) = fs::canonicalize(&paths.config)
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
        {
            dirs.push(real);
        }
        Self {
            stamps: Arc::new(Mutex::new(stamps(&paths, theme))),
            paths,
            dirs,
        }
    }

    fn check(&self, mailbox: &Mailbox, theme: String) {
        let paths = self.paths.clone();
        let known = self.stamps.clone();
        mailbox.spawn("config", move |mailbox| {
            let mut known = known.lock().unwrap_or_else(|e| e.into_inner());
            if *known == stamps(&paths, &theme) {
                return;
            }
            let loaded = config::load(&paths);
            *known = stamps(&paths, &loaded.config.theme);
            mailbox.send(Message::Config(Box::new(loaded)));
        });
    }
}

/// What opens a pane or a window fails before this, if it does.
const LAUNCH: Duration = Duration::from_secs(5);

struct App {
    state: State,
    term: Term,
    screen: Screen,
    mailbox: Mailbox,
    preview: preview::Worker,
    finder: find::Worker,
    queue: Queue,
    watcher: Watcher,
    config: ConfigWatch,
    choose_file: Option<PathBuf>,
    /// The options of the command line, for another like this one.
    options: Vec<OsString>,
    quit: Option<Quit>,
    /// What to leave written in the terminal.
    farewell: Option<Text>,
    /// Where copies of the files of archives and lists of names live.
    scratch: Scratch,
    /// In which multiplexer this is, and who is asking it for something.
    around: Arc<Around>,
    asking: Arc<Mutex<()>>,
    /// Where the nvim at the side listens, if there is a place for it.
    nvim: Option<PathBuf>,
    /// The comparison wanted; an older one stops.
    comparison: Arc<AtomicU64>,
    started: Instant,
    /// Where Claude connects, while it can.
    desk: Arc<Desk>,
    /// Goes up with each `:claude off`: whoever was about to listen does not.
    turn: Arc<AtomicU64>,
    /// The directory that the server says.
    told: PathBuf,
    /// Claude Code in its window, with the number of this one.
    window: Option<(u64, Pty)>,
    /// The conversation that it was opened with, and whether something may have
    /// been said.
    talk: Option<Talk>,
    spoken: bool,
    /// The one that it had when it ended, if Claude Code has told.
    last: Last,
    /// The conversation of another ferruxe, to go on with.
    resuming: Option<String>,
    /// How many there have been.
    windows: u64,
    /// What is being written to the state, and must be before the end.
    saving: Vec<JoinHandle<()>>,
    /// Those that are closing: ferruxe does not end before them.
    endings: Vec<Ending>,
}

/// A directory of our own in the temporary one, made when first needed and
/// removed at the end.
#[derive(Clone)]
struct Scratch {
    dir: PathBuf,
    next: Arc<AtomicU64>,
}

impl Scratch {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("ferruxe-{}-{nanos}", std::process::id());
        Self {
            dir: std::env::temp_dir().join(name),
            next: Arc::default(),
        }
    }

    /// A new empty directory that only its owner can enter.
    fn fresh(&self) -> io::Result<PathBuf> {
        let private = |path: &Path| fs::DirBuilder::new().mode(0o700).create(path);
        match private(&self.dir) {
            Ok(()) => {}
            // Made by us: the name cannot be guessed, but it is checked.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                let meta = fs::symlink_metadata(&self.dir)?;
                if !meta.is_dir() || meta.uid() != rustix::process::geteuid().as_raw() {
                    return Err(e);
                }
            }
            Err(e) => return Err(e),
        }
        let dir = self
            .dir
            .join(self.next.fetch_add(1, Ordering::Relaxed).to_string());
        private(&dir)?;
        Ok(dir)
    }

    fn remove(&self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A read-only copy of a file of an archive, with its name.
fn extract_copy(path: &Path, scratch: &Scratch) -> io::Result<PathBuf> {
    let missing = || io::Error::from(io::ErrorKind::NotFound);
    let (file, inner) = archive::split(path).ok_or_else(missing)?;
    let copy = scratch.fresh()?.join(path.file_name().ok_or_else(missing)?);
    let extracted = archive::extract(&file, &[(inner, copy.clone())], &mut |_| Ok(()))?;
    if let Some((_, why)) = extracted.errors.into_iter().next() {
        return Err(failure(why));
    }
    // A link would lead out of the copy.
    if !fs::symlink_metadata(&copy)?.is_file() {
        return Err(failure("not-regular"));
    }
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o400))?;
    Ok(copy)
}

/// Something about a file.
fn at(path: &Path, why: Text) -> Text {
    Text::new("error-at")
        .with("path", path.to_string_lossy())
        .with("why", why)
}

/// How a program ended badly.
pub(crate) fn ending(status: ExitStatus) -> Text {
    let number = |n: i32| u64::from(n.unsigned_abs());
    match status.signal() {
        Some(signal) => Text::new("exit-signal").with("n", number(signal)),
        None => Text::new("exit-code").with("n", number(status.code().unwrap_or(0))),
    }
}

#[derive(Debug, Clone, Copy)]
enum Quit {
    Save,
    Discard,
    Signal,
    /// It went on in a multiplexer: it has ended there, or nobody sees it.
    Moved,
}

/// The directory of the shell, through links if `$PWD` says so.
fn current_dir() -> io::Result<PathBuf> {
    let real = std::env::current_dir()?;
    let logical = std::env::var_os("PWD").map(PathBuf::from);
    Ok(logical
        .filter(|p| p.is_absolute() && fs::canonicalize(p).is_ok_and(|c| c == real))
        .unwrap_or(real))
}

pub fn run(options: Options) -> Result<u8, Text> {
    let cwd = current_dir().map_err(|e| Text::new("app-cwd").with("why", explain(&e)))?;
    let mut dirs = Vec::new();
    for dir in &options.dirs {
        let path = absolute(Path::new(dir), &cwd);
        let meta = fs::metadata(&path).map_err(|e| at(&path, explain(&e)))?;
        if !meta.is_dir() {
            return Err(at(&path, "error-not-dir".into()));
        }
        dirs.push(path);
    }
    let in_cwd = |p: &PathBuf| absolute(p, &cwd);
    let paths = Paths::from_env(options.config.as_ref().map(in_cwd));
    let loaded = config::load(&paths);
    if let Some(why) = loaded.refusal(&paths) {
        return Err(why);
    }
    // Another ferruxe has moved in here, with all that it had.
    let moved = options.arrived.as_deref().map(travel::arrive);
    let moved = moved.transpose()?;
    let session = if moved.is_some() {
        Ok(saved::State::default())
    } else {
        saved::load(&paths.state)
    };

    let io_error = |e: io::Error| Text::new("app-terminal").with("why", explain(&e));
    let tty = term::input().map_err(io_error)?;
    let (reader, wake) = UnixStream::pair().map_err(io_error)?;
    reader.set_nonblocking(true).map_err(io_error)?;
    wake.set_nonblocking(true).map_err(io_error)?;
    let terminate = Arc::new(AtomicBool::new(false));
    for signal in [SIGTERM, SIGHUP] {
        signal_hook::flag::register(signal, terminate.clone()).map_err(io_error)?;
    }
    for signal in [SIGTERM, SIGHUP, SIGWINCH] {
        pipe::register(signal, wake.try_clone().map_err(io_error)?).map_err(io_error)?;
    }
    // Caught and forgotten: they are for the program in the foreground.
    for signal in [SIGINT, SIGQUIT] {
        signal_hook::flag::register(signal, Arc::new(AtomicBool::new(false))).map_err(io_error)?;
    }

    let (sender, messages) = mpsc::channel();
    let mailbox = Mailbox {
        messages: sender,
        wake: Arc::new(wake),
    };
    let size = crossterm::terminal::size().map_err(io_error)?;
    let config_watch = ConfigWatch::new(paths.clone(), &loaded.config.theme);
    let mut state = State::new(loaded, paths.home.clone(), size);
    let (session, damaged) = match session {
        Ok(session) => (session, None),
        Err(e) => (saved::State::default(), Some(e)),
    };
    state.choosing = options.choose_file.is_some();
    let trash = Trash::from_env(&paths.home);
    state.trash_dir = trash.home().to_path_buf();
    state.claude_dir = paths.claude_dir();
    let (effects, mut home, claude) = match moved {
        Some((home, luggage, claude)) => (state.unpack(luggage, &cwd), Some(home), claude),
        None => (state.start(&dirs, &session, &cwd), None, None),
    };

    term::install_panic_hook();
    // Read once: the thread that draws pictures keeps it.
    let picker = preview::picker(
        state.config.images,
        |name| std::env::var(name).ok(),
        term::cell_size(),
    );
    let previews = mailbox.clone();
    let finds = mailbox.clone();
    let changes = mailbox.clone();
    let jobs = mailbox.clone();
    let mut app = App {
        state,
        term: Term::new().map_err(io_error)?,
        screen: Screen {
            depth: Depth::from_env(),
            zone: TimeZone::system(),
        },
        preview: preview::Worker::start(picker, move |p| previews.send(Message::Previewed(p))),
        finder: find::Worker::start(move |found| finds.send(Message::Found(found))),
        queue: Queue::start(Arc::new(Real), trash, move |event| {
            jobs.send(Message::Job(event));
        }),
        watcher: Watcher::start(move |change| {
            changes.send(match change {
                Change::Renamed(pairs) => Message::Renamed(pairs),
                Change::Dir(dir) => Message::DirChanged(dir),
            });
        }),
        config: config_watch,
        mailbox,
        choose_file: options.choose_file.as_ref().map(in_cwd),
        options: options.to_go_on(&cwd),
        quit: None,
        farewell: None,
        scratch: Scratch::new(),
        around: Arc::default(),
        asking: Arc::default(),
        nvim: side::socket(&paths.state),
        comparison: Arc::default(),
        started: Instant::now(),
        desk: Arc::new(Desk {
            slot: Mutex::default(),
            begun: Mutex::default(),
        }),
        turn: Arc::default(),
        told: PathBuf::new(),
        window: None,
        talk: None,
        spoken: false,
        last: Last::default(),
        resuming: None,
        windows: 0,
        saving: Vec::new(),
        endings: Vec::new(),
    };
    app.mailbox.spawn("users", |mailbox| {
        mailbox.send(Message::Users(Users::load()));
    });
    if let Some(e) = damaged {
        let text = Text::new("app-state-damaged").with("why", explain(&e));
        app.mailbox.send(Message::Notice(Severity::Error, text));
    }
    app.execute(effects);
    if let Some(claude) = claude {
        app.go_on_with_claude(&claude);
    }
    if let Some(home) = &mut home {
        home.settle();
        let way = travel::way_back(home.one, &home.session);
        let text = Text::new("multiplexer-arrived").with("name", home.one.name());
        // Claude may have something to say too.
        app.state.insist(Severity::Info, &text.with("command", way));
    }
    let quit = app
        .main_loop(&tty, &reader, &messages, &terminate)
        .map_err(io_error)?;

    let turn = app.turn.fetch_add(1, Ordering::Relaxed) + 1;
    // Whoever was about to open one sees the turn, or has left it here.
    let begun = std::mem::take(&mut *app.desk.begun());
    let begun = begun.into_iter().map(|(.., pty)| pty.close());
    app.endings.extend(begun);
    app.close_window();
    app.desk.close(turn);
    if let Some(socket) = &app.nvim {
        side::forget(socket);
    }
    let App {
        state,
        term,
        queue,
        scratch,
        saving,
        endings,
        farewell,
        ..
    } = app;
    drop(term);
    for one in saving {
        let _ = one.join();
    }
    queue.stop(CLEAN_UP);
    for ending in endings {
        ending.wait();
    }
    scratch.remove();
    if matches!(quit, Quit::Moved) {
        if let Some(text) = farewell {
            // The terminal may be gone.
            let _ = writeln!(io::stderr(), "{}", state.catalog().text(&text));
        }
        // The rest is with the other.
        return Ok(0);
    }
    for dir in state.practice_dirs() {
        if !practice::remove(dir) {
            let text = Text::new("claude-practice-kept").with("path", state.display_path(dir));
            // There may be nobody to read it.
            let _ = writeln!(io::stderr(), "ferruxe: {}", state.catalog().text(&text));
        }
    }
    // Whoever waited for it below may have gone, and its file with it.
    let is_waited = |file: &PathBuf| home.is_none() || file.exists();
    if let Some(file) = options.cwd_file.as_ref().map(in_cwd).filter(is_waited) {
        fs::write(&file, state.last_dir().as_os_str().as_bytes())
            .map_err(|e| at(&file, explain(&e)))?;
    }
    if matches!(quit, Quit::Save) {
        saved::save(&paths.state, &state.snapshot())
            .map_err(|e| Text::new("app-state-unsaved").with("why", explain(&e)))?;
    }
    Ok(match quit {
        Quit::Signal => 128 + SIGTERM as u8,
        Quit::Save | Quit::Discard | Quit::Moved => 0,
    })
}

impl App {
    fn main_loop(
        &mut self,
        tty: &impl std::os::fd::AsFd,
        reader: &UnixStream,
        messages: &Receiver<Message>,
        terminate: &AtomicBool,
    ) -> io::Result<Quit> {
        let mut last_key = Instant::now();
        // Patience runs from what the keys wait for, not from the keys: long
        // after the start of a copy there is none left.
        let mut busy_since: Option<Instant> = None;
        let mut dirty = true;
        // Claude Code has written, and there is more to take.
        let (mut stale, mut more) = (false, false);
        let mut drawn = Instant::now();
        let mut sign = None;
        loop {
            // Hidden, what it writes is seen only in this.
            dirty |= sign != self.state.sign();
            if dirty || (stale && drawn.elapsed() >= FRAME) {
                self.term.draw(&self.state, &self.screen)?;
                drawn = Instant::now();
                (dirty, stale) = (false, false);
                sign = self.state.sign();
            }

            let timeoutlen = Duration::from_millis(self.state.config.timeoutlen);
            let deadlines = [
                self.state
                    .parser
                    .is_ambiguous()
                    .then_some(last_key + timeoutlen),
                (self.state.parser.wants_hints() && !self.state.show_hints)
                    .then_some(last_key + HINTS_AFTER),
                busy_since
                    .filter(|_| self.state.is_waiting())
                    .map(|t| t + PATIENCE),
                self.state.deadline().map(|t| self.started + t),
                stale.then_some(drawn + FRAME),
                more.then_some(drawn),
            ];
            let timeout = deadlines
                .iter()
                .flatten()
                .min()
                .map(|at| at.saturating_duration_since(Instant::now()));
            let mut fds = [
                PollFd::new(tty, PollFlags::IN),
                PollFd::new(reader, PollFlags::IN),
            ];
            let spec = timeout.map(|t| Timespec {
                tv_sec: t.as_secs() as i64,
                tv_nsec: i64::from(t.subsec_nanos()),
            });
            match poll(&mut fds, spec.as_ref()) {
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
            let lost = fds[0]
                .revents()
                .intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL);
            if terminate.load(Ordering::Relaxed) || lost {
                return Ok(Quit::Signal);
            }
            let mut drain = [0; 256];
            while matches!((&*reader).read(&mut drain), Ok(n) if n > 0) {}

            let effects = self.state.tick(self.started.elapsed());
            self.execute(effects);
            // The event of a change of size gets lost if another comes right
            // after it, as when a multiplexer opens.
            let size = tcgetwinsize(tty).map(|size| (size.ws_col, size.ws_row));
            if let Ok(size @ (1.., 1..)) = size
                && size != self.state.size
            {
                let effects = self.state.resize(size);
                self.execute(effects);
                dirty = true;
            }
            while event::poll(Duration::ZERO)? {
                match event::read()? {
                    Event::Key(key) if key.kind != KeyEventKind::Release => {
                        self.state.push_event(key);
                        last_key = Instant::now();
                    }
                    Event::Paste(text) => self.state.push_paste(text),
                    _ => {}
                }
            }
            for message in messages.try_iter() {
                if let Message::DirChanged(dir) = &message
                    && self.config.dirs.contains(dir)
                {
                    let theme = self.state.config.theme.clone();
                    self.config.check(&self.mailbox, theme);
                }
                if let Message::Claude(News::Opened(Ok(Opened::Here(id)))) = &message
                    && !self.take_window(*id)
                {
                    continue;
                }
                // Claude may ask often, and looking changes nothing here.
                let only_looks = matches!(
                    &message,
                    Message::Claude(News::Asked { tool, .. })
                        if matches!(tool.as_str(), "state" | "wait" | "manual")
                );
                let effects = self.state.message(message);
                self.execute(effects);
                dirty |= !only_looks;
            }
            if let Some((id, pty)) = &self.window {
                // Not all at once: the keys go in between.
                let batch = pty.take(BITE);
                let id = *id;
                more = batch.more;
                if !batch.bytes.is_empty() {
                    let bytes = batch.bytes;
                    let effects = self
                        .state
                        .message(Message::Claude(News::Output { id, bytes }));
                    self.execute(effects);
                    stale |= self.state.window.as_ref().is_some_and(|w| w.visible);
                }
                if let Some(status) = batch.ended {
                    self.window_ended(id, status.success());
                    dirty = true;
                }
            }

            loop {
                let look = self.state.look_of_window();
                let patient = busy_since.is_none_or(|t| t.elapsed() < PATIENCE);
                let Some(effects) = self.state.step(patient) else {
                    break;
                };
                self.execute(effects);
                busy_since = self.state.is_busy().then(Instant::now);
                // What is typed to Claude Code is drawn when it writes it.
                dirty |= look.is_none() || look != self.state.look_of_window();
                if let Some(quit) = self.quit {
                    return Ok(quit);
                }
            }
            busy_since = match busy_since {
                since @ Some(_) if self.state.is_busy() => since,
                _ => self.state.is_busy().then(Instant::now),
            };

            let idle = last_key.elapsed();
            if self.state.parser.is_ambiguous() && idle >= timeoutlen {
                let effects = self.state.timeout();
                self.execute(effects);
                dirty = true;
            }
            if self.state.parser.wants_hints() && !self.state.show_hints && idle >= HINTS_AFTER {
                self.state.show_hints = true;
                dirty = true;
            }
            if let Some(quit) = self.quit {
                return Ok(quit);
            }
            let dir = self.state.pane().dir();
            if self.told != dir && self.with_server(|server| server.set_dir(dir)) {
                self.told = dir.to_path_buf();
            }
        }
    }

    /// Says whether there was somebody to tell. A server that is starting or
    /// going away has no client to wait for anything.
    fn with_server(&self, tell: impl FnOnce(&Server)) -> bool {
        let slot = match self.desk.slot.try_lock() {
            Ok(slot) => slot,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return false,
        };
        slot.as_ref().map(|(_, server)| tell(server)).is_some()
    }

    /// Lends the terminal. Nobody answers Claude meanwhile but its server.
    fn lend<T>(&mut self, run: impl FnOnce() -> T) -> io::Result<T> {
        self.with_server(|server| server.set_away(true));
        let result = self.term.lend(run);
        self.with_server(|server| server.set_away(false));
        result
    }

    fn claude(&mut self, order: Order) {
        match order {
            Order::Reply { call, reply } => {
                self.with_server(|server| server.reply(&call, reply));
            }
            Order::Type(bytes) => {
                self.spoken |= bytes.contains(&b'\r');
                if let Some((_, pty)) = &self.window {
                    pty.send(bytes);
                }
            }
            Order::Resize(size) => {
                if let Some((_, pty)) = &self.window {
                    pty.resize(size);
                }
            }
            Order::Start(start) => self.start_claude(start),
            Order::Stop => {
                let turn = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
                let desk = self.desk.clone();
                self.close_window();
                self.mailbox.spawn("claude", move |mailbox| {
                    let text = if desk.close(turn) {
                        "claude-off"
                    } else {
                        "claude-not-on"
                    };
                    mailbox.send(Message::Notice(Severity::Info, text.into()));
                });
            }
            Order::Agree => self.save_at_once(saved::agree),
            Order::Remember(pick) => self.save_at_once(move |file| saved::remember(file, pick)),
            Order::Run(errand) => {
                let id = errand.id;
                // Somebody waits for an answer, whatever happens.
                let failed = move || {
                    let outcome = Err(say::FAILED.into());
                    Message::Claude(News::Done { id, outcome })
                };
                let started = self.mailbox.try_spawn("claude", move |mailbox| {
                    let news = catch_unwind(AssertUnwindSafe(|| errand.run()));
                    mailbox.send(news.map_or_else(|_| failed(), Message::Claude));
                });
                if started.is_none() {
                    self.mailbox.send(failed());
                }
            }
        }
    }

    /// Saves something that does not wait for the end of the session.
    fn save_at_once(&mut self, save: impl FnOnce(&Path) -> io::Result<()> + Send + 'static) {
        let file = self.config.paths.state.clone();
        let saving = self.mailbox.try_spawn("state", move |mailbox| {
            if let Err(e) = save(&file) {
                let text = Text::new("app-state-unsaved").with("why", explain(&e));
                mailbox.send(Message::Notice(Severity::Error, text));
            }
        });
        self.saving.extend(saving);
    }

    /// Another ferruxe goes on with all this in a multiplexer, and this one
    /// waits below. If it cannot be, nothing has been lost.
    fn move_into(&mut self, one: Multiplexer) {
        let luggage = self.state.pack();
        let mut claude = match &self.state.window {
            Some(window) if !window.ended => Some(Claude::AtTheSide {
                conversation: self.known_talk(),
                visible: window.visible,
            }),
            _ => self.with_server(|_| ()).then_some(Claude::Listening),
        };
        let turn = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
        let desk = self.desk.clone();
        self.close_window();
        let endings = std::mem::take(&mut self.endings);
        let options = &self.options;
        let state = &self.config.paths.state;
        let last = &self.last;
        let moved = self.term.hand_over(|| {
            // The other will listen instead, and what was said is to be whole.
            desk.close(turn);
            for ending in endings {
                ending.wait();
            }
            if let Some(Claude::AtTheSide { conversation, .. }) = &mut claude
                && let Some(last) = last.get()
            {
                *conversation = match last {
                    Conversation::Kept(id) => Some(id.clone()),
                    Conversation::Unspoken => None,
                };
            }
            travel::run(one, state, luggage, claude.clone(), options)
        });
        let why = match moved {
            Ok(Ok(outcome)) => {
                if let Outcome::Open(way) = outcome {
                    let text = Text::new("multiplexer-left").with("name", one.name());
                    self.farewell = Some(text.with("command", way));
                }
                self.quit = Some(Quit::Moved);
                return;
            }
            Ok(Err(why)) => why,
            Err(e) => Text::new("app-terminal").with("why", explain(&e)),
        };
        if let Some(claude) = claude {
            self.go_on_with_claude(&claude);
        }
        self.notice(Severity::Error, why);
    }

    /// The window that somebody has opened, unless `:claude off` came first.
    fn take_window(&mut self, id: u64) -> bool {
        let mut begun = self.desk.begun();
        let Some(at) = begun.iter().position(|(_, of, _)| *of == id) else {
            return false;
        };
        let (turn, _, pty) = begun.swap_remove(at);
        drop(begun);
        let is_wanted = turn == self.turn.load(Ordering::Relaxed);
        if is_wanted && self.window.is_none() {
            self.window = Some((id, pty));
        } else {
            self.endings.push(pty.close());
        }
        is_wanted
    }

    fn close_window(&mut self) {
        if let Some((_, pty)) = self.window.take() {
            self.endings.push(pty.close());
        }
    }

    /// Claude Code has ended on its own: nobody else is to connect.
    fn window_ended(&mut self, id: u64, well: bool) {
        self.close_window();
        let turn = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
        let desk = self.desk.clone();
        self.mailbox.spawn("claude", move |_| {
            desk.close(turn);
        });
        let news = News::Ended { id, well };
        let effects = self.state.message(Message::Claude(news));
        self.execute(effects);
    }

    fn go_on_with_claude(&mut self, claude: &Claude) {
        if let Claude::AtTheSide { conversation, .. } = claude {
            self.resuming.clone_from(conversation);
        }
        let effects = self.state.go_on_with_claude(claude);
        self.execute(effects);
    }

    /// The conversation that is about to open.
    fn next_talk(&mut self, start: Start) -> Option<Talk> {
        if start == Start::Listen {
            return None;
        }
        // Without a number it opens too, but it cannot move.
        let talk = self.resuming.take().map(Talk::Resume);
        let talk = talk.or_else(|| Talk::new().ok());
        self.talk.clone_from(&talk);
        self.spoken = start == Start::Course;
        talk
    }

    /// The conversation to go on with, for when Claude Code does not tell. It
    /// only keeps those where something has been said, and what is typed before
    /// it connects is for its welcome and its questions.
    fn known_talk(&self) -> Option<String> {
        let is_kept = |talk: &&Talk| match talk {
            Talk::New(_) => self.spoken && self.state.has_claude(),
            Talk::Resume(_) => true,
        };
        let talk = self.talk.as_ref().filter(is_kept);
        talk.map(|talk| talk.id().to_owned())
    }

    fn start_claude(&mut self, start: Start) {
        let base = self.config.paths.claude_dir();
        self.windows += 1;
        let id = self.windows;
        let size = self.state.room_for_window();
        let true_color = self.screen.depth == Depth::True;
        let open = self.state.config.claude_open.clone();
        let wanted = Wanted {
            talk: self.next_talk(start),
            ..self.state.wanted(start)
        };
        self.last = Last::default();
        let last = self.last.clone();
        let dir = self.state.pane().dir().to_path_buf();
        let (desk, turn) = (self.desk.clone(), self.turn.clone());
        let ours = turn.load(Ordering::Relaxed);
        let started = self.mailbox.try_spawn("claude", move |mailbox| {
            let say = |opened| mailbox.send(Message::Claude(News::Opened(opened)));
            // Looked for first: without it there is nothing to listen for.
            let claude = open::find_program("claude", &open::search_path());
            if claude.is_none() && start != Start::Listen {
                return say(Err("claude-missing".into()));
            }
            let socket = match desk.open(ours, &turn, || listen(dir, mailbox)) {
                Some(Ok(socket)) => socket,
                Some(Err(why)) => return say(Err(why)),
                // Somebody typed `:claude off` meanwhile.
                None => return,
            };
            let Some(claude) = claude.filter(|_| start != Start::Listen) else {
                return say(Ok(Opened::Listening));
            };
            let Some(open) = open else {
                let note = Note::new(&socket, id, last);
                let file = note.file();
                let command =
                    launch::for_window(&base, &wanted, &claude, &socket, file, true_color);
                let command = match command {
                    Ok(command) => command,
                    Err(why) => return say(Err(why)),
                };
                // Held until it is there: whoever ends the turn either finds it
                // or comes first.
                let mut begun = desk.begun();
                if turn.load(Ordering::Relaxed) != ours {
                    return;
                }
                let wake = mailbox.clone();
                // Whoever wakes us goes once Claude Code has ended, and the
                // note with it.
                let wake = move || {
                    let _ = &note;
                    wake.nudge();
                };
                match Pty::start(command, size, wake) {
                    Ok(pty) => begun.push((ours, id, pty)),
                    Err(e) => {
                        let text = Text::new("claude-not-started");
                        return say(Err(text.with("why", explain(&e))));
                    }
                }
                drop(begun);
                return say(Ok(Opened::Here(id)));
            };
            let command = launch::prepare(&base, &open, &wanted, &claude, &socket);
            let mut command = match command {
                Ok(command) => command,
                Err(why) => return say(Err(why)),
            };
            let failed = |why: Text| {
                let text = Text::new("claude-not-opened");
                Err(text.with("name", "[claude] open").with("why", why))
            };
            let begun = Instant::now();
            let mut child = match command.spawn() {
                Ok(child) => child,
                Err(e) => return say(failed(explain(&e))),
            };
            say(Ok(Opened::Launched));
            // A terminal lasts as long as Claude Code: how it ends then is of
            // no interest.
            if let Ok(status) = child.wait()
                && !status.success()
                && begun.elapsed() < LAUNCH
            {
                say(failed(ending(status)));
            }
        });
        if started.is_none() {
            self.state.not_opening();
        }
    }

    fn notice(&mut self, severity: Severity, text: impl Into<Text>) {
        self.state.notify(severity, &text.into());
    }

    fn execute(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            self.execute_one(effect);
        }
    }

    /// Reads what a pane or a completion waits for.
    fn read(
        &self,
        id: u64,
        work: impl FnOnce() -> Result<Listing, Refused> + UnwindSafe + Send + 'static,
    ) {
        self.mailbox.spawn("list", move |mailbox| {
            let result = catch_unwind(work)
                .unwrap_or_else(|_| Err(Refused::Failed("error-internal".into())))
                .map(Arc::new);
            mailbox.send(Message::Listed { id, result });
        });
    }

    fn execute_one(&mut self, effect: Effect) {
        match effect {
            Effect::List {
                id,
                dir,
                sort,
                limit,
            } => self.read(id, move || list_within(&dir, sort, limit.as_ref())),
            Effect::Offer { id, dir, limit } => {
                self.read(id, move || offered(&dir, limit.as_ref()));
            }
            Effect::FindStrays { limit, dirs } => self.mailbox.spawn("strays", move |mailbox| {
                let dirs = limit.strays(dirs);
                mailbox.send(Message::Strays { limit, dirs });
            }),
            Effect::Admit {
                id,
                limit,
                paths,
                then,
            } => self.mailbox.spawn("admit", move |mailbox| {
                let wrong = limit.objects_to(&paths);
                mailbox.send(Message::Admitted {
                    id,
                    limit,
                    paths,
                    then,
                    wrong,
                });
            }),
            Effect::Gather {
                id,
                origin,
                members,
                sort,
                limit,
            } => self.read(id, move || {
                gather_within(&origin, &members, sort, limit.as_ref())
            }),
            Effect::CheckNames { id, pairs } => self.mailbox.spawn("names", move |mailbox| {
                let wrong = check_names(&pairs);
                mailbox.send(Message::NamesChecked { id, wrong });
            }),
            Effect::FsInfo(dir) => self.mailbox.spawn("fsinfo", move |mailbox| {
                if let Some(info) = fs_info(&dir) {
                    mailbox.send(Message::FsInfo { dir, info });
                }
            }),
            Effect::DirSize(dir) => self.mailbox.spawn("size", move |mailbox| {
                let result = directory_size(&dir).map_err(|e| explain(&e));
                mailbox.send(Message::DirSize { dir, result });
            }),
            Effect::Preview(request) => self.preview.request(request),
            Effect::CancelPreview => self.preview.cancel(),
            Effect::Find(query) => self.finder.ask(query),
            Effect::FindStop => self.finder.stop(),
            Effect::Watch(mut dirs) => {
                dirs.extend(self.config.dirs.iter().cloned());
                self.watcher.watch(dirs);
            }
            Effect::Open(path) => {
                if let Some(file) = &self.choose_file {
                    match fs::write(file, path.as_os_str().as_bytes()) {
                        Ok(()) => self.quit = Some(Quit::Save),
                        Err(e) => {
                            let text = at(file, explain(&e));
                            self.notice(Severity::Error, text);
                        }
                    }
                } else {
                    self.ask_programs(path, Purpose::Open);
                }
            }
            Effect::Programs { path, purpose } => self.ask_programs(path, purpose),
            Effect::Edit(path) => self.edit(&path),
            Effect::EditNames { id, text } => self.edit_names(id, text),
            Effect::Extract { path, then } => self.extract(path, then),
            Effect::CompareDirs {
                id,
                left,
                right,
                hidden,
            } => self.compare(id, left, right, hidden),
            Effect::CancelCompare => {
                self.comparison.store(0, Ordering::Relaxed);
            }
            Effect::Page(path) => {
                let pager = environment("PAGER").unwrap_or_else(|| "less".into());
                self.with_files(exec(&pager), &[path]);
            }
            Effect::EditAll(paths) => self.edit_all(&paths),
            Effect::Run(run) => self.run_command(run),
            Effect::ReloadConfig => {
                let paths = self.config.paths.clone();
                self.mailbox.spawn("config", move |mailbox| {
                    mailbox.send(Message::Config(Box::new(config::load(&paths))));
                });
            }
            Effect::Shell(dir) => {
                let mut command = Command::new(shell());
                command.current_dir(&dir).env("PWD", &dir);
                self.foreground(command, false);
            }
            Effect::Terminal { .. } | Effect::Beside { .. } => self.beside(effect),
            Effect::IsFragile { moving } => {
                let ssh = environment("SSH_CONNECTION");
                let around = self.around.clone();
                self.mailbox.spawn("multiplexer", move |mailbox| {
                    if is_fragile(ssh.as_deref(), || around.find(), &open::search_path()) {
                        mailbox.send(Message::Fragile { moving });
                    }
                });
            }
            Effect::FindMultiplexer(wanted) => {
                let around = self.around.clone();
                self.mailbox.spawn("multiplexer", move |mailbox| {
                    let found = choose(wanted, around.find(), &open::search_path());
                    mailbox.send(Message::FoundMultiplexer(found));
                });
            }
            Effect::Move(one) => self.move_into(one),
            Effect::EditConfig => {
                let path = self.config.paths.config.clone();
                if let Err(e) = fs::create_dir_all(self.config.paths.config_dir()) {
                    return self.notice(Severity::Error, explain(&e));
                }
                self.edit(&path);
                let theme = self.state.config.theme.clone();
                self.config.check(&self.mailbox, theme);
            }
            Effect::Suspend => {
                let result = self.lend(|| emulate_default_handler(SIGTSTP));
                self.resume(result);
            }
            Effect::Submit { id, title, request } => self.queue.submit(id, title, request),
            Effect::Job(order) => match order {
                JobOrder::TogglePause(id) => self.queue.toggle_pause(id),
                JobOrder::Cancel(id) => self.queue.cancel(id),
                JobOrder::Shift { id, up } => self.queue.shift(id, up),
                JobOrder::Answer(id, answer) => self.queue.answer(id, answer),
                JobOrder::Dismiss(id) => self.queue.dismiss(id),
            },
            Effect::Compare(old, new) => {
                let pager = environment("PAGER").unwrap_or_else(|| "less".into());
                let mut script = OsString::from("diff -ru -- \"$1\" \"$2\" 2>&1 | ");
                script.push(pager);
                let mut command = Command::new("/bin/sh");
                command
                    .arg("-c")
                    .arg(script)
                    .arg("ferruxe")
                    .arg(old)
                    .arg(new);
                self.foreground(command, false);
            }
            Effect::Clipboard(text) => self.clipboard(text),
            Effect::Claude(order) => self.claude(order),
            Effect::Quit { save } => {
                self.quit = Some(if save { Quit::Save } else { Quit::Discard });
            }
        }
    }

    /// Through the terminal, which works over SSH, and through the program of
    /// the desktop, for terminals that ignore it.
    fn clipboard(&mut self, text: Vec<u8>) {
        if let Err(e) = term::copy(&text) {
            return self.notice(
                Severity::Error,
                Text::new("app-clipboard").with("why", explain(&e)),
            );
        }
        let mut programs: Vec<(&str, &[&str])> = Vec::new();
        if environment("WAYLAND_DISPLAY").is_some() {
            programs.push(("wl-copy", &[]));
        }
        if environment("DISPLAY").is_some() {
            programs.push(("xclip", &["-selection", "clipboard"]));
            programs.push(("xsel", &["--clipboard", "--input"]));
        }
        self.mailbox.spawn("clipboard", move |_| {
            for (program, args) in programs {
                let child = Command::new(program)
                    .args(args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .process_group(0)
                    .spawn();
                let Ok(mut child) = child else { continue };
                let written = child
                    .stdin
                    .take()
                    .is_some_and(|mut i| i.write_all(&text).is_ok());
                if child.wait().is_ok_and(|s| s.success()) && written {
                    return;
                }
            }
        });
    }

    /// Looking at the file and for the programs may be slow.
    fn ask_programs(&mut self, path: PathBuf, purpose: Purpose) {
        let rules = self.state.config.open.clone();
        self.mailbox.spawn("programs", move |mailbox| {
            let choices = open::choices(&path, &rules, &open::search_path());
            mailbox.send(Message::Resolved {
                path,
                purpose,
                choices,
            });
        });
    }

    fn edit(&mut self, path: &Path) {
        self.edit_all(&[path.to_path_buf()]);
    }

    fn edit_all(&mut self, paths: &[PathBuf]) {
        self.with_files(self.editors().script(), paths);
    }

    fn editors(&self) -> Editors {
        let config = &self.state.config;
        let other = config.editor.clone().map(OsString::from);
        Editors {
            nvim: config.nvim.clone().map(OsString::from),
            other: other
                .or_else(|| environment("VISUAL"))
                .or_else(|| environment("EDITOR"))
                .unwrap_or_else(|| "vi".into()),
        }
    }

    /// Writes the names to a file, waits for the editor and reads them back.
    /// The terminal is the editor's meanwhile.
    fn edit_names(&mut self, id: u64, text: Vec<u8>) {
        let file = self.scratch.fresh().and_then(|dir| {
            let file = dir.join("names");
            fs::write(&file, text)?;
            Ok(file)
        });
        let file = match file {
            Ok(file) => file,
            Err(e) => {
                return self.notice(
                    Severity::Error,
                    Text::new("app-names").with("why", explain(&e)),
                );
            }
        };
        let script = self.editors().script();
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(script).arg("ferruxe").arg(&file);
        let result = self.lend(|| command.status());
        let status = self.resume(result);
        let text = status
            .filter(ExitStatus::success)
            .and_then(|_| fs::read(&file).ok());
        let effects = self.state.message(Message::Edited { id, text });
        self.execute(effects);
    }

    fn extract(&mut self, path: PathBuf, then: Then) {
        let scratch = self.scratch.clone();
        self.mailbox.spawn("extract", move |mailbox| {
            let copy = extract_copy(&path, &scratch).map_err(|e| explain(&e));
            mailbox.send(Message::Extracted { copy, then });
        });
    }

    fn compare(&mut self, id: u64, left: PathBuf, right: PathBuf, hidden: bool) {
        self.comparison.store(id, Ordering::Relaxed);
        let wanted = self.comparison.clone();
        self.mailbox.spawn("compare", move |mailbox| {
            let cancelled = || wanted.load(Ordering::Relaxed) != id;
            let result = match compare::compare(&left, &right, hidden, &cancelled) {
                Ok(Some(found)) => Ok(found),
                Ok(None) => return,
                Err(e) => Err(explain(&e)),
            };
            mailbox.send(Message::Compared { id, result });
        });
    }

    /// `program` may carry arguments, as `$EDITOR` does, so a shell splits
    /// it. The path travels apart and is never read by that shell; being
    /// absolute, it cannot pass for an option either.
    fn with_files(&mut self, script: OsString, paths: &[PathBuf]) {
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(script).arg("ferruxe").args(paths);
        if let Some(dir) = paths
            .first()
            .and_then(|p| p.parent())
            .filter(|d| d.is_dir())
        {
            command.current_dir(dir).env("PWD", dir);
        }
        self.foreground(command, true);
    }

    /// A command of the command line, with its names in variables.
    fn run_command(&mut self, run: Run) {
        let title = crate::text::sanitize(&run.script.to_string_lossy()).into_owned();
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(&run.script)
            .envs(run.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&run.dir)
            .env("PWD", &run.dir);
        match run.output {
            Output::Menu | Output::Files => self.capture(command, title, run),
            Output::Show if !run.background => {
                let pause = run.pause;
                let prompt = self.state.catalog().get("press-a-key");
                let result = self.lend(|| -> io::Result<ExitStatus> {
                    let status = command.status()?;
                    // What a failed command said must not vanish either.
                    if pause || !status.success() {
                        term::wait_for_key(&prompt)?;
                    }
                    Ok(status)
                });
                if let Some(status) = self.resume(result).filter(|s| !s.success()) {
                    let text = Text::new("app-command-ended").with("status", ending(status));
                    self.notice(Severity::Warning, text);
                }
            }
            Output::Show | Output::Ignore => {
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .process_group(0);
                self.mailbox.spawn("command", move |mailbox| {
                    let text = match command.status() {
                        Ok(status) if status.success() => return,
                        Ok(status) => Text::new("app-named-ended")
                            .with("title", title)
                            .with("status", ending(status)),
                        Err(e) => explain(&e),
                    };
                    mailbox.send(Message::Notice(Severity::Warning, text));
                });
            }
        }
    }

    /// Runs it apart and keeps what it prints, up to a limit.
    fn capture(&mut self, mut command: Command, title: String, run: Run) {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        self.mailbox.spawn("output", move |mailbox| {
            let output = command.spawn().and_then(|mut child| {
                let mut bytes = Vec::new();
                let limit = match run.output {
                    Output::Files => LIST_LIMIT,
                    _ => OUTPUT_LIMIT,
                };
                if let Some(out) = child.stdout.take() {
                    out.take(limit).read_to_end(&mut bytes)?;
                }
                let cut = bytes.len() as u64 == limit;
                // Past the limit the pipe is closed, which ends the program.
                child.wait()?;
                Ok((bytes, cut))
            });
            mailbox.send(match output {
                Ok((bytes, cut)) => {
                    let mut lines: Vec<Vec<u8>> =
                        bytes.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();
                    // The last one ends the output, or is only a part.
                    let partial = cut && run.output == Output::Files;
                    if partial || lines.last().is_some_and(Vec::is_empty) {
                        lines.pop();
                    }
                    Message::Output {
                        title,
                        dir: run.dir,
                        output: run.output,
                        lines,
                        cut,
                    }
                }
                Err(e) => Message::Notice(Severity::Error, explain(&e)),
            });
        });
    }

    fn foreground(&mut self, mut command: Command, report: bool) {
        let result = self.lend(|| command.status());
        let status = self.resume(result);
        if let Some(status) = status.filter(|s| report && !s.success()) {
            self.notice(
                Severity::Warning,
                Text::new("app-program-ended").with("status", ending(status)),
            );
        }
    }

    /// Back from lending the terminal: its size and the files may be others.
    fn resume<T>(&mut self, result: io::Result<io::Result<T>>) -> Option<T> {
        // The clock stopped meanwhile.
        let effects = self.state.tick(self.started.elapsed());
        self.execute(effects);
        if let Ok(size) = crossterm::terminal::size() {
            let effects = self.state.resize(size);
            self.execute(effects);
        }
        let effects = self.state.returned();
        self.execute(effects);
        match result {
            Ok(Ok(value)) => Some(value),
            Ok(Err(e)) => {
                self.notice(Severity::Error, explain(&e));
                None
            }
            Err(e) => {
                self.notice(
                    Severity::Error,
                    Text::new("app-terminal").with("why", explain(&e)),
                );
                None
            }
        }
    }

    /// Opens something with the multiplexer or, if there is none, as always.
    fn beside(&mut self, effect: Effect) {
        if self.around.at_once() == Some(None) {
            return match effect {
                Effect::Terminal { dir, .. } => self.terminal(&dir),
                Effect::Beside { paths, .. } => self.edit_all(&paths),
                _ => {}
            };
        }
        let editors = self.editors();
        let socket = self.nvim.clone();
        let around = self.around.clone();
        let asking = self.asking.clone();
        self.mailbox.spawn("beside", move |mailbox| {
            let _turn = asking.lock().unwrap_or_else(|e| e.into_inner());
            let Some(one) = around.find() else {
                return mailbox.send(Message::Again(Box::new(effect)));
            };
            let opened = match effect {
                Effect::Terminal { dir, spot } => side::shell(one, spot, shell(), &dir),
                Effect::Beside { paths, dir, spot } => {
                    let socket = socket.as_deref().filter(|_| spot == Spot::Beside);
                    side::edit(one, spot, &editors.choose(), paths, &dir, socket)
                }
                _ => Ok(()),
            };
            if let Err(why) = opened {
                mailbox.send(Message::Notice(Severity::Error, why));
            }
        });
    }

    fn terminal(&mut self, dir: &Path) {
        let Some(terminal) = environment("TERMINAL") else {
            return self.notice(Severity::Warning, "app-set-terminal");
        };
        let mut script = OsString::from("exec ");
        script.push(&terminal);
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(script)
            .current_dir(dir)
            .env("PWD", dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        self.mailbox.spawn("terminal", move |mailbox| {
            let status: io::Result<ExitStatus> = command.status();
            let text = match status {
                Ok(status) if status.code() == Some(127) => {
                    Text::new("app-not-found").with("name", terminal.to_string_lossy())
                }
                Err(e) => explain(&e),
                Ok(_) => return,
            };
            mailbox.send(Message::Notice(Severity::Error, text));
        });
    }
}

fn shell() -> OsString {
    environment("SHELL").unwrap_or_else(|| "/bin/sh".into())
}

fn environment(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}
