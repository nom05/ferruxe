//! Going on in a multiplexer: another ferruxe starts in it, with all that this
//! one has, and this one waits below until the terminal is free again.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read, Seek};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rustix::fs::{FlockOperation, MemfdFlags, flock, memfd_create};
use rustix::process::{Pid, Signal, kill_process};
use serde::{Deserialize, Serialize};
use signal_hook::consts::{SIGHUP, SIGTERM};
use signal_hook::iterator::Signals;

use super::side::{answer, complaint, place};
use super::{Multiplexer, for_tmux, words};
use crate::claude::open::write;
use crate::claude::server::private_dir;
use crate::cli::{Options, absolute};
use crate::config::state::{decode, encode};
use crate::core::Luggage;
use crate::i18n::Text;
use crate::ops::explain;

/// How long the other ferruxe has to arrive where nobody sees it yet.
const ARRIVAL: Duration = Duration::from_secs(10);
/// Whoever leaves with an error before this has not been there.
const GLIMPSE: Duration = Duration::from_secs(5);

/// What there was of Claude.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Claude {
    /// ferruxe only listened.
    Listening,
    /// It was at the side.
    AtTheSide {
        /// If there is something to go on with.
        conversation: Option<String>,
        visible: bool,
    },
}

/// What is left in a file for the other ferruxe.
#[derive(Serialize, Deserialize)]
struct Parcel {
    multiplexer: String,
    session: String,
    env: Vec<(String, String)>,
    cwd: String,
    luggage: Luggage,
    claude: Option<Claude>,
}

/// These are of the terminal that a program is in, and do not travel.
fn is_of_a_terminal(name: &OsStr) -> bool {
    let name = name.as_bytes();
    let starts = [&b"TUIOS"[..], b"TMUX", b"ZELLIJ", b"TERM_PROGRAM"];
    [&b"STY"[..], b"TERM", b"COLORTERM", b"KITTY_WINDOW_ID"].contains(&name)
        || starts.iter().any(|start| name.starts_with(start))
}

/// How to come back to a session, as it is typed.
pub fn way_back(one: Multiplexer, session: &str) -> String {
    match one {
        Multiplexer::Tuios => format!("tuios attach {session} --terminal-mode"),
        Multiplexer::Zellij => format!("zellij attach {session}"),
        Multiplexer::Tmux => format!("tmux attach -t {session}"),
    }
}

// --- The new one -----------------------------------------------------------

fn unreadable(file: &Path, why: Text) -> Text {
    let text = Text::new("error-at").with("path", file.to_string_lossy());
    text.with("why", why)
}

fn open_parcel(file: &Path) -> Result<(File, Parcel), Text> {
    let wrong = |e: io::Error| unreadable(file, explain(&e));
    let mut held = File::open(file).map_err(wrong)?;
    let mut text = String::new();
    held.read_to_string(&mut text).map_err(wrong)?;
    let parcel = serde_json::from_str(&text);
    let parcel = parcel.map_err(|_| wrong(io::ErrorKind::InvalidData.into()))?;
    Ok((held, parcel))
}

/// Becomes the ferruxe that goes on, with the environment of the one before.
/// The multiplexer has given to this one that of when it started, that may
/// have been another day. It only comes back with an error.
pub fn enter(file: &Path, options: &Options) -> Text {
    let here = std::env::current_dir().unwrap_or_default();
    let (file, options) = (absolute(file, &here), options.to_go_on(&here));
    let parcel = match open_parcel(&file) {
        Ok((_, parcel)) => parcel,
        Err(why) => return why,
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return explain(&e),
    };
    let here = std::env::vars_os().filter(|(name, _)| is_of_a_terminal(name));
    let there = parcel.env.iter().map(|(name, value)| {
        let word = |text: &str| decode(text).into_os_string();
        (word(name), word(value))
    });
    let there = there.filter(|(name, _)| !is_of_a_terminal(name));
    let mut command = Command::new(exe);
    command.env_clear().envs(there).envs(here);
    command.arg("--arrived").arg(file).args(options);
    let cwd = decode(&parcel.cwd);
    if cwd.is_dir() {
        command.current_dir(cwd);
    }
    explain(&command.exec())
}

/// Where a ferruxe that has moved is, for as long as it is there.
pub struct Home {
    pub one: Multiplexer,
    pub session: String,
    file: PathBuf,
    /// While it is held, whoever waits below knows that ferruxe is alive.
    held: Option<File>,
    settled: bool,
}

