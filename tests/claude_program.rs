//! Section 15: `:claude` in the real program. Claude Code, zellij and the rest
//! are scripts that leave what they get in a file. Nothing leaves the
//! temporary directory: `confine` is set.

#[path = "common/client.rs"]
mod client;
mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use client::Client;
use common::session::Session;
use rustix::process::Signal;
use serde_json::{Value, json};

/// Leaves its name, its directory and its arguments, one per line, and then
/// runs what comes after `--` or `-h`, as the real ones do.
const FAKE: &str = r#"#!/bin/sh
{ echo "== ${0##*/}"; pwd; for word in "$@"; do printf '%s\n' "$word"; done; } >> "$HOME/calls"
case "${0##*/}" in
    zellij) while [ "$1" != -- ]; do shift; done; shift; exec "$@" ;;
    tmux)
        [ ! -e "$HOME/roto" ] || exit 7
        if [ "$1" = -L ]; then
            # Without what comes after the last `;`.
            shift 5; n=$(($# - 4)); i=0
            for word in "$@"; do
                i=$((i + 1)); [ $i -le $n ] || break
                [ $i -gt 1 ] || set --
                set -- "$@" "$word"
            done
            export TMUX=x,1,0
        else
            shift 2
        fi
        exec "$@" ;;
    screen) [ "$2" != screen ] || { shift 4; exec "$@"; } ;;
    foot) while [ "$1" != -e ]; do shift; done; shift; exec "$@" ;;
    mio) exec "$@" ;;
esac
"#;

struct Program {
    s: Session,
}

impl Program {
    /// `programs` are those installed, besides the shell and its tools.
    fn new(programs: &[&str], env: &[(&str, &str)], config: &str) -> Self {
        let mut all = vec![
            // Nothing else: this machine may have the real ones.
            ("PATH", "@/un sitio"),
            ("XDG_RUNTIME_DIR", "@/run"),
        ];
        all.extend(env);
        let exe = Path::new(env!("CARGO_BIN_EXE_ferruxe"));
        let s = Session::with(exe, &["--config", "../conf/config.toml"], &all, |dir| {
            let home = dir.parent().unwrap();
            for made in ["un sitio", "run", "conf"] {
                fs::create_dir(home.join(made)).unwrap();
            }
            for name in programs {
                let path = home.join("un sitio").join(name);
                fs::write(&path, FAKE).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            // What the tests themselves need to start it.
            let path = std::env::var_os("PATH").unwrap();
            let setsid = std::env::split_paths(&path).map(|dir| dir.join("setsid"));
            let setsid = setsid.into_iter().find(|file| file.exists()).unwrap();
            symlink(setsid, home.join("un sitio/setsid")).unwrap();
            let limit = home.to_str().unwrap();
            let config = format!("[behavior]\nconfine = \"{limit}\"\n{config}");
            fs::write(home.join("conf/config.toml"), config).unwrap();
            fs::write(dir.join("primero"), "").unwrap();
        });
        s.shows("primero");
        Self { s }
    }

    fn sockets(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(self.s.home.join("run/ferruxe"));
        entries
            .into_iter()
            .flatten()
            .map(|e| e.unwrap().path())
            .collect()
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.s.home.join("calls")).unwrap_or_default()
    }

    /// Sends keys and waits for what they show.
    fn says(&mut self, keys: &str, text: &str) {
        self.s.output.lock().unwrap().clear();
        self.s.keys(keys);
        self.s.shows(text);
    }

    fn claude_dir(&self) -> PathBuf {
        self.s.home.join(".local/state/ferruxe/claude")
    }

    /// The words that Claude Code got.
    fn words(&self) -> Vec<String> {
        self.s
            .wait_for("claude", |_| self.calls().contains("== claude\n"));
        // It writes them all at once, but not in one go.
        self.s
            .wait_for("its words", |_| self.calls().contains("--plugin-dir\n"));
        std::thread::sleep(Duration::from_millis(50));
        let calls = self.calls();
        let (_, last) = calls.rsplit_once("== claude\n").unwrap();
        last.lines().map(String::from).collect()
    }
}

#[test]
fn k01_without_asking_for_it_there_is_nothing() {
    let mut p = Program::new(&["claude", "zellij"], &[("ZELLIJ", "0")], "");
    p.s.keys("j:marks\rma");
    p.says(":claude off\r", "Claude no estaba conectado");
    assert!(!p.s.home.join("run/ferruxe").exists());
    assert!(!p.claude_dir().exists() && p.calls().is_empty());
    p.s.keys("ZZ");
    assert!(p.s.end().success());
    assert!(!p.s.home.join("run/ferruxe").exists());
    assert!(!p.s.state().contains("claude = true"), "{}", p.s.state());
}

