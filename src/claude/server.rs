//! The socket that Claude connects to. Only of the same user, one client at a
//! time, and nothing that it does or stops doing can hold the interface.

use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, BufReader};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rustix::process::{Pid, geteuid, test_kill_process};
use serde_json::Value;

use super::wire::{self, Line};
use super::{Call, Cancel, News, Reply, VERSION};
use crate::i18n::failure;

/// For each step of the greeting.
const PATIENCE: Duration = Duration::from_secs(5);
/// For a client that does not read. It may take twice as long: a write that
/// sends a part says so before it fails.
const UNREAD: Duration = Duration::from_secs(2);
/// Greetings at a time.
const GREETINGS: usize = 8;
/// Answers that a client may have pending. More than these is a client that
/// asks and does not read.
const PENDING: usize = 64;

/// The directory of the sockets, inside `$XDG_RUNTIME_DIR`.
pub fn directory(runtime: &Path) -> PathBuf {
    runtime.join("ferruxe")
}

struct Client {
    id: u64,
    stream: UnixStream,
    out: Outbox,
    /// Those that have no answer yet.
    calls: Vec<Call>,
}

/// What waits to be written, by a thread of its own.
#[derive(Clone)]
struct Outbox {
    lines: Sender<Value>,
    /// Calls without an answer and answers not yet written.
    pending: Arc<AtomicUsize>,
}

impl Outbox {
    /// Makes room for an answer. False if there are too many.
    fn expect(&self) -> bool {
        self.pending.fetch_add(1, Ordering::Relaxed) < PENDING
    }

    fn send(&self, line: Value) {
        let _ = self.lines.send(line);
    }
}

/// Clients have a number that no other has, even of another server: news of one
/// that is gone may come late.
static NEXT: AtomicU64 = AtomicU64::new(1);

