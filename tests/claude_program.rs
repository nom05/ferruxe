//! Section 15: `:claude` in the real program. Claude Code, zellij and the rest
//! are scripts that leave what they get in a file. Nothing leaves the
//! temporary directory: `confine` is set.

#[path = "common/client.rs"]
mod client;
mod common;

use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use client::Client;
use common::session::Session;
use rustix::process::Signal;
use serde_json::{Value, json};

/// Leaves its name, its directory and its arguments, one per line, and its
/// environment. Then it does what the test wants, or what it is told to run.
const FAKE: &str = r#"#!/bin/sh
{ echo "== ${0##*/}"; pwd; for word in "$@"; do printf '%s\n' "$word"; done; } >> "$HOME/calls"
case "${0##*/}" in
    claude)
        PATH=/usr/bin:/bin
        env > "$HOME/env"
        [ ! -e "$HOME/guion" ] || . "$HOME/guion" ;;
    mio) exec "$@" ;;
esac
"#;

/// Where the socket is. Nothing may trip over such a name.
const RUN: &str = "a 'run' \"d\\ $x";

struct Program {
    s: Session,
}

impl Program {
    /// `programs` are those installed, besides the shell and its tools.
    fn new(programs: &[&str], env: &[(&str, &str)], config: &str) -> Self {
        let run = format!("@/{RUN}");
        let mut all = vec![
            // Nothing else: this machine may have the real ones.
            ("PATH", "@/un sitio"),
            ("XDG_RUNTIME_DIR", &run),
        ];
        all.extend(env);
        let exe = Path::new(env!("CARGO_BIN_EXE_ferruxe"));
        let s = Session::with(exe, &["--config", "../conf/config.toml"], &all, |dir| {
            let home = dir.parent().unwrap();
            for made in ["un sitio", RUN, "conf"] {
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
        let entries = fs::read_dir(self.s.home.join(RUN).join("ferruxe"));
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
    assert!(!p.s.home.join(RUN).join("ferruxe").exists());
    assert!(!p.claude_dir().exists() && p.calls().is_empty());
    p.s.keys("ZZ");
    assert!(p.s.end().success());
    assert!(!p.s.home.join(RUN).join("ferruxe").exists());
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

/// Stands for a tmux: what it is given goes on in the same terminal.
const MOVES_IN: &str = r#"#!/bin/sh
[ "$1" = new-session ] || exit 0
[ ! -e "$HOME/no cabe" ] || { echo "no cabe" >&2; exit 1; }
shift 5
TMUX=/x,1,0 TMUX_PANE=%1 exec "$@"
"#;

/// What comes after an option each time that Claude Code has been opened.
fn given(p: &Program, option: &str) -> Vec<Option<String>> {
    let calls = p.calls();
    let each = calls.split("== claude\n").skip(1).map(|call| {
        let mut words = call.lines().skip_while(|word| *word != option);
        words.nth(1).map(String::from)
    });
    each.collect()
}

fn with_tmux(config: &str) -> Program {
    let p = Program::new(&["claude"], &[], config);
    let path = p.s.home.join("un sitio/tmux");
    fs::write(&path, MOVES_IN).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    // It is there until it is told to go, and says when that was.
    let guion = "trap 'echo fin >> \"$HOME/ends\"; exit 0' HUP TERM\necho LISTO\nwhile :; do sleep 0.05; done";
    fs::write(p.s.home.join("guion"), guion).unwrap();
    p
}

const HAIKU: &str = "[claude]\nmodel = \"haiku\"\n";

#[test]
fn x18_the_conversation_goes_on_in_the_other() {
    for spoken in [true, false] {
        let mut p = with_tmux(HAIKU);
        p.says(":claude\r", "Anthropic");
        p.says("s", "LISTO");
        // It never says which one it has: the hooks may be off.
        let _client = p.connected();
        if spoken {
            p.s.keys("hola\r");
        }
        // Out of the window, that keeps its place.
        p.says("\x17w", "NORMAL");
        std::thread::sleep(Duration::from_millis(300));
        p.says(":multiplexer\r", "Si se corta");
        p.s.wait_for("the second", |_| given(&p, "--plugin-dir").len() == 2);
        assert_eq!(fs::read_to_string(p.s.home.join("ends")).unwrap(), "fin\n");
        let ids = given(&p, "--session-id");
        let first = ids[0].clone().unwrap();
        let parts: Vec<usize> = first.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12]);
        assert_eq!(first.as_bytes()[14], b'4');
        let resumed = given(&p, "--resume");
        if spoken {
            assert_eq!((&ids[1], &resumed), (&None, &vec![None, Some(first)]));
        } else {
            // Claude Code has nothing of it.
            assert_eq!(resumed, [None, None]);
            assert_ne!(ids[1], Some(first));
        }
        // The keys are for the files, as they were.
        p.says(":pwd\r", "/d");
        p.s.keys("ZQ");
        assert!(p.s.end().success());
    }
}

#[test]
fn x18_if_it_cannot_be_the_conversation_comes_back() {
    let mut p = with_tmux(HAIKU);
    fs::write(p.s.home.join("no cabe"), "").unwrap();
    p.says(":claude\r", "Anthropic");
    p.says("s", "LISTO");
    let _client = p.connected();
    p.s.keys("hola\r\x17w");
    std::thread::sleep(Duration::from_millis(300));
    p.says(":multiplexer\r", "tmux no ha podido abrirse: no cabe");
    p.s.wait_for("the second", |_| given(&p, "--plugin-dir").len() == 2);
    assert_eq!(given(&p, "--resume")[1], given(&p, "--session-id")[0]);
}

const FIRST: &str = "11111111-1111-4111-8111-111111111111";
const LATER: &str = "22222222-2222-4222-8222-222222222222";

impl Program {
    /// As Claude Code does once it has started.
    fn connected(&self) -> Client {
        let all = self.sockets();
        let socket = all.iter().find(|file| file.extension().unwrap() == "sock");
        Client::connect(socket.unwrap())
    }

    /// The command that Claude Code runs when a conversation begins.
    fn hook(&self) -> String {
        let settings = given(self, "--settings")[0].clone().unwrap();
        let settings: Value = serde_json::from_str(&settings).unwrap();
        let hook = &settings["hooks"]["SessionStart"][0]["hooks"][0];
        assert_eq!(hook["type"], "command");
        hook["command"].as_str().unwrap().to_string()
    }

    /// Runs it with what Claude Code would give it. It has nothing to say: it
    /// would be for Claude.
    fn begins(&self, said: &str) {
        let mut child = Command::new("/bin/sh")
            .args(["-c", &self.hook()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(said.as_bytes()).unwrap();
        drop(input);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty() && output.stderr.is_empty());
    }

    /// A conversation begins, and maybe something has been said in it.
    fn talks(&self, id: &str, source: &str, spoken: bool) {
        let transcript = self.s.home.join(format!("{id}.jsonl"));
        if spoken {
            fs::write(&transcript, "{}\n").unwrap();
        }
        let said = json!({
            "session_id": id,
            "transcript_path": transcript,
            "hook_event_name": "SessionStart",
            "source": source,
        });
        self.begins(&said.to_string());
    }

    /// Moves with something typed and an `Enter`, and gives the number of the
    /// new conversation and that of the resumed one.
    fn moves(&mut self) -> [Option<String>; 2] {
        self.s.keys("hola\r\x17w");
        std::thread::sleep(Duration::from_millis(300));
        let fails = self.s.home.join("no cabe").exists();
        let end = if fails { "no cabe" } else { "Si se corta" };
        self.says(":multiplexer\r", end);
        self.s
            .wait_for("the second", |_| given(self, "--plugin-dir").len() == 2);
        ["--session-id", "--resume"].map(|option| given(self, option)[1].clone())
    }
}

#[test]
fn x22_the_conversation_of_now_goes_on() {
    // It is the same if it cannot move and Claude comes back here.
    for fails in [false, true] {
        for source in ["clear", "resume"] {
            let mut p = with_tmux(HAIKU);
            if fails {
                fs::write(p.s.home.join("no cabe"), "").unwrap();
            }
            p.says(":claude\r", "Anthropic");
            p.says("s", "LISTO");
            p.talks(FIRST, "startup", true);
            p.talks(LATER, source, true);
            assert_eq!(p.moves(), [None, Some(LATER.into())], "{source}");
        }
    }
}

#[test]
fn x22_what_is_not_understood_does_not_count() {
    let odd = json!({ "session_id": "--help", "transcript_path": "/" });
    for said in ["", "{", "[]", "{\"session_id\":\"x\"}", &odd.to_string()] {
        let mut p = with_tmux(HAIKU);
        p.says(":claude\r", "Anthropic");
        p.says("s", "LISTO");
        let _client = p.connected();
        p.begins(said);
        let first = given(&p, "--session-id")[0].clone();
        assert_eq!(p.moves(), [None, first], "{said}");
    }
}

#[test]
fn x22_what_the_hook_leaves_is_only_ours_and_goes_with_the_window() {
    for how in ["off", "ends", "quit"] {
        let mut p = with_tmux(HAIKU);
        if how == "ends" {
            fs::write(p.s.home.join("guion"), "echo LISTO; read -r _").unwrap();
        }
        p.says(":claude\r", "Anthropic");
        p.says("s", "LISTO");
        p.talks(FIRST, "startup", false);
        p.talks(LATER, "clear", true);
        let files = p.sockets();
        assert_eq!(files.len(), 2, "that of the socket and another: {files:?}");
        for file in &files {
            let mode = fs::metadata(file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{file:?}");
        }
        match how {
            "off" => p.says("\x17w:claude off\r", "Claude desconectado"),
            "ends" => p.says("\r", " NORMAL "),
            _ => {
                p.s.keys("\x17wZQ");
                p.s.end();
            }
        }
        p.s.wait_for("the end of its files", |_| p.sockets().is_empty());
    }
}

#[test]
fn x23_with_nothing_said_another_one_begins() {
    // Once it has begun, after `/clear` too, and before: in its welcome and
    // when it asks whether the folder is trusted there is neither hook nor tools.
    for begun in [&["startup"][..], &["startup", "clear"], &[]] {
        for order in [":claude\r", ":claude curso\r"] {
            let mut p = with_tmux(HAIKU);
            p.says(order, "Anthropic");
            p.says("s", "LISTO");
            let first = given(&p, "--session-id")[0].clone();
            for source in begun {
                p.talks(LATER, source, false);
            }
            let _client = (!begun.is_empty()).then(|| p.connected());
            let [new, resumed] = p.moves();
            assert_eq!(resumed, None, "{begun:?} {order}");
            assert!(new.is_some() && new != first && new.as_deref() != Some(LATER));
        }
    }
}

#[test]
fn x18_without_a_window_none_is_opened() {
    for listens in [false, true] {
        let mut p = with_tmux(HAIKU);
        if listens {
            p.says(":claude on\r", "Anthropic");
            p.says("s", "Claude puede conectarse");
        }
        p.says(":multiplexer\r", "Si se corta");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(p.sockets().len(), usize::from(listens), "{:?}", p.sockets());
        assert!(p.calls().is_empty());
        // Listening again does not take away the way back.
        if listens {
            p.says(":messages\r", "conectarse");
        }
    }
}

#[test]
fn x13_claude_is_not_cut_short() {
    let mut p = with_tmux(HAIKU);
    fs::write(
        p.s.home.join("guion"),
        "echo LISTO\nwhile :; do echo x; sleep 0.05; done",
    )
    .unwrap();
    p.says(":claude\r", "Anthropic");
    p.says("s", "LISTO");
    p.s.keys("\x17w");
    std::thread::sleep(Duration::from_millis(1800));
    p.says(":multiplexer\r", "mientras Claude trabaja");
    assert_eq!(given(&p, "--plugin-dir").len(), 1);
}

#[test]
fn k17_claude_code_gets_its_options_wherever_it_opens() {
    let open = "[claude]\nopen = \"mio %s\"\n";
    let haiku = "[claude]\nmodel = \"haiku\"\n";
    // Without a model in the configuration, ferruxe asks.
    for (config, keys, mind) in [
        ("", "s\r", [Some("sonnet"), Some("medium")]),
        ("", "sG\r", [None, None]),
        (haiku, "s", [Some("haiku"), None]),
        (open, "sjl\r", [Some("opus"), Some("high")]),
    ] {
        // Being inside of one of these makes no difference.
        let env = [("ZELLIJ", "0"), ("TMUX", "x,1,0"), ("TERMINAL", "mio")];
        let mut p = Program::new(&["claude", "mio", "zellij", "tmux"], &env, config);
        // Of when it had another name: there would be two.
        let old = p.claude_dir().join("plugin/skills/cursillo");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("SKILL.md"), "").unwrap();
        p.says(":claude curso\r", "Anthropic");
        p.s.keys(keys);
        let words = p.words();
        let calls = p.calls();
        let first = if config == open {
            "== mio\n"
        } else {
            "== claude\n"
        };
        assert!(calls.starts_with(first), "{calls}");
        assert!(!calls.contains("zellij") && !calls.contains("tmux"));

        let base = p.claude_dir();
        let work = base.join("work");
        assert_eq!(words[0], work.to_str().unwrap(), "never that of the pane");
        assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
        let after = |option: &str| {
            let at = words.iter().position(|w| w == option);
            &words[at.unwrap_or_else(|| panic!("{option}: {words:?}")) + 1]
        };
        assert_eq!(after("--tools"), "Skill");
        let given = ["--model", "--effort"].map(|option| {
            let at = words.iter().position(|w| w == option);
            at.map(|at| words[at + 1].as_str())
        });
        assert_eq!(given, mind, "{config} {keys}");
        assert_eq!(after("--allowedTools"), "mcp__ferruxe__*");
        let settings: Value = serde_json::from_str(after("--settings")).unwrap();
        let welcome = "Claude Code te ayudará con el uso de ferruxe\n\
                       Para leer lo dicho: Ctrl-o (q para salir). Más teclas: pregúntale";
        let mut wanted = json!({ "enableArtifact": false, "companyAnnouncements": [welcome] });
        // In a window of its own it does not move.
        if config != open {
            let hook = json!({ "type": "command", "command": p.hook() });
            wanted["hooks"] = json!({ "SessionStart": [{ "hooks": [hook] }] });
        }
        assert_eq!(settings, wanted);
        assert!(words.iter().any(|w| w == "--strict-mcp-config"));
        let servers: Value = serde_json::from_str(after("--mcp-config")).unwrap();
        let server = &servers["mcpServers"]["ferruxe"];
        assert_eq!(server["command"], env!("CARGO_BIN_EXE_ferruxe"));
        let socket =
            p.s.home
                .join(RUN)
                .join(format!("ferruxe/{}.sock", p.s.pid()));
        assert_eq!(server["args"], json!(["mcp", "--socket", socket]));
        assert_eq!(servers["mcpServers"].as_object().unwrap().len(), 1);
        let plugin = Path::new(after("--plugin-dir"));
        assert_eq!(plugin, base.join("plugin"));
        for file in [".claude-plugin/plugin.json", "skills/course/SKILL.md"] {
            let ours = fs::read(Path::new("claude").join(file)).unwrap();
            assert_eq!(fs::read(plugin.join(file)).unwrap(), ours);
        }
        assert!(!old.exists());
        assert_eq!(words.last().unwrap(), "/ferruxe:course");
    }
}

#[test]
fn k17_what_cannot_be_opened_is_explained() {
    // It is not installed.
    let mut p = Program::new(&["zellij"], &[("ZELLIJ", "0")], "");
    p.says(":claude\r", "Anthropic");
    p.says("s\r", "instala Claude Code");
    assert!(p.sockets().is_empty() && p.calls().is_empty());
    // There is nowhere to listen.
    let mut p = Program::new(&["claude"], &[("XDG_RUNTIME_DIR", "")], "");
    p.says(":claude on\r", "Anthropic");
    p.says("s", "XDG_RUNTIME_DIR");
    // The program that opens it fails.
    let config = "[claude]\nopen = \"exit 3; %s\"\n";
    let mut p = Program::new(&["claude"], &[], config);
    p.says(":claude\r", "Anthropic");
    p.says("s\r", "no se pudo abrir");
    assert_eq!(p.sockets().len(), 1, "it can still be connected by hand");
}

#[test]
fn k18_the_first_time_it_asks() {
    let mut p = Program::new(&["claude", "zellij"], &[("ZELLIJ", "0")], "");
    fs::write(p.s.home.join("guion"), "read -r _").unwrap();
    for _ in 0..2 {
        p.says(":claude\r", "Anthropic");
        p.s.shows("orden de shell");
        p.s.keys("n");
        p.says(":pwd\r", "/d");
        assert!(p.sockets().is_empty() && p.calls().is_empty());
        assert!(!p.s.state().contains("claude = true"));
    }
    p.says(":claude\r", "Anthropic");
    p.s.keys("s\r");
    p.words();
    p.s.wait_for("the answer", |s| s.state().contains("claude = true"));
    // What was picked is there at once too, and none of the two is lost.
    p.s.wait_for("the model", |s| {
        s.state().contains("claude_model = \"sonnet\"")
    });
    assert!(p.s.state().contains("claude = true"));
    // Not again.
    p.says("\x17h:claude off\r", "Claude desconectado");
    p.says(":claude on\r", "Claude puede conectarse");
}

// --- Section 16: the window ------------------------------------------------

/// Fixed at the right, where the files can be seen.
const PANEL: &str = "[claude]\nwindow = \"panel\"\n";

impl Program {
    /// With a Claude Code that does what `script` says, already open.
    fn doing(script: &str, env: &[(&str, &str)]) -> Self {
        let mut p = Self::new(&["claude"], env, PANEL);
        fs::write(p.s.home.join("guion"), script).unwrap();
        p.says(":claude\r", "Anthropic");
        p.s.keys("s\r");
        p
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.s.home.join(name)).unwrap_or_default()
    }

    fn leaves(&self, name: &str) -> String {
        self.s.wait_for(name, |_| self.file(name).ends_with('\n'));
        self.file(name)
    }
}

#[test]
fn k17_the_environment_is_that_of_the_window() {
    let outside = [
        ("TMUX", "x,1,0"),
        ("TMUX_PANE", "%1"),
        ("STY", "1.x"),
        ("ZELLIJ", "0"),
        ("ZELLIJ_SESSION_NAME", "x"),
        ("TERM_PROGRAM", "WezTerm"),
        ("TERM_PROGRAM_VERSION", "1"),
        ("KITTY_WINDOW_ID", "1"),
        ("LO_DEMAS", "sigue"),
    ];
    for color in ["truecolor", "no"] {
        let mut env = outside.to_vec();
        env.push(("COLORTERM", color));
        let p = Program::doing(
            "stty size > \"$HOME/size\"; sleep 0.2; stty size > \"$HOME/ya\"",
            &env,
        );
        p.leaves("ya");
        let env = p.file("env");
        let has = |line: &str| env.lines().any(|l| l == line);
        for line in [
            "TERM=xterm-256color",
            "CLAUDE_CODE_NO_FLICKER=1",
            "CLAUDE_CODE_DISABLE_MOUSE=1",
            "LO_DEMAS=sigue",
        ] {
            assert!(has(line), "{line}: {env}");
        }
        assert!(has(&format!(
            "PWD={}",
            p.claude_dir().join("work").display()
        )));
        assert_eq!(has("COLORTERM=truecolor"), color == "truecolor", "{env}");
        for (name, _) in &outside[..8] {
            assert!(!env.contains(&format!("{name}=")), "{name}: {env}");
        }
        // Its first size is already the good one.
        assert_eq!(p.file("size"), "11 34\n");
        assert_eq!(p.file("ya"), "11 34\n");
    }
}

#[test]
fn k17_closing_and_opening_at_once() {
    for _ in 0..5 {
        let script = "echo $$ >> \"$HOME/pids\"; echo DENTRO; read -r _";
        let mut p = Program::doing(script, &[]);
        p.s.shows("DENTRO");
        p.says("\x17h:claude off\r", "Claude desconectado");
        fs::remove_file(p.s.home.join("pids")).unwrap();
        // None of the first ones takes the last one away.
        p.says(
            ":claude\r\r:claude off\r:claude\r\r:claude off\r:claude\r\r",
            "DENTRO",
        );
        std::thread::sleep(Duration::from_millis(300));
        let pids = p.file("pids");
        let alive = pids.lines().filter(|pid| is_alive(pid)).count();
        assert_eq!((alive, p.sockets().len()), (1, 1), "{pids}");
        p.says("\r", " NORMAL ");
    }
}

#[test]
fn k37_it_goes_when_it_ends_well() {
    let mut p = Program::doing("echo DENTRO; read -r x; echo \"$x\" > \"$HOME/dicho\"", &[]);
    p.s.shows("DENTRO");
    assert_eq!(p.sockets().len(), 1);
    p.says("hola\r", " NORMAL ");
    assert_eq!(p.file("dicho"), "hola\n");
    p.s.wait_for("the end of the server", |_| p.sockets().is_empty());
    p.says(":pwd\r", "/d");
    // It can be opened again.
    p.says(":claude\r\r", "DENTRO");
    p.says("\r", " NORMAL ");
    p.s.keys("ZZ");
    assert!(p.s.end().success());
}

#[test]
fn k37_an_error_can_be_read() {
    let mut p = Program::doing("echo ADIOS; exit 3", &[]);
    p.s.shows("ADIOS");
    p.s.shows("(terminado)");
    p.s.wait_for("the end of the server", |_| p.sockets().is_empty());
    // This `Z` only closes it: with another before, `:` would not be one.
    p.says("Z", " NORMAL ");
    p.says(":pwd\r", "/d");
    p.s.keys("ZZ");
    assert!(p.s.end().success());
}

fn is_alive(pid: &str) -> bool {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let state = stat.rsplit_once(") ").map(|(_, rest)| rest.to_string());
    state.is_some_and(|s| !s.starts_with('Z'))
}

#[test]
fn k38_nobody_is_left() {
    let check = |deaf: bool, how: &str| {
        let trap = if deaf { "trap '' HUP" } else { "" };
        let script =
            format!("{trap}\nsleep 60 &\necho $$ $! > \"$HOME/pids\"\nwhile :; do sleep 0.1; done");
        let mut p = Program::doing(&script, &[]);
        let pids = p.leaves("pids");
        let pids: Vec<&str> = pids.split_whitespace().collect();
        assert!(pids.iter().all(|pid| is_alive(pid)));
        let begun = std::time::Instant::now();
        match how {
            "off" => p.says("\x17h:claude off\r", "Claude desconectado"),
            // It has just been closed, and ferruxe does not leave it behind.
            "both" => p.s.keys("\x17h:claude off\rZQ"),
            "quit" => p.s.keys("\x17hZQ"),
            _ => p.s.signal(Signal::TERM),
        }
        if how != "off" {
            p.s.end();
        }
        while pids.iter().any(|pid| is_alive(pid)) {
            assert!(begun.elapsed() < Duration::from_secs(3), "{deaf} {how}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    std::thread::scope(|s| {
        for deaf in [false, true] {
            for how in ["off", "both", "quit", "signal"] {
                s.spawn(move || check(deaf, how));
            }
        }
    });
}

#[test]
fn k40_it_goes_on_while_the_terminal_is_lent() {
    let script = "echo DENTRO
        while [ ! -e \"$HOME/ya\" ]; do sleep 0.02; done
        head -c 1048576 /dev/zero | tr '\\0' x
        printf '\\033[2J\\033[HULTIMA'
        echo hecho > \"$HOME/hecho\"
        read -r _";
    let mut p = Program::doing(script, &[]);
    p.s.shows("DENTRO");
    p.says("\x17h\r", "EDITANDO");
    fs::write(p.s.home.join("ya"), "").unwrap();
    p.leaves("hecho");
    assert!(!p.s.output().contains("ULTIMA"));
    p.says("\r", "ULTIMA");
}
