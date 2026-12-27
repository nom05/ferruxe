//! Opening something at the side of ferruxe. Blocks: it is done in a worker.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};

use super::{Multiplexer, Program, Spot, focus, open};
use crate::app::ending;
use crate::claude::server;
use crate::i18n::Text;
use crate::ops::explain;

/// What a multiplexer says first when it fails, or how it ended.
pub(crate) fn complaint(output: &Output) -> Text {
    let said = [&output.stderr, &output.stdout].map(|out| String::from_utf8_lossy(out));
    let mut lines = said.iter().flat_map(|out| out.lines()).map(str::trim);
    match lines.find(|line| !line.is_empty()) {
        Some(line) => Text::raw(line),
        None => ending(output.status),
    }
}

fn output_of(words: &[OsString]) -> Result<Output, Text> {
    Command::new(&words[0])
        .args(&words[1..])
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| explain(&e))
}

/// Runs a command of a multiplexer until it ends.
pub(crate) fn ask(words: &[OsString]) -> Result<String, Text> {
    let output = output_of(words)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(complaint(&output))
    }
}

/// The first workspace of tuios with nothing in it, by its number.
fn empty_workspace() -> Option<String> {
    let words = super::words("tuios list-workspaces --json");
    let known: serde_json::Value = serde_json::from_str(&ask(&words).ok()?).ok()?;
    let mut all = known["workspaces"].as_array()?.iter();
    let empty = all.find(|one| one["window_count"] == 0)?;
    Some(empty["workspace"].as_u64()?.to_string())
}

/// Opens a pane. There are versions of tuios that do not know what a new
/// workspace is: they want its number.
fn open_pane(one: Multiplexer, words: &mut Vec<OsString>) -> Result<(), Text> {
    let output = output_of(words)?;
    if output.status.success() {
        return Ok(());
    }
    let option = words.iter().position(|word| word == "--workspace");
    let said = String::from_utf8_lossy(&output.stderr);
    match option {
        Some(at) if one == Multiplexer::Tuios && said.contains("--workspace") => {
            match empty_workspace() {
                Some(number) => words[at + 1] = number.into(),
                // They are all in use: in this one.
                None => drop(words.drain(at..at + 2)),
            }
            ask(words).map(drop)
        }
        _ => Err(complaint(&output)),
    }
}

/// The name of a program, for a tab. No multiplexer sees anything else in it.
fn title(program: &OsStr) -> String {
    let name = Path::new(program).file_name().unwrap_or(program);
    let name = name.to_string_lossy();
    let plain = |c: &char| c.is_ascii_alphanumeric() || "._-".contains(*c);
    let name: String = name.chars().filter(plain).take(20).collect();
    let name = name.trim_start_matches('-');
    if name.is_empty() { "ferruxe" } else { name }.into()
}

/// Asks for a pane with a program.
fn launch(one: Multiplexer, spot: Spot, program: &Program, dir: &Path) -> Result<(), Text> {
    let pane = std::env::var_os("TMUX_PANE");
    let path = std::env::var_os("PATH");
    let mut words = open(one, spot, program, dir, pane.as_deref(), path.as_deref());
    open_pane(one, &mut words).map_err(|why| {
        let text = Text::new("beside-failed").with("name", one.name());
        text.with("why", why)
    })
}

/// A shell in a directory.
pub fn shell(one: Multiplexer, spot: Spot, shell: OsString, dir: &Path) -> Result<(), Text> {
    let program = Program {
        name: title(&shell),
        script: None,
        args: vec![shell],
    };
    launch(one, spot, &program, dir)
}

// --- The editor ----------------------------------------------------------

/// How long nvim has to answer.
const ANSWER: Duration = Duration::from_secs(2);
/// How long it has to begin to listen.
const BIRTH: Duration = Duration::from_secs(3);

/// A directory for what is only of this session: that of the socket of Claude
/// or, if there is no such place, that of the saved state.
pub(crate) fn place(state: &Path) -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    match runtime.filter(|dir| dir.is_absolute()) {
        Some(runtime) => Some(server::directory(&runtime)),
        None => state.parent().map(Path::to_path_buf),
    }
}

/// Where the nvim of this ferruxe listens.
pub fn socket(state: &Path) -> Option<PathBuf> {
    let dir = place(state)?;
    let socket = dir.join(format!("nvim-{}.sock", std::process::id()));
    SocketAddrUnix::new(&socket).ok().map(|_| socket)
}

/// If somebody listens there. It does not wait: with the queue full, whoever
/// listens is not looking.
fn knock(socket: &Path) -> Result<(), Errno> {
    let flags = SocketFlags::CLOEXEC | SocketFlags::NONBLOCK;
    let end = socket_with(AddressFamily::UNIX, SocketType::STREAM, flags, None)?;
    match connect(&end, &SocketAddrUnix::new(socket)?) {
        Err(Errno::AGAIN) => Ok(()),
        other => other,
    }
}

/// Removes the socket if it is of no use to anybody.
pub fn forget(socket: &Path) {
    if knock(socket) == Err(Errno::CONNREFUSED) {
        let _ = fs::remove_file(socket);
    }
}

