//! The terminal where Claude Code runs inside ferruxe, and its two threads:
//! one reads what it writes, and the other gives it what is typed. Neither
//! makes the interface wait, whatever the program does.

use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{Mode, OFlags};
use rustix::io::{Errno, ioctl_fionbio, read, write};
use rustix::pipe::{PipeFlags, pipe_with};
use rustix::process::{
    Pid, PidfdFlags, Signal, ioctl_tiocsctty, kill_process_group, pidfd_open, setsid,
};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

/// What is kept until somebody takes it. With this much, nothing else is read
/// and the program waits.
pub const LIMIT: usize = 4 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
/// How long the program has to end by itself once its terminal is gone.
const GRACE: Duration = Duration::from_secs(2);

/// A program in a terminal of its own. Without this, it ends.
pub struct Pty {
    pid: u32,
    input: Sender<Vec<u8>>,
    master: Arc<OwnedFd>,
    /// Closed, it tells the threads to end.
    _stop: OwnedFd,
    held: Arc<Held>,
    reader: Option<JoinHandle<()>>,
}

/// What was read and nobody has taken.
#[derive(Default)]
struct Held {
    content: Mutex<Content>,
    room: Condvar,
}

#[derive(Default)]
struct Content {
    chunks: VecDeque<Vec<u8>>,
    len: usize,
    ended: Option<ExitStatus>,
    closed: bool,
}

impl Held {
    fn lock(&self) -> MutexGuard<'_, Content> {
        self.content.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Says whether there was nothing before.
    fn push(&self, bytes: &[u8]) -> bool {
        let mut content = self.lock();
        let was_empty = content.len == 0;
        content.len += bytes.len();
        match content.chunks.back_mut() {
            Some(last) if last.len() + bytes.len() <= CHUNK => last.extend_from_slice(bytes),
            _ => content.chunks.push_back(bytes.to_vec()),
        }
        was_empty
    }

    /// Waits until something else fits. Not once it is closed.
    fn wait_for_room(&self) -> bool {
        let content = self.lock();
        let is_full = |c: &mut Content| c.len >= LIMIT && !c.closed;
        let content = self.room.wait_while(content, is_full);
        !content.unwrap_or_else(|e| e.into_inner()).closed
    }
}

/// What there was to take.
#[derive(Debug, Default)]
pub struct Batch {
    pub bytes: Vec<u8>,
    /// There is more already.
    pub more: bool,
    /// How the program ended. Nothing comes after that.
    pub ended: Option<ExitStatus>,
}

/// A program that is going away.
pub struct Ending(Option<JoinHandle<()>>);

impl Ending {
    /// Until nobody is left: a little more than `GRACE` at most.
    pub fn wait(self) {
        if let Some(reader) = self.0 {
            let _ = reader.join();
        }
    }
}

