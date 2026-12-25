//! Moving ferruxe into a multiplexer, so that Claude Code has where to open at
//! the side.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::thread;
use std::{fs, io};

use rustix::process::{Pid, Signal, kill_process};
use signal_hook::consts::{SIGHUP, SIGTERM};
use signal_hook::iterator::Signals;

use super::open::{Multiplexer, Start, write};
use crate::app::ending;
use crate::core::Luggage;
use crate::i18n::Text;
use crate::ops::explain;

/// Where the ferruxe of before leaves what it had. Whoever has it does not
/// start more multiplexers.
const MARK: &str = "FERRUXE_MOVED_FROM";

/// Whether another ferruxe started the multiplexer of this one.
pub fn has_moved() -> bool {
    std::env::var_os(MARK).is_some()
}

/// What the ferruxe of before had, if this one goes on with it. Only once.
pub fn arrive(base: &Path) -> Option<(Luggage, Start)> {
    let file = std::env::var_os(MARK).map(PathBuf::from)?;
    // Whoever comes later inherits the variable, but not the file.
    if file.parent() != Some(base) {
        return None;
    }
    let text = fs::read_to_string(&file).ok()?;
    let _ = fs::remove_file(&file);
    let (course, luggage) = serde_json::from_str(&text).ok()?;
    Some((luggage, if course { Start::Course } else { Start::Open }))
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

/// The words that start one with a program in it. It ends with the program,
/// and if its window is closed, so does the program: nobody would see it.
/// `None` if a word cannot be said to it.
fn command(one: Multiplexer, name: &str, program: &[OsString]) -> Option<Vec<OsString>> {
    let words = |text: &str| text.split(' ').map(OsString::from).collect::<Vec<_>>();
    Some(match one {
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
            // It gives itself a name: with `--session`, it would look for one
            // that is there already.
            let mut out = words("zellij --layout-string");
            out.push(layout.into());
            // Locked, all the keys are for ferruxe: `Ctrl-q` would close it all.
            out.extend(words(
                "options --default-mode locked --on-force-close quit \
                 --session-serialization false --show-startup-tips false \
                 --show-release-notes false --show-setup-screen false",
            ));
            out
        }
        Multiplexer::Tmux => {
            // A server of its own: another would have another environment.
            let mut out = words(&format!("tmux -L {name} new-session -n ferruxe"));
            out.extend(program.iter().map(|word| {
                // At the end of a word, it would separate commands.
                match word.as_bytes().strip_suffix(b";") {
                    Some(start) => OsString::from_vec([start, b"\\;"].concat()),
                    None => word.clone(),
                }
            }));
            out.extend(words("; set destroy-unattached on"));
            out
        }
        Multiplexer::Screen => {
            let mut out = words(&format!("screen -S {name} /bin/sh -c"));
            out.push("screen -X autodetach off; exec \"$@\"".into());
            out.push("ferruxe".into());
            out.extend_from_slice(program);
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

/// Goes on in a multiplexer, with another ferruxe that has all of this one,
/// until it ends. The error is for the user, that is still here.
pub fn run(
    one: Multiplexer,
    base: &Path,
    luggage: &Luggage,
    start: Start,
    options: &[OsString],
) -> Result<(), Text> {
    let failed = |why: Text| {
        let text = Text::new("multiplexer-failed");
        text.with("name", one.name()).with("why", why)
    };
    let broken = |e: io::Error| failed(explain(&e));
    let exe = std::env::current_exe().map_err(broken)?;
    if !exe.exists() {
        return Err("claude-updated".into());
    }
    let mut program = vec![exe.into()];
    program.extend_from_slice(options);
    let id = std::process::id();
    let words = command(one, &format!("ferruxe-{id}"), &program);
    let mut words = words.ok_or_else(|| broken(io::ErrorKind::InvalidInput.into()))?;
    if one == Multiplexer::Zellij {
        let help = Command::new(&words[0]).args(["options", "--help"]).output();
        let help = help.map_err(broken)?.stdout;
        leave_unknown(&mut words, &String::from_utf8_lossy(&help));
    }

    let text = serde_json::to_string(&(start == Start::Course, luggage))
        .map_err(|_| broken(io::ErrorKind::InvalidData.into()))?;
    let file = base.join(format!("moving-{id}.json"));
    write(&file, text.as_bytes(), 0o600).map_err(broken)?;
    let result = attend(&words, &file).map_err(broken);
    // It is still there if nobody arrived.
    let nobody = fs::remove_file(&file).is_ok();
    match result? {
        status if nobody => Err(failed(ending(status))),
        _ => Ok(()),
    }
}

/// Waits for the end of a program that has the terminal.
fn attend(words: &[OsString], file: &Path) -> io::Result<ExitStatus> {
    let mut signals = Signals::new([SIGTERM, SIGHUP])?;
    let handle = signals.handle();
    let mut child = Command::new(&words[0])
        .args(&words[1..])
        .env(MARK, file)
        .spawn()?;
    // Whoever ends this one wants to end the other.
    let pid = Pid::from_child(&child);
    let waiter = thread::spawn(move || {
        for _ in signals.forever() {
            let _ = kill_process(pid, Signal::TERM);
        }
    });
    let status = child.wait();
    handle.close();
    let _ = waiter.join();
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k23_the_words_of_ferruxe_are_kept() {
        let program = ["/a b/ferruxe", "x;", "c\"d\\e\n"].map(OsString::from);
        let words = |one| command(one, "ferruxe-1", &program).unwrap();
        let tmux = words(Multiplexer::Tmux);
        let start = ["tmux", "-L", "ferruxe-1", "new-session", "-n", "ferruxe"];
        assert_eq!(tmux[..6], start);
        assert_eq!(tmux[6..9], ["/a b/ferruxe", "x\\;", "c\"d\\e\n"]);
        assert_eq!(tmux[9..], [";", "set", "destroy-unattached", "on"]);
        let screen = words(Multiplexer::Screen);
        assert_eq!(screen[screen.len() - 3..], program);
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
        assert!(command(Multiplexer::Zellij, "x", &strange).is_none());
        assert!(command(Multiplexer::Tmux, "x", &strange).is_some());
    }
}