/// Goes on with what another left. It is still there until `settle`: if
/// ferruxe cannot start, nobody has arrived.
pub fn arrive(file: &Path) -> Result<(Home, Luggage, Option<Claude>), Text> {
    let (held, parcel) = open_parcel(file)?;
    flock(&held, FlockOperation::NonBlockingLockShared)
        .map_err(|e| unreadable(file, explain(&e.into())))?;
    let invalid = || unreadable(file, explain(&io::ErrorKind::InvalidData.into()));
    let home = Home {
        one: Multiplexer::from_name(&parcel.multiplexer).ok_or_else(invalid)?,
        session: parcel.session,
        file: file.to_path_buf(),
        held: Some(held),
        settled: false,
    };
    Ok((home, parcel.luggage, parcel.claude))
}

impl Home {
    /// From here on, all is with this ferruxe.
    pub fn settle(&mut self) {
        let _ = fs::remove_file(&self.file);
        self.settled = true;
    }

    /// tuios keeps a session without windows. This one is of nobody if there
    /// is only the window of ferruxe.
    fn is_alone(&self) -> bool {
        let list = format!("tuios list-windows --json -s {}", self.session);
        let known = ask_in_time(&words(&list));
        let known = known.and_then(|text| serde_json::from_slice(&text).ok());
        let known: serde_json::Value = known.unwrap_or_default();
        let own = std::env::var("TUIOS_PANE_ID").unwrap_or_default();
        let windows = known["windows"].as_array();
        windows.is_some_and(|all| all.iter().all(|one| one["window_id"] == *own))
    }
}

fn ask_in_time(words: &[OsString]) -> Option<Vec<u8>> {
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]);
    let output = answer(command).ok()??;
    output.status.success().then_some(output.stdout)
}

impl Drop for Home {
    fn drop(&mut self) {
        // Whoever waits below is to find that this one has ended.
        drop(self.held.take());
        if self.settled && self.one == Multiplexer::Tuios && self.is_alone() {
            // The other way round, tuios would say that it has been killed.
            let session = &self.session;
            ask_in_time(&words(&format!("tuios detach-client -s {session}")));
            ask_in_time(&words(&format!("tuios kill-session {session}")));
        }
    }
}

// --- The one before --------------------------------------------------------

/// How it ended for whoever waits below.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The other ferruxe is still there, without a terminal. This is how to
    /// come back to it.
    Open(String),
    Ended,
}

/// A string of KDL, the language of the layouts of zellij.
fn kdl(word: &OsStr) -> Option<String> {
    let mut out = String::from("\"");
    for c in word.to_str()?.chars() {
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}

/// The words that open a session with a program and stay in it. In tuios, the
/// session is there already.
fn attached(one: Multiplexer, session: &str, program: &[OsString]) -> Option<Vec<OsString>> {
    Some(match one {
        Multiplexer::Tuios => words(&way_back(one, session)),
        Multiplexer::Zellij => {
            let program: Vec<String> = program.iter().map(|w| kdl(w)).collect::<Option<_>>()?;
            let (first, rest) = program.split_first()?;
            let args = if rest.is_empty() {
                String::new()
            } else {
                format!("args {}", rest.join(" "))
            };
            // With the bar that says how to use its keys.
            let layout = format!(
                "layout {{\n\
                 default_tab_template {{\n children\n\
                 pane size=1 borderless=true {{\n plugin location=\"status-bar\"\n }}\n }}\n\
                 tab {{\n pane command={first} close_on_exit=true borderless=true {{\n\
                 {args}\n }}\n }}\n}}\n"
            );
            let mut out = words("zellij --layout-string");
            out.push(layout.into());
            // Locked, all the keys are for ferruxe: `Ctrl-q` would close it all.
            out.extend(words(&format!(
                "options --session-name {session} --attach-to-session false \
                 --default-mode locked --on-force-close detach \
                 --session-serialization false --show-startup-tips false \
                 --show-release-notes false --show-setup-screen false"
            )));
            out
        }
        Multiplexer::Tmux => {
            let mut out = words(&format!("tmux new-session -s {session} -n ferruxe"));
            out.extend(program.iter().map(|word| for_tmux(word)));
            out
        }
    })
}

/// Takes out the welcomes to silence that this zellij does not have: it would
/// not start.
fn leave_unknown(words: &mut Vec<OsString>, help: &str) {
    let known: HashSet<&str> = help.split_whitespace().collect();
    while let Some(at) = words.iter().position(|word| {
        let word = word.to_str().unwrap_or_default();
        word.starts_with("--show-") && !known.contains(word)
    }) {
        words.drain(at..at + 2);
    }
}

/// A command of a multiplexer, that is not to believe that it is inside of
/// one that is further out.
fn command(words: &[OsString]) -> Command {
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]);
    for name in [
        "TMUX",
        "TMUX_PANE",
        "TUIOS_PANE_ID",
        "TUIOS_PANE_TTY",
        "TUIOS_SESSION",
        "ZELLIJ",
        "ZELLIJ_PANE_ID",
        "ZELLIJ_SESSION_NAME",
    ] {
        command.env_remove(name);
    }
    command
}