fn winsize((columns, rows): (u16, u16)) -> Winsize {
    Winsize {
        ws_row: rows,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

impl Pty {
    /// `size` is columns and rows. `wake` is called when there is something to
    /// take, from another thread, and dropped once the program has ended,
    /// before `Ending::wait` comes back. Blocks while the program is read.
    pub fn start(
        mut command: Command,
        size: (u16, u16),
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
        let master = openpt(flags)?;
        grantpt(&master)?;
        unlockpt(&master)?;
        let name = ptsname(&master, Vec::new())?;
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let slave = rustix::fs::open(name.as_c_str(), flags, Mode::empty())?;
        tcsetwinsize(&master, winsize(size))?;
        ioctl_fionbio(&master, true)?;
        let (stopped, stop) = pipe_with(PipeFlags::CLOEXEC)?;

        command
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave.try_clone()?));
        // SAFETY: between `fork` and `exec` it only makes two system calls,
        // without memory or locks of anybody else.
        unsafe {
            command.pre_exec(|| {
                setsid()?;
                // It is already its standard input.
                Ok(ioctl_tiocsctty(rustix::stdio::stdin())?)
            });
        }
        let mut child = command.spawn()?;
        // They keep the other side open, and then it never seems to end.
        drop(command);
        drop(slave);

        let pid = child.id();
        let master = Arc::new(master);
        let held = Arc::new(Held::default());
        let (input, typed) = mpsc::channel();
        let threads = (|| {
            let alive = pidfd_open(Pid::from_child(&child), PidfdFlags::empty())?;
            let (to, over) = (master.clone(), stopped.try_clone()?);
            thread::Builder::new()
                .name("claude-keys".into())
                .spawn(move || give(&to, &over, &typed))?;
            Ok::<_, io::Error>(alive)
        })();
        let alive = match threads {
            Ok(alive) => alive,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        let source = Source {
            master: master.clone(),
            stopped,
            alive,
            held: held.clone(),
        };
        // If there is no thread for it, the program goes with its terminal.
        let reader = thread::Builder::new()
            .name("claude-screen".into())
            .spawn(move || source.follow(child, &wake))?;
        Ok(Self {
            pid,
            input,
            master,
            _stop: stop,
            held,
            reader: Some(reader),
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// As if it had been typed.
    pub fn send(&self, bytes: Vec<u8>) {
        // Without anybody to get it, the program has ended.
        let _ = self.input.send(bytes);
    }

    pub fn resize(&self, size: (u16, u16)) {
        let _ = tcsetwinsize(&self.master, winsize(size));
    }

    /// About `most` bytes, or fewer if there are no more.
    pub fn take(&self, most: usize) -> Batch {
        let mut content = self.held.lock();
        let mut bytes = Vec::new();
        while bytes.len() < most {
            let Some(chunk) = content.chunks.pop_front() else {
                break;
            };
            content.len -= chunk.len();
            if bytes.is_empty() {
                bytes = chunk;
            } else {
                bytes.extend(chunk);
            }
        }
        let more = content.len > 0;
        let ended = content.ended.take_if(|_| !more);
        self.held.room.notify_one();
        Batch { bytes, more, ended }
    }

    /// Bytes that nobody has taken.
    pub fn held(&self) -> usize {
        self.held.lock().len
    }

    /// Takes its terminal away, which tells the program to end, and does not
    /// wait for it.
    pub fn close(mut self) -> Ending {
        Ending(self.reader.take())
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        self.held.lock().closed = true;
        self.held.room.notify_one();
    }
}

fn wait(fds: &mut [PollFd], timeout: Option<Duration>) -> io::Result<usize> {
    let timeout = timeout.map(|t| Timespec {
        tv_sec: t.as_secs() as i64,
        tv_nsec: i64::from(t.subsec_nanos()),
    });
    loop {
        match poll(fds, timeout.as_ref()) {
            Err(Errno::INTR) => {}
            result => return Ok(result?),
        }
    }
}

/// Writes what is typed until there is nobody to type or to read.
fn give(master: &OwnedFd, stopped: &OwnedFd, typed: &Receiver<Vec<u8>>) {
    for bytes in typed {
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            match write(master, rest) {
                Ok(n) => rest = &rest[n..],
                Err(Errno::INTR) => {}
                Err(Errno::AGAIN) => {
                    let mut fds = [
                        PollFd::new(master, PollFlags::OUT),
                        PollFd::new(stopped, PollFlags::IN),
                    ];
                    if wait(&mut fds, None).is_err() || !fds[1].revents().is_empty() {
                        return;
                    }
                }
                Err(_) => return,
            }
        }
    }
}

struct Source {
    master: Arc<OwnedFd>,
    stopped: OwnedFd,
    /// Ready when the program has ended.
    alive: OwnedFd,
    held: Arc<Held>,
}

impl Source {
    /// Keeps what the program writes, and sees it off.
    fn follow(self, mut child: Child, wake: &impl Fn()) {
        let ended = self.read_all(wake);
        let Self { master, alive, .. } = self;
        drop(master);
        if ended {
            if let Ok(status) = child.wait() {
                self.held.lock().ended = Some(status);
                wake();
            }
            return;
        }
        let mut fds = [PollFd::new(&alive, PollFlags::IN)];
        let _ = wait(&mut fds, Some(GRACE));
        // To whoever is left too. The number is not of somebody else: until
        // `wait`, it is still that of the program.
        let _ = kill_process_group(Pid::from_child(&child), Signal::KILL);
        let _ = child.wait();
    }

    /// Whether it was the program who ended.
    fn read_all(&self, wake: &impl Fn()) -> bool {
        let mut chunk = vec![0; CHUNK];
        // Nobody may have the other side of the terminal, for a while.
        let mut open = true;
        while self.held.wait_for_room() {
            let what = if open {
                PollFlags::IN
            } else {
                PollFlags::empty()
            };
            let mut fds = [
                PollFd::new(&self.stopped, PollFlags::IN),
                PollFd::new(&self.alive, PollFlags::IN),
                PollFd::from_borrowed_fd(self.master.as_fd(), what),
            ];
            let count = if open { 3 } else { 2 };
            if wait(&mut fds[..count], None).is_err() || !fds[0].revents().is_empty() {
                return false;
            }
            let ended = !fds[1].revents().is_empty();
            // Before looking, so that its last words are not lost.
            loop {
                match read(&*self.master, &mut chunk) {
                    Ok(0) => open = false,
                    Ok(n) => {
                        if self.held.push(&chunk[..n]) {
                            wake();
                        }
                        // Whatever is left when it ends fits in the kernel.
                        if ended {
                            continue;
                        }
                    }
                    Err(Errno::INTR) => continue,
                    Err(Errno::AGAIN) => {}
                    Err(_) => open = false,
                }
                break;
            }
            if ended {
                return true;
            }
        }
        false
    }
}