/// The program of an editor, without its options.
fn first_word(editor: &OsStr) -> &OsStr {
    let words = editor.as_bytes().split(u8::is_ascii_whitespace);
    let first = words.into_iter().find(|word| !word.is_empty());
    let word = first.unwrap_or_default();
    let quoted = word.len() > 1 && word[0] == word[word.len() - 1] && b"'\"".contains(&word[0]);
    OsStr::from_bytes(if quoted {
        &word[1..word.len() - 1]
    } else {
        word
    })
}

/// What a shell is told to become.
fn exec(program: &OsStr) -> OsString {
    let mut script = OsString::from("exec ");
    script.push(program);
    script.push(" \"$@\"");
    script
}

/// Opens files with the editor. With a socket, in the nvim that listens there,
/// that is opened if there is none.
pub fn edit(
    one: Multiplexer,
    spot: Spot,
    editor: &OsStr,
    paths: Vec<PathBuf>,
    dir: &Path,
    socket: Option<&Path>,
) -> Result<(), Text> {
    let word = first_word(editor);
    // It would cut those names.
    let cut = |path: &PathBuf| {
        path.as_os_str()
            .as_bytes()
            .iter()
            .any(|b| b"\r\n".contains(b))
    };
    let mut socket = socket.filter(|_| {
        Path::new(word).file_name() == Some(OsStr::new("nvim")) && !paths.iter().any(cut)
    });
    if let Some(path) = socket {
        match knock(path) {
            Ok(()) => return go_to(one, word, path, &paths),
            Err(Errno::CONNREFUSED) => drop(fs::remove_file(path)),
            Err(Errno::NOENT) => {}
            Err(_) => socket = None,
        }
    }
    // Without a private place, nobody listens.
    let socket = socket.filter(|path| {
        let private = path.parent().map(server::private_dir);
        private.is_some_and(|made| made.is_ok())
    });
    let mut args: Vec<OsString> = Vec::new();
    if let Some(path) = socket {
        args.extend(["--listen".into(), path.into(), "--".into()]);
    }
    args.extend(paths.into_iter().map(PathBuf::into_os_string));
    let program = Program {
        name: title(word),
        script: Some(exec(editor)),
        args,
    };
    launch(one, spot, &program, dir)?;
    if let Some(path) = socket {
        // The next files are for this one, and it does not listen yet.
        let start = Instant::now();
        while knock(path).is_err() && start.elapsed() < BIRTH {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}

/// Sends files to the nvim at the side, and the focus after them.
fn go_to(one: Multiplexer, nvim: &OsStr, socket: &Path, paths: &[PathBuf]) -> Result<(), Text> {
    let run = |args: &[&OsStr]| {
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(exec(nvim)).arg("ferruxe");
        command
            .args(["--headless", "--server"])
            .arg(socket)
            .args(args);
        let output = answer(command).map_err(|e| explain(&e))?;
        let output = output.ok_or("beside-silent")?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let text = Text::new("beside-failed").with("name", "nvim");
        Err(text.with("why", complaint(&output)))
    };
    let variable = format!("${}", one.pane_variable());
    let place = run(&["--remote-expr".as_ref(), variable.as_ref()])?;
    let mut args = vec![OsStr::new("--remote")];
    args.extend(paths.iter().map(|path| path.as_os_str()));
    run(&args)?;
    let place = place.trim_ascii();
    let is_place = |b: &u8| b.is_ascii_alphanumeric() || b"%-_".contains(b);
    if place.is_empty() || place[0] == b'-' || !place.iter().all(is_place) {
        return Ok(());
    }
    for words in focus(one, OsStr::from_bytes(place)) {
        ask(&words).map_err(|why| {
            let text = Text::new("beside-failed").with("name", one.name());
            text.with("why", why)
        })?;
    }
    Ok(())
}

/// What a command says, or nothing if it takes too long.
pub(crate) fn answer(mut command: Command) -> io::Result<Option<Output>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > ANSWER {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    if let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) {
        out.take(4096).read_to_end(&mut stdout)?;
        err.take(4096).read_to_end(&mut stderr)?;
    }
    Ok(Some(Output {
        status,
        stdout,
        stderr,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x06_the_program_of_an_editor() {
        for (editor, program) in [
            ("nvim", "nvim"),
            ("  /opt/x/nvim -u NONE", "/opt/x/nvim"),
            ("'nvim' -p", "nvim"),
            ("vim -c nvim", "vim"),
            ("", ""),
        ] {
            assert_eq!(first_word(OsStr::new(editor)), program, "{editor}");
        }
    }

    #[test]
    fn x03_the_name_of_a_tab_is_only_a_name() {
        for (program, name) in [
            ("/usr/bin/zsh", "zsh"),
            ("nvim", "nvim"),
            ("/x/#(touch y)", "touchy"),
            ("--session", "session"),
            ("ñ", "ferruxe"),
        ] {
            assert_eq!(title(OsStr::new(program)), name);
        }
    }
}