#[test]
fn k01_on_listens_and_off_puts_the_client_out() {
    let mut p = Program::new(&[], &[], "");
    // Claude Code is not needed to listen.
    p.says(":claude on\r", "Anthropic");
    p.says("s", "Claude puede conectarse");
    let sockets = p.sockets();
    let [socket] = sockets.as_slice() else {
        panic!("{sockets:?}")
    };
    let mut client = Client::connect(socket);
    p.s.shows("Claude  ");
    client.ask(1, "state", json!({}));
    let state = client.read().unwrap();
    assert_eq!(state["ok"]["mode"], "normal", "{state}");
    p.says(":claude off\r", "Claude desconectado");
    assert!(client.read().is_none());
    assert!(p.sockets().is_empty());
    // And again, one after another.
    p.s.keys(":claude on\r:claude off\r:claude on\r");
    p.s.wait_for("the last one", |_| p.sockets().len() == 1);
    std::thread::sleep(Duration::from_millis(200));
    let sockets = p.sockets();
    assert_eq!(sockets.len(), 1);
    let mut client = Client::connect(&sockets[0]);
    client.ask(1, "state", json!({}));
    assert!(client.read().unwrap()["ok"].is_object());
}

#[test]
fn k02_the_socket_goes_with_the_program() {
    for signal in [None, Some(Signal::TERM), Some(Signal::HUP)] {
        let mut p = Program::new(&[], &[], "");
        p.says(":claude on\r", "Anthropic");
        p.says("s", "Claude puede conectarse");
        assert_eq!(p.sockets().len(), 1);
        match signal {
            None => p.s.keys("ZQ"),
            Some(signal) => p.s.signal(signal),
        }
        p.s.end();
        assert!(p.sockets().is_empty(), "{signal:?}");
        // The answer does not wait for the end of the session.
        assert!(p.s.state().contains("claude = true"), "{signal:?}");
    }
}