struct Shared {
    report: Box<dyn Fn(News) + Send + Sync>,
    client: Mutex<Option<Client>>,
    greeting: AtomicUsize,
    closed: AtomicBool,
    /// The interface cannot answer: the terminal is lent to a program.
    away: AtomicBool,
    dir: Mutex<PathBuf>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Server {
    path: PathBuf,
    listener: UnixListener,
    shared: Arc<Shared>,
}

/// A directory of ours that nobody else can enter.
pub(crate) fn private_dir(dir: &Path) -> io::Result<()> {
    match DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let meta = fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.uid() != geteuid().as_raw() {
        return Err(failure("claude-dir-not-ours"));
    }
    if meta.mode() & 0o7777 != 0o700 {
        fs::set_permissions(dir, Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// The sockets of a directory and the process of each one.
pub fn sockets(dir: &Path) -> Vec<(u32, PathBuf)> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<(u32, PathBuf)> = entries
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?;
            Some((name.strip_suffix(".sock")?.parse().ok()?, path))
        })
        .collect();
    found.sort();
    found
}

/// Whether nobody listens there and nobody will: a process that has just made
/// its socket does not listen yet.
fn is_dead(pid: u32, path: &Path) -> bool {
    let alive = || {
        let pid = i32::try_from(pid).ok().and_then(Pid::from_raw);
        // Of another user, it is alive too.
        pid.is_some_and(|pid| test_kill_process(pid) != Err(rustix::io::Errno::SRCH))
    };
    let refused = |e: io::Error| e.kind() == io::ErrorKind::ConnectionRefused;
    UnixStream::connect(path).is_err_and(refused) && !alive()
}

impl Server {
    /// Listens, after removing what dead processes left. `dir` is what is told
    /// apart from other ferruxes. Blocks: call it from a worker.
    pub fn start(
        runtime: &Path,
        dir: PathBuf,
        report: impl Fn(News) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let place = directory(runtime);
        private_dir(&place)?;
        for (pid, path) in sockets(&place) {
            // One with our number is from a process that had it before.
            if pid == std::process::id() || is_dead(pid, &path) {
                let _ = fs::remove_file(path);
            }
        }
        let path = place.join(format!("{}.sock", std::process::id()));
        // Until its permissions are set, those of the directory protect it.
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        let shared = Arc::new(Shared {
            report: Box::new(report),
            client: Mutex::new(None),
            greeting: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
            away: AtomicBool::new(false),
            dir: Mutex::new(dir),
        });
        let server = Self {
            listener: listener.try_clone()?,
            path,
            shared: shared.clone(),
        };
        std::thread::Builder::new()
            .name("claude".into())
            .spawn(move || accept(&listener, &shared))?;
        Ok(server)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn reply(&self, call: &Call, reply: Reply) {
        self.shared.reply(call, reply);
    }

    /// Meanwhile, everything is answered with an error.
    pub fn set_away(&self, away: bool) {
        self.shared.away.store(away, Ordering::Relaxed);
    }

    pub fn set_dir(&self, dir: &Path) {
        *lock(&self.shared.dir) = dir.to_path_buf();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
        let _ = fs::remove_file(&self.path);
        // It wakes up whoever waits for a client.
        let _ = rustix::net::shutdown(&self.listener, rustix::net::Shutdown::Both);
        if let Some(client) = &*lock(&self.shared.client) {
            let _ = client.stream.shutdown(Shutdown::Both);
        }
    }
}

fn accept(listener: &UnixListener, shared: &Arc<Shared>) {
    while !shared.closed.load(Ordering::Relaxed) {
        let stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(_) if shared.closed.load(Ordering::Relaxed) => return,
            // Out of files, for instance: it may pass.
            Err(_) => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        if shared.greeting.fetch_add(1, Ordering::Relaxed) >= GREETINGS {
            shared.greeting.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let shared_too = shared.clone();
        let started = std::thread::Builder::new()
            .name("claude-client".into())
            .spawn(move || {
                let greeted = greet(&stream, &shared_too);
                shared_too.greeting.fetch_sub(1, Ordering::Relaxed);
                if let Ok(Some((id, input))) = greeted {
                    serve(id, input, &shared_too);
                }
            });
        if started.is_err() {
            shared.greeting.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// Exchanges versions. `None` if the client cannot stay.
fn greet(
    stream: &UnixStream,
    shared: &Arc<Shared>,
) -> io::Result<Option<(u64, BufReader<UnixStream>)>> {
    let peer = rustix::net::sockopt::socket_peercred(stream)?;
    if peer.uid != geteuid() {
        return Ok(None);
    }
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(UNREAD))?;
    let mut out = stream.try_clone()?;
    let dir = lock(&shared.dir).clone();
    wire::write_line(&mut out, &wire::greeting(VERSION, &dir))?;
    let mut input = BufReader::new(stream.try_clone()?);
    let refuse = |out: &mut UnixStream, why: &str| {
        wire::write_line(out, &wire::refusal(why))?;
        Ok(None)
    };
    let version = match wire::read_line(&mut input)? {
        Line::Text(text) => serde_json::from_slice::<Value>(&text)
            .ok()
            .and_then(|hello| Some(hello.get("version")?.as_str()?.to_string())),
        Line::TooLong => None,
        // It only wanted to know who is here.
        Line::End => return Ok(None),
    };
    match version {
        None => {
            return refuse(
                &mut out,
                "The first line must say the version of the client.",
            );
        }
        Some(version) if version != VERSION => {
            let why = format!(
                "This is ferruxe {VERSION} and the client is {version}: they must be the same. \
                 Restart whichever is older."
            );
            return refuse(&mut out, &why);
        }
        Some(_) => {}
    }
    let (lines, waiting) = mpsc::channel();
    let outbox = Outbox {
        lines,
        pending: Arc::new(AtomicUsize::new(0)),
    };
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    {
        let mut client = lock(&shared.client);
        if client.is_some() {
            drop(client);
            return refuse(
                &mut out,
                "Another client is connected to this ferruxe, and there can only be one.",
            );
        }
        // Turned off in the meantime: nobody would close this one.
        if shared.closed.load(Ordering::Relaxed) {
            return Ok(None);
        }
        *client = Some(Client {
            id,
            stream: stream.try_clone()?,
            out: outbox.clone(),
            calls: Vec::new(),
        });
    }
    stream.set_read_timeout(None)?;
    outbox.expect();
    outbox.send(wire::welcome());
    let pending = outbox.pending;
    let writer = std::thread::Builder::new()
        .name("claude-answers".into())
        .spawn(move || write_all(out, &waiting, &pending));
    if let Err(e) = writer {
        shared.forget(id);
        return Err(e);
    }
    Ok(Some((id, input)))
}

fn write_all(mut out: UnixStream, waiting: &Receiver<Value>, pending: &AtomicUsize) {
    for mut line in waiting {
        if let Some(id) = line.get("id").and_then(Value::as_u64)
            && line.to_string().len() >= wire::MAX_LINE
        {
            line = wire::answer(id, Err("The answer is too long.".into()));
        }
        if wire::write_line(&mut out, &line).is_err() {
            // It does not read, or it is gone.
            let _ = out.shutdown(Shutdown::Both);
            return;
        }
        pending.fetch_sub(1, Ordering::Relaxed);
    }
}

fn serve(id: u64, mut input: BufReader<UnixStream>, shared: &Shared) {
    (shared.report)(News::Connected(id));
    while let Ok(line) = wire::read_line(&mut input) {
        let line = match line {
            Line::Text(text) => serde_json::from_slice::<Value>(&text).map_err(|_| "not JSON"),
            Line::TooLong => Err("longer than 1 MiB"),
            Line::End => break,
        };
        if !shared.handle(id, line) {
            break;
        }
    }
    shared.forget(id);
    (shared.report)(News::Gone(id));
}

impl Shared {
    fn reply(&self, call: &Call, reply: Reply) {
        if let Some(client) = &mut *lock(&self.client)
            && client.id == call.client
            // Once each, and not if it was cancelled.
            && let Some(at) = client.calls.iter().position(|c| c.id == call.id)
        {
            client.calls.remove(at);
            client.out.send(wire::answer(call.id, reply));
        }
    }

    /// One line of the client. False if it has to go.
    fn handle(&self, client: u64, line: Result<Value, &str>) -> bool {
        let mut slot = lock(&self.client);
        let Some(here) = slot.as_mut().filter(|c| c.id == client) else {
            return false;
        };
        let wrong = |here: &Client, why: &str| {
            let room = here.out.expect();
            here.out.send(wire::refusal(why));
            room
        };
        let line = match line {
            Ok(line) => line,
            Err(why) => return wrong(here, &format!("That line is {why}.")),
        };
        if let Some(id) = line.get("cancel").and_then(Value::as_u64) {
            if let Some(at) = here.calls.iter().position(|c| c.id == id) {
                let call = here.calls.remove(at);
                here.out.pending.fetch_sub(1, Ordering::Relaxed);
                call.cancel.set();
                drop(slot);
                (self.report)(News::Cancelled(call));
            }
            return true;
        }
        let id = line.get("id").and_then(Value::as_u64);
        let tool = line.get("tool").and_then(Value::as_str);
        let (Some(id), Some(tool)) = (id, tool) else {
            return wrong(here, "That line asks for nothing.");
        };
        if here.calls.iter().any(|c| c.id == id) {
            return wrong(here, "That number is already in use.");
        }
        if !here.out.expect() {
            return false;
        }
        if self.away.load(Ordering::Relaxed) {
            let why = "Busy: another program, such as an editor, has the terminal of ferruxe. \
                       Nothing changed. Try again when the user is back.";
            here.out.send(wire::answer(id, Err(why.into())));
            return true;
        }
        let call = Call {
            client,
            id,
            cancel: Cancel::default(),
        };
        here.calls.push(call.clone());
        drop(slot);
        (self.report)(News::Asked {
            call,
            tool: tool.into(),
            args: line.get("args").cloned().unwrap_or(Value::Null),
        });
        true
    }

    fn forget(&self, id: u64) {
        let mut slot = lock(&self.client);
        if let Some(client) = slot.take_if(|c| c.id == id) {
            let _ = client.stream.shutdown(Shutdown::Both);
            for call in client.calls {
                call.cancel.set();
            }
        }
    }
}