fn ask(words: &[OsString]) -> Result<Vec<u8>, Text> {
    let mut command = command(words);
    let output = command.stdin(Stdio::null()).output();
    let output = output.map_err(|e| explain(&e))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(complaint(&output))
    }
}

/// Opens a session of tuios with nobody in it, where the other arrives.
fn open_tuios(session: &str, program: &[OsString], file: &Path) -> Result<(), Text> {
    ask(&words(&format!("tuios new {session} --detach")))?;
    let opened = || {
        let list = ask(&words(&format!("tuios list-windows --json -s {session}")))?;
        let list: serde_json::Value = serde_json::from_slice(&list).unwrap_or_default();
        let mut run = words(&format!("tuios new-window ferruxe -s {session} --"));
        run.extend_from_slice(program);
        ask(&run)?;
        // The one that it was born with. Now there is another.
        for born in list["windows"].as_array().into_iter().flatten() {
            if let Some(id) = born["window_id"].as_str() {
                ask(&words(&format!("tuios close-window {id} -s {session}")))?;
            }
        }
        let start = Instant::now();
        while file.exists() {
            if start.elapsed() > ARRIVAL {
                return Err("multiplexer-nobody".into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    };
    opened().inspect_err(|_| kill(Multiplexer::Tuios, session))
}

fn kill(one: Multiplexer, session: &str) {
    let _ = ask(&words(&match one {
        Multiplexer::Tuios => format!("tuios kill-session {session}"),
        Multiplexer::Zellij => format!("zellij kill-session {session}"),
        Multiplexer::Tmux => format!("tmux kill-session -t ={session}"),
    }));
}

/// Goes on in a multiplexer, with another ferruxe that has all of this one,
/// until the terminal is free. The error is for the user, that is still here.
/// `state` is the file of the state.
pub fn run(
    one: Multiplexer,
    state: &Path,
    luggage: Luggage,
    claude: Option<Claude>,
    options: &[OsString],
) -> Result<Outcome, Text> {
    let failed = |why: Text| {
        let text = Text::new("multiplexer-failed");
        text.with("name", one.name()).with("why", why)
    };
    let broken = |e: io::Error| failed(explain(&e));
    let exe = std::env::current_exe().map_err(broken)?;
    if !exe.exists() {
        return Err("multiplexer-updated".into());
    }
    let id = std::process::id();
    let session = format!("ferruxe-{id}");
    let dir = place(state).ok_or_else(|| broken(io::ErrorKind::NotFound.into()))?;
    if let Some(above) = dir.parent() {
        fs::create_dir_all(above).map_err(broken)?;
    }
    private_dir(&dir).map_err(broken)?;
    let file = dir.join(format!("moving-{id}.json"));
    let mut program = vec![exe.into(), "--arrive".into(), file.clone().into()];
    program.extend_from_slice(options);
    let invalid = || broken(io::ErrorKind::InvalidInput.into());
    // tuios would change what is not text.
    if one == Multiplexer::Tuios && program.iter().any(|word| word.to_str().is_none()) {
        return Err(invalid());
    }
    let mut words = attached(one, &session, &program).ok_or_else(invalid)?;
    if one == Multiplexer::Zellij {
        let help = ask(&super::words("zellij options --help")).map_err(failed)?;
        leave_unknown(&mut words, &String::from_utf8_lossy(&help));
    }

    let env = std::env::vars_os();
    let env = env.map(|(name, value)| (encode(Path::new(&name)), encode(Path::new(&value))));
    let parcel = Parcel {
        multiplexer: one.name().into(),
        session: session.clone(),
        env: env.collect(),
        cwd: encode(&std::env::current_dir().unwrap_or_default()),
        luggage,
        claude,
    };
    let parcel = serde_json::to_vec(&parcel);
    let parcel = parcel.map_err(|_| broken(io::ErrorKind::InvalidData.into()))?;
    write(&file, &parcel, 0o600).map_err(broken)?;
    // The other removes its name, and holds it for as long as it lives.
    let held = File::open(&file);
    let result = held.map_err(broken).and_then(|held| {
        if one == Multiplexer::Tuios {
            open_tuios(&session, &program, &file).map_err(failed)?;
        }
        let start = Instant::now();
        let (output, dismissed) = attend(&words).map_err(|e| {
            if one == Multiplexer::Tuios {
                kill(one, &session);
            }
            broken(e)
        })?;
        if file.exists() {
            return Err(failed(if output.status.success() {
                "multiplexer-nobody".into()
            } else {
                complaint(&output)
            }));
        }
        if flock(&held, FlockOperation::NonBlockingLockExclusive).is_ok() {
            return Ok(Outcome::Ended);
        }
        let refused = output.status.code().is_some_and(|code| code != 0);
        if refused && !dismissed && has_terminal() && start.elapsed() < GLIMPSE {
            // Nobody has seen it: this one goes on.
            kill(one, &session);
            return Err(failed(complaint(&output)));
        }
        Ok(Outcome::Open(way_back(one, &session)))
    });
    // It is still there if nobody arrived.
    let _ = fs::remove_file(&file);
    result
}

/// Without a connection, there is a terminal no more.
fn has_terminal() -> bool {
    crate::term::input().is_ok_and(|input| rustix::termios::tcgetattr(input).is_ok())
}

/// Waits for the end of a program that has the terminal. What it says of what
/// goes wrong is kept. Also gives whether it was told to go.
fn attend(words: &[OsString]) -> io::Result<(Output, bool)> {
    let mut signals = Signals::new([SIGTERM, SIGHUP])?;
    let handle = signals.handle();
    let mut said = File::from(memfd_create("said", MemfdFlags::CLOEXEC)?);
    let mut child = command(words).stderr(said.try_clone()?).spawn()?;
    // Whoever ends this one takes the terminal away from the other. The
    // session goes on.
    let pid = Pid::from_child(&child);
    let dismissed = Arc::new(AtomicBool::new(false));
    let told = dismissed.clone();
    let waiter = thread::spawn(move || {
        for _ in signals.forever() {
            told.store(true, Ordering::Relaxed);
            let _ = kill_process(pid, Signal::TERM);
        }
    });
    let status: io::Result<ExitStatus> = child.wait();
    handle.close();
    let _ = waiter.join();
    let mut stderr = Vec::new();
    said.rewind()?;
    said.take(4096).read_to_end(&mut stderr)?;
    let output = Output {
        status: status?,
        stdout: Vec::new(),
        stderr,
    };
    Ok((output, dismissed.load(Ordering::Relaxed)))
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStringExt;

    use super::*;

    #[test]
    fn x09_the_words_of_ferruxe_are_kept() {
        let program = ["/a b/ferruxe", "x;", "c\"d\\e\n"].map(OsString::from);
        let words = |one| attached(one, "ferruxe-1", &program).unwrap();
        let tmux = words(Multiplexer::Tmux);
        let start = ["tmux", "new-session", "-s", "ferruxe-1", "-n", "ferruxe"];
        assert_eq!(tmux[..6], start);
        assert_eq!(tmux[6..], ["/a b/ferruxe", "x\\;", "c\"d\\e\n"]);
        let tuios = ["tuios", "attach", "ferruxe-1", "--terminal-mode"];
        assert_eq!(words(Multiplexer::Tuios), tuios);
        let zellij = words(Multiplexer::Zellij);
        let layout = zellij[2].to_str().unwrap();
        assert!(
            layout.contains(r#"pane command="/a b/ferruxe" "#),
            "{layout}"
        );
        assert!(layout.contains(r#"args "x;" "c\"d\\e\n""#), "{layout}");
        // One that has fewer options.
        let mut older = zellij.clone();
        leave_unknown(
            &mut older,
            "  --show-startup-tips <X>\n  --default-mode <X>",
        );
        assert_eq!(older[..3], zellij[..3]);
        assert_eq!(older[older.len() - 2..], ["--show-startup-tips", "false"]);
        assert_eq!(older.len(), zellij.len() - 4);
        // What it cannot be told.
        let strange = [OsString::from_vec(vec![b'a', 0xff])];
        assert!(attached(Multiplexer::Zellij, "x", &strange).is_none());
        assert!(attached(Multiplexer::Tmux, "x", &strange).is_some());
    }

    #[test]
    fn x11_what_is_of_a_terminal() {
        for (name, is) in [
            ("TUIOS_PANE_ID", true),
            ("TMUX", true),
            ("ZELLIJ_SESSION_NAME", true),
            ("STY", true),
            ("TERM", true),
            ("TERM_PROGRAM_VERSION", true),
            ("COLORTERM", true),
            ("KITTY_WINDOW_ID", true),
            ("TERMINAL", false),
            ("PATH", false),
            ("SSH_AUTH_SOCK", false),
        ] {
            assert_eq!(is_of_a_terminal(OsStr::new(name)), is, "{name}");
        }
    }
}