#[test]
fn k17_claude_code_gets_its_options_wherever_it_opens() {
    let open = "[claude]\nopen = \"mio %s\"\n";
    let all: &[(&str, &str)] = &[
        ("ZELLIJ", "0"),
        ("TMUX", "x,1,0"),
        ("TERMINAL", "foot -a b"),
    ];
    let programs = ["claude", "zellij", "tmux", "foot", "mio"];
    let haiku = "[claude]\nmodel = \"haiku\"\n";
    for (config, env, name, first, model_wanted) in [
        (
            "",
            all,
            "zellij",
            "run --direction right --close-on-exit --name Claude --",
            None,
        ),
        (haiku, &all[1..], "tmux", "split-window -h", Some("haiku")),
        ("", &all[2..], "foot", "-a b -e", None),
        (open, all, "mio", "", None),
    ] {
        // Out of all of them, it would move into one if it could.
        let alone = ["claude", "foot"];
        let there = if name == "foot" {
            &alone[..]
        } else {
            &programs
        };
        let mut p = Program::new(there, env, config);
        p.says(":claude curso\r", "Anthropic");
        p.says("s", "abriendo Claude Code");
        let words = p.words();
        let calls = p.calls();
        let opener: Vec<&str> = calls
            .lines()
            .skip(2)
            .take_while(|w| *w != "/bin/sh")
            .collect();
        assert!(calls.starts_with(&format!("== {name}\n")), "{calls}");
        assert_eq!(opener.join(" "), first, "{calls}");

        let base = p.claude_dir();
        let work = base.join("work");
        assert_eq!(words[0], work.to_str().unwrap(), "never that of the pane");
        assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
        let after = |option: &str| {
            let at = words.iter().position(|w| w == option);
            &words[at.unwrap_or_else(|| panic!("{option}: {words:?}")) + 1]
        };
        assert_eq!(after("--tools"), "Skill");
        // Whichever Claude Code has, unless the configuration says.
        let model = words.iter().position(|w| w == "--model");
        assert_eq!(model.map(|at| words[at + 1].as_str()), model_wanted);
        assert_eq!(after("--allowedTools"), "mcp__ferruxe__*");
        assert_eq!(after("--settings"), r#"{"enableArtifact":false}"#);
        assert!(words.iter().any(|w| w == "--strict-mcp-config"));
        let servers: Value = serde_json::from_str(after("--mcp-config")).unwrap();
        let server = &servers["mcpServers"]["ferruxe"];
        assert_eq!(server["command"], env!("CARGO_BIN_EXE_ferruxe"));
        let socket = p.sockets().remove(0);
        assert_eq!(server["args"], json!(["mcp", "--socket", socket]));
        assert_eq!(servers["mcpServers"].as_object().unwrap().len(), 1);
        let plugin = Path::new(after("--plugin-dir"));
        assert_eq!(plugin, base.join("plugin"));
        for file in [".claude-plugin/plugin.json", "skills/cursillo/SKILL.md"] {
            let ours = fs::read(Path::new("claude").join(file)).unwrap();
            assert_eq!(fs::read(plugin.join(file)).unwrap(), ours);
        }
        assert_eq!(words.last().unwrap(), "/ferruxe:cursillo");
    }
}

#[test]
fn k17_screen_gets_a_short_command() {
    let inside = [("STY", "1.x"), ("TMUX", "x,1,0"), ("ZELLIJ", "0")];
    let config = "[claude]\nmultiplexer = \"screen\"\n";
    let programs = ["claude", "screen", "tmux", "zellij"];
    for (env, config) in [(&inside[..1], ""), (&inside[..], config)] {
        let mut p = Program::new(&programs, env, config);
        p.says(":claude curso\r", "Anthropic");
        p.says("s", "abriendo Claude Code");
        let words = p.words();
        assert_eq!(words[0], p.claude_dir().join("work").to_str().unwrap());
        assert_eq!(words.last().unwrap(), "/ferruxe:cursillo");
        let calls = p.calls();
        let steps: Vec<Vec<&str>> = calls
            .split("== screen\n")
            .skip(1)
            .map(|step| {
                step.lines()
                    .skip(1)
                    .take_while(|l| !l.starts_with("=="))
                    .collect()
            })
            .collect();
        let script = p.claude_dir().join(format!("open-{}.sh", p.s.pid()));
        let script = script.to_str().unwrap();
        assert_eq!(steps[0], ["-X", "split", "-v"]);
        assert_eq!(steps[1], ["-X", "focus", "right"]);
        assert_eq!(
            steps[2],
            ["-X", "screen", "-t", "Claude", "/bin/sh", script]
        );
        assert!(!calls.contains("== tmux") && !calls.contains("== zellij"));
        p.says(":claude off\r", "Claude desconectado");
        assert!(!Path::new(script).exists());
    }
}

#[test]
fn k17_with_nowhere_to_open_it_the_command_is_shown() {
    let mut p = Program::new(&["claude"], &[], "");
    p.says(":claude\r", "Anthropic");
    p.says("s", "En otra terminal");
    p.s.shows("open-");
    assert_eq!(p.sockets().len(), 1);
    assert!(p.calls().is_empty());
    let script = p.claude_dir().join(format!("open-{}.sh", p.s.pid()));
    let run = std::process::Command::new("sh")
        .arg(&script)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &p.s.home)
        .stdin(std::process::Stdio::null())
        .status();
    assert!(run.unwrap().success());
    let words = p.words();
    assert_eq!(words[0], p.claude_dir().join("work").to_str().unwrap());
    assert_eq!(
        words.last().unwrap(),
        p.claude_dir().join("plugin").to_str().unwrap()
    );
    p.says("q:claude off\r", "Claude desconectado");
    assert!(!script.exists());
}

#[test]
fn k17_what_cannot_be_opened_is_explained() {
    // It is not installed.
    let mut p = Program::new(&["zellij"], &[("ZELLIJ", "0")], "");
    p.says(":claude\r", "Anthropic");
    p.says("s", "instala Claude Code");
    assert!(p.sockets().is_empty() && p.calls().is_empty());
    // There is nowhere to listen.
    let mut p = Program::new(&["claude"], &[("XDG_RUNTIME_DIR", "")], "");
    p.says(":claude on\r", "Anthropic");
    p.says("s", "XDG_RUNTIME_DIR");
    // The program that opens it fails.
    let config = "[claude]\nopen = \"exit 3; %s\"\n";
    let mut p = Program::new(&["claude"], &[], config);
    p.says(":claude\r", "Anthropic");
    p.says("s", "no se pudo abrir");
    assert_eq!(p.sockets().len(), 1, "it can still be connected by hand");
}

