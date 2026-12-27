//! Section 17: at the side and in a multiplexer, in the real program. The
//! multiplexers and nvim are scripts that leave what they get in a file.
//! The real ones are in `multiplexers_real.rs`.

mod common;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use common::session::Session;

/// Leaves its name and its words, and then does what the test wants: there may
/// be a script for each one.
const FAKE: &str = r#"#!/bin/sh
name=${0##*/}
{ printf '%s\0' "$name" "$@"; printf '\036\n'; } >> "$HOME/calls"
PATH=/usr/bin:/bin
[ ! -e "$HOME/$name.guion" ] || . "$HOME/$name.guion"
case "$name $1" in
    "tmux display-message") echo "$MY_TTY" ;;
esac
"#;

/// Says which terminal this is, as the multiplexers do.
const START: &str = r#"MY_TTY=$(/usr/bin/tty); export MY_TTY
[ "$TUIOS_PANE_TTY" != own ] || TUIOS_PANE_TTY=$MY_TTY
exec "$0" "$@""#;

const TUIOS: &[(&str, &str)] = &[("TUIOS_PANE_TTY", "own"), ("TUIOS_PANE_ID", "id-1")];
const ZELLIJ: &[(&str, &str)] = &[("ZELLIJ", "0"), ("ZELLIJ_PANE_ID", "3")];
const TMUX: &[(&str, &str)] = &[("TMUX", "/x,1,0"), ("TMUX_PANE", "%7")];
const NOBODY: &[(&str, &str)] = &[];
const SCREEN: &[(&str, &str)] = &[("STY", "12.x")];
const ALL: [&str; 3] = ["tuios", "zellij", "tmux"];

struct Program {
    s: Session,
}

impl Program {
    /// `programs` are those installed, besides what the system has.
    fn new(programs: &[&str], env: &[(&str, &str)], config: &str) -> Self {
        Self::with(programs, env, config, &[], |dir| {
            fs::write(dir.join("primero"), "").unwrap();
        })
    }