#[test]
fn k18_the_first_time_it_asks() {
    let mut p = Program::new(&["claude", "zellij"], &[("ZELLIJ", "0")], "");
    for _ in 0..2 {
        p.says(":claude\r", "Anthropic");
        p.s.keys("n");
        p.says(":pwd\r", "/d");
        assert!(p.sockets().is_empty() && p.calls().is_empty());
        assert!(!p.s.state().contains("claude = true"));
    }
    p.says(":claude\r", "Anthropic");
    p.says("s", "abriendo Claude Code");
    p.words();
    p.s.wait_for("the answer", |s| s.state().contains("claude = true"));
    // Not again.
    p.says(":claude off\r", "Claude desconectado");
    p.says(":claude on\r", "Claude puede conectarse");
}

/// Out of any multiplexer, ferruxe goes on in one with all that it had.
#[test]
fn k23_claude_brings_a_multiplexer_if_there_is_none() {
    let mut p = Program::new(&["claude", "tmux"], &[("TERMINAL", "foot")], "");
    p.s.keys(":mkdir dentro\r");
    p.s.wait_for("the directory", |s| s.home.join("d/dentro").exists());
    p.s.shows("dentro");
    p.says("ggl:pwd\r", "ntro");
    p.says(":claude curso\r", "Anthropic");
    // There is something to undo.
    p.says("s", "cambia de panel");
    let words = p.words();
    assert_eq!(words.last().unwrap(), "/ferruxe:cursillo");
    let calls = p.calls();
    let started: Vec<&str> = calls.lines().skip(2).take(6).collect();
    let name = format!("ferruxe-{}", p.s.pid());
    let exe = env!("CARGO_BIN_EXE_ferruxe");
    assert_eq!(started, ["-L", &name, "new-session", "-n", "ferruxe", exe]);
    // The configuration of the command line, wherever it is started from.
    let config = p.s.home.join("conf/config.toml");
    assert!(calls.contains(&format!("--config\n{}\n", config.display())));
    assert!(calls.contains("split-window\n-h\n"), "{calls}");
    // The same place, and what it left has been taken.
    // Only the letters that change are drawn.
    p.says(":pwd\r", "ntro");
    p.s.keys("hu");
    p.s.wait_for("undoing", |s| !s.home.join("d/dentro").exists());
    let left = fs::read_dir(p.claude_dir()).unwrap();
    let left: Vec<_> = left.map(|e| e.unwrap().file_name()).collect();
    assert!(
        left.iter()
            .all(|n| !n.to_string_lossy().starts_with("moving")),
        "{left:?}"
    );
    assert_eq!(p.sockets().len(), 1);
    p.s.keys("ZZ");
    assert!(p.s.end().success());
    assert!(p.sockets().is_empty());
    assert!(p.s.state().contains("/d\""), "{}", p.s.state());
}

#[test]
fn k23_if_the_multiplexer_fails_nothing_is_lost() {
    let mut p = Program::new(&["claude", "tmux"], &[], "");
    fs::write(p.s.home.join("roto"), "").unwrap();
    let file = p.s.home.join("d/primero");
    p.s.keys("dd");
    p.s.wait_for("the trash", |_| !file.exists());
    p.says(":claude\r", "Anthropic");
    p.says("s", "tmux no ha podido abrirse");
    // The next best thing.
    p.s.shows("En otra terminal");
    p.s.keys("qu");
    p.s.wait_for("the file", |_| file.exists());
    let calls = p.calls();
    assert_eq!(calls.matches("== tmux").count(), 1, "{calls}");
    // It does not insist.
    p.says(":claude\r", "En otra terminal");
    assert_eq!(p.calls(), calls);
}

/// Whoever is choosing a file for another program, or has said where, stays.
#[test]
fn k23_some_do_not_move() {
    let config = "[claude]\nopen = \"mio %s\"\n";
    let mut p = Program::new(&["claude", "tmux", "mio"], &[], config);
    p.says(":claude\r", "Anthropic");
    p.says("s", "abriendo Claude Code");
    p.words();
    assert!(!p.calls().contains("== tmux"));
    // Only listening needs no side.
    let mut p = Program::new(&["claude", "tmux"], &[], "");
    p.says(":claude on\r", "Anthropic");
    p.says("s", "Claude puede conectarse");
    assert!(p.calls().is_empty());
}