    fn with(
        programs: &[&str],
        env: &[(&str, &str)],
        config: &str,
        options: &[&str],
        fill: impl FnOnce(&Path),
    ) -> Self {
        let mut all = vec![
            // Nothing else: this machine has the real ones.
            ("PATH", "@/bin"),
            ("XDG_RUNTIME_DIR", "@/run"),
            ("SHELL", "/bin/sh"),
        ];
        all.extend(env);
        let exe = env!("CARGO_BIN_EXE_ferruxe");
        let mut args = vec!["-c", START, exe, "--config", "../conf/config.toml"];
        args.extend(options);
        let s = Session::with(Path::new("/bin/sh"), &args, &all, |dir| {
            let home = dir.parent().unwrap();
            for made in ["bin", "run", "conf"] {
                fs::create_dir(home.join(made)).unwrap();
            }
            for name in programs {
                let path = home.join("bin").join(name);
                fs::write(&path, FAKE).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            let path = std::env::var_os("PATH").unwrap();
            let mut setsid = std::env::split_paths(&path).map(|dir| dir.join("setsid"));
            let setsid = setsid.find(|file| file.exists()).unwrap();
            symlink(setsid, home.join("bin/setsid")).unwrap();
            let limit = home.to_str().unwrap();
            let config = config.replace("[behavior]\n", "");
            let config = format!("[behavior]\nconfine = \"{limit}\"\n{config}");
            fs::write(home.join("conf/config.toml"), config).unwrap();
            fill(dir);
        });
        // `fill` leaves a file with this name.
        s.shows("primero");
        Self { s }
    }

    fn home(&self, name: &str) -> PathBuf {
        self.s.home.join(name)
    }

    /// What a fake does besides telling.
    fn guion(&self, name: &str, script: &str) {
        fs::write(self.home(&format!("{name}.guion")), script).unwrap();
    }

    /// Every call, with the name first. Not the questions about the terminal.
    fn calls(&self) -> Vec<Vec<OsString>> {
        let all = fs::read(self.home("calls")).unwrap_or_default();
        let calls = all.split_inclusive(|b| *b == 0x1e);
        calls
            .filter_map(|call| {
                let words = call.strip_suffix(b"\0\x1e")?;
                let words = words.strip_prefix(b"\n").unwrap_or(words);
                let words = words.split(|b| *b == 0);
                Some(words.map(|w| OsString::from_vec(w.to_vec())).collect())
            })
            .filter(|call: &Vec<OsString>| call.get(1).is_none_or(|w| w != "display-message"))
            .collect()
    }

    fn wait_calls(&self, n: usize) -> Vec<Vec<OsString>> {
        self.s.wait_for("the calls", |_| self.calls().len() >= n);
        self.calls()
    }

    /// Sends keys and waits for what they show.
    fn says(&mut self, keys: &str, text: &str) {
        self.s.output.lock().unwrap().clear();
        self.s.keys(keys);
        self.s.shows(text);
    }

    /// Time for something that should not happen.
    fn calm(&self) {
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn text(words: &[OsString]) -> Vec<String> {
    let text = |w: &OsString| w.to_string_lossy().into_owned();
    words.iter().map(text).collect()
}

const SHELL_ON: &str = "[behavior]\nshell = true\n";

#[test]
fn x03_a_shell_at_the_side_or_in_a_tab() {
    for (env, beside, tab) in [
        (
            TUIOS,
            "tuios split-window right --cwd @ -- ",
            "tuios new-window sh --workspace new --cwd @ -- ",
        ),
        (
            ZELLIJ,
            "zellij run --direction right --close-on-exit --cwd @ -- ",
            "zellij action new-tab --name sh --close-on-exit --cwd @ -- ",
        ),
        (
            TMUX,
            "tmux split-window -h -t %7 -c @ ",
            "tmux new-window -n sh -c @ ",
        ),
    ] {
        let mut p = Program::new(&ALL, env, SHELL_ON);
        p.s.keys(",t");
        p.wait_calls(1);
        p.s.keys(",T");
        let calls = p.wait_calls(2);
        let dir = p.home("d");
        let path = p.home("bin");
        for (call, wanted) in calls.iter().zip([beside, tab]) {
            let wanted = wanted.replace('@', dir.to_str().unwrap());
            let run = format!("/usr/bin/env PATH={} /bin/sh", path.display());
            assert_eq!(text(call).join(" "), wanted + &run);
        }
        // ferruxe goes on.
        p.s.keys("ZQ");
        assert!(p.s.end().success());
    }
}

#[test]
fn x03_outside_and_in_screen_the_terminal_of_always() {
    // The variables of one that is further out are of no use.
    let far = [("TUIOS_PANE_TTY", "/dev/pts/none"), ("TUIOS_PANE_ID", "x")];
    for env in [NOBODY, SCREEN, &far] {
        let env = [env, &[("TERMINAL", "mio")]].concat();
        let mut p = Program::new(&["tuios", "zellij", "tmux", "mio"], &env, SHELL_ON);
        p.s.keys(",t");
        p.wait_calls(1);
        p.s.keys(",T");
        assert_eq!(p.wait_calls(2), [["mio"], ["mio"]]);
    }
    // One that is not the terminal of this ferruxe.
    let env = [TMUX, &[("TERMINAL", "mio")]].concat();
    let mut p = Program::new(&["tmux", "mio"], &env, SHELL_ON);
    p.guion("tmux", "MY_TTY=/dev/pts/none");
    p.s.keys(",t");
    assert_eq!(p.wait_calls(1), [["mio"]]);
}

#[test]
fn x08_shells_at_the_side_are_shells() {
    for keys in [",t", ",T"] {
        let mut p = Program::new(&ALL, TUIOS, "");
        p.says(keys, "shell = true");
        p.calm();
        assert!(p.calls().is_empty());
    }
}

#[test]
fn x03_the_multiplexer_says_why_not() {
    let mut p = Program::new(&ALL, TUIOS, SHELL_ON);
    p.guion(
        "tuios",
        "echo; printf 'no hay \\033[31msitio\\n' >&2; echo otra >&2; exit 3",
    );
    p.says(",t", "tuios no lo ha abierto: no hay");
    assert!(!p.s.output().contains("\x1b[31msitio"));
    p.guion("tuios", "exit 3");
    p.says(",T", "tuios no lo ha abierto: código 3");
}

#[test]
fn x20_nobody_is_asked_until_it_is_needed() {
    for env in [TUIOS, ZELLIJ, TMUX] {
        let mut p = Program::new(&ALL, env, SHELL_ON);
        p.s.keys("jkyy:pwd\r");
        p.calm();
        assert!(!p.home("calls").exists());
        p.s.keys("ZQ");
        assert!(p.s.end().success());
        assert!(!p.home("calls").exists());
    }
}

// Used from the next steps on.
#[allow(dead_code)]
fn run(words: &[OsString]) -> Vec<u8> {
    let _ = OsStr::from_bytes(b"");
    Command::new(&words[0])
        .args(&words[1..])
        .output()
        .unwrap()
        .stdout
}
