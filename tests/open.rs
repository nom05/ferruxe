//! `[[open]]` and `[[preview]]` rules.

mod common;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{Harness, write};
use ferruxe::config::{self, Rule};
use ferruxe::core::{Effect, Message, Mode, Purpose, Run};
use ferruxe::fs::{Sort, list};
use ferruxe::open::{self, Launch};
use ferruxe::preview::{self, Body};

const RULES: &str = r#"
[[open]]
name = "Con zathura"
match = ["*.pdf", "application/pdf"]
run = "no-existe-este %f"

[[open]]
name = "Con lector"
match = ["*.pdf", "application/pdf"]
run = "lector %f %i"

[[open]]
match = ["*.pdf"]
run = "otro %c"

[[open]]
match = ["image/*"]
run = "!!visor %c"

[[open]]
match = ["*.web"]
run = "navegador %f &"
"#;

fn rules(text: &str) -> Vec<Rule> {
    let (config, diagnostics) = config::parse(text, Path::new("c.toml"), Path::new("/h"));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    config.open.into_iter().chain(config.preview).collect()
}

/// A directory of programs that only exist.
fn programs(dir: &Path, names: &[&str]) -> OsString {
    fs::create_dir_all(dir).unwrap();
    for name in names {
        let file = dir.join(name);
        fs::write(&file, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir.as_os_str().to_owned()
}

#[test]
fn patterns_match_names_and_types() {
    let m = |pattern: &str, name: &str, dir: bool, types: &[&str]| {
        let types: Vec<String> = types.iter().map(|t| t.to_string()).collect();
        open::matches(&[pattern.to_string()], OsStr::new(name), dir, &types)
    };
    assert!(m("*.pdf", "A.PDF", false, &[]));
    assert!(m("*.og[agx]", "x.ogg", false, &[]));
    assert!(m("*[^/]", "lo.que.sea", false, &[]));
    assert!(m("image/*", "foto", false, &["image/png"]));
    assert!(m(
        "application/vnd.openxmlformats-officedocument.*",
        "a",
        false,
        &["application/vnd.openxmlformats-officedocument.wordprocessingml.document"],
    ));
    assert!(!m("image/*", "image", false, &["text/plain"]));
    assert!(m("*/", "src", true, &[]));
    assert!(m(".*/", ".git", true, &[]));
    assert!(!m(".*/", "src", true, &[]));
    assert!(!m("*/", "fichero", false, &[]), "only directories");
    assert!(!m("*", "src", true, &[]), "only files");
}

#[test]
fn the_type_comes_from_the_content_and_from_the_name() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("sin-extension"), b"%PDF-1.7\n\0\0").unwrap();
    fs::write(tmp.path().join("a.html"), "hola").unwrap();
    let has = |name: &str, what: &str| {
        open::types(&tmp.path().join(name))
            .iter()
            .any(|t| t == what)
    };
    assert!(has("sin-extension", "application/pdf"));
    assert!(has("a.html", "text/html"));
}

#[test]
fn i05_the_first_program_that_exists_and_the_rest_stay_inactive() {
    let tmp = tempfile::tempdir().unwrap();
    let path = programs(&tmp.path().join("bin"), &["lector", "otro", "visor"]);
    let rules = rules(RULES);
    let of = |name: &str, content: &[u8]| {
        let file = tmp.path().join(name);
        fs::write(&file, content).unwrap();
        open::choices(&file, &rules, &path)
    };
    let runs = |choices: &[Launch]| -> Vec<String> {
        choices
            .iter()
            .map(|c| match c {
                Launch::Rule(rule) => rule.run.clone(),
                Launch::Editor => "editor".into(),
                Launch::System => "sistema".into(),
            })
            .collect()
    };
    assert_eq!(
        runs(&of("a.pdf", b"%PDF\0")),
        ["lector %f %i", "otro %c", "sistema"]
    );
    assert_eq!(runs(&of("a.txt", b"hola\n")), ["editor", "sistema"]);
    assert_eq!(runs(&of("vacio", b"")), ["editor", "sistema"]);
    assert_eq!(
        runs(&of("a.web", b"<x>")),
        ["editor", "sistema"],
        "no navigator"
    );
    assert_eq!(runs(&of("a.bin", b"\0\x01\x02")), ["sistema", "editor"]);
}

fn harness() -> Harness {
    Harness::new((100, 30), "", |home| {
        write(&home.join("d/; touch pwned.pdf"), "%PDF\n");
        write(&home.join("d/b.txt"), "hola\n");
        home.join("d")
    })
}

fn resolved(h: &mut Harness, purpose: Purpose, choices: Vec<Launch>) -> Option<Effect> {
    let path = h.state.pane().current_path().unwrap();
    let mut effects = h.state.message(Message::Resolved {
        path,
        purpose,
        choices,
    });
    effects.retain(|e| matches!(e, Effect::Run(_) | Effect::Edit(_)));
    effects.pop()
}

fn run_of(effect: Option<Effect>) -> Run {
    match effect {
        Some(Effect::Run(run)) => run,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rule_runs_with_safe_macros() {
    let rules = rules(RULES);
    let mut h = harness();
    let name = h.cursor();
    let rule = |i: usize| vec![Launch::Rule(rules[i].clone())];
    let run = run_of(resolved(&mut h, Purpose::Open, rule(1)));
    assert!(run.background, "%i hides the output");
    assert!(!run.script.to_string_lossy().contains("touch"));
    assert_eq!(run.env[0].1, OsString::from(&name));
    assert_eq!(run.dir, h.home.join("d"));
    let run = run_of(resolved(&mut h, Purpose::Open, rule(3)));
    assert!(run.pause && !run.background);
    let run = run_of(resolved(&mut h, Purpose::Open, rule(4)));
    assert!(run.background && !run.script.to_string_lossy().contains('&'));
    let run = run_of(resolved(&mut h, Purpose::Background, rule(2)));
    assert!(run.background);
    let run = run_of(resolved(&mut h, Purpose::Open, vec![Launch::System]));
    assert!(run.background);
    assert!(run.script.to_string_lossy().starts_with("xdg-open "));
    assert!(matches!(
        resolved(&mut h, Purpose::Open, vec![Launch::Editor]),
        Some(Effect::Edit(_))
    ));
    assert!(resolved(&mut h, Purpose::Background, vec![Launch::Editor]).is_none());
    assert!(h.notice().contains("terminal"), "{}", h.notice());
}

#[test]
fn gb_and_file_ask_for_the_programs() {
    let mut h = harness();
    h.keys("gb");
    let Some(Effect::Programs { purpose, path }) = h.others.pop() else {
        panic!("{}", h.notice());
    };
    assert_eq!(
        (purpose, path),
        (Purpose::Background, h.state.pane().current_path().unwrap())
    );
    h.keys(":file<cr>");
    assert!(matches!(
        h.others.pop(),
        Some(Effect::Programs {
            purpose: Purpose::Menu,
            ..
        })
    ));
    let rules = rules(RULES);
    let choices = vec![
        Launch::Rule(rules[1].clone()),
        Launch::Rule(rules[2].clone()),
    ];
    assert!(resolved(&mut h, Purpose::Menu, choices).is_none());
    assert!(matches!(h.state.mode, Mode::Programs { .. }));
    let screen = h.screen();
    assert!(
        screen.contains("Con lector") && screen.contains("otro %c"),
        "{screen}"
    );
    h.keys("j<cr>");
    assert!(matches!(h.state.mode, Mode::Normal));
    let run = run_of(h.others.pop());
    assert!(run.script.to_string_lossy().starts_with("otro "));
}

fn viewed(dir: &Path, name: &str, text: &str) -> Body {
    let entry = list(dir, Sort::default())
        .unwrap()
        .entries
        .into_iter()
        .find(|e| e.name == name)
        .unwrap();
    let request = preview::Request {
        path: dir.join(name),
        entry,
        width: 40,
        height: 5,
        show_hidden: false,
        viewers: Arc::from(rules(text)),
        archives: true,
    };
    preview::compute(&request, &mut None, &|| false)
        .unwrap()
        .body
}

fn lines(body: &Body) -> Vec<String> {
    match body {
        Body::Text(lines) => lines
            .iter()
            .map(|l| l.iter().map(|(_, t)| t.as_str()).collect())
            .collect(),
        other => panic!("{other:?}"),
    }
}

fn scratch() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    fs::write(dir.join("a.x"), "contenido\n").unwrap();
    fs::write(dir.join("; touch pwned.x"), "trampa\n").unwrap();
    fs::create_dir(dir.join("sub")).unwrap();
    (tmp, dir)
}

fn preview_rule(pattern: &str, run: &str) -> String {
    let run = run.replace('\\', "\\\\").replace('"', "\\\"");
    format!("[[preview]]\nmatch = [\"{pattern}\"]\nrun = \"{run}\"\n")
}

#[test]
fn an_external_viewer_with_colors() {
    let (_tmp, dir) = scratch();
    let rule = preview_rule(
        "*.x",
        r"printf '\033[1;31mrojo\033[0m fin\n\tt\033]0;x\007\n'; cat %c",
    );
    let body = viewed(&dir, "a.x", &rule);
    assert_eq!(lines(&body), ["rojo fin", "    t", "contenido"]);
    let Body::Text(text) = body else {
        unreachable!()
    };
    assert!(text[0][0].0.bold && text[0][0].0.color.is_some());
    assert!(!text[0][1].0.bold && text[0][1].0.color.is_none());
    assert_eq!(
        lines(&viewed(
            &dir,
            "; touch pwned.x",
            &preview_rule("*.x", "cat %c")
        )),
        ["trampa"]
    );
    assert!(!dir.join("pwned").exists() && !dir.join("pwned.x").exists());
    assert_eq!(
        lines(&viewed(&dir, "sub", &preview_rule("*/", "echo %c"))),
        ["sub"]
    );
}

#[test]
fn a_missing_or_failing_viewer_gives_the_usual_preview() {
    let (_tmp, dir) = scratch();
    for run in ["no-existe-este %c", "false"] {
        let body = viewed(&dir, "a.x", &preview_rule("*.x", run));
        assert_eq!(lines(&body), ["contenido"], "{run}");
    }
}

#[test]
fn a_viewer_has_limits_of_time_and_output() {
    let (_tmp, dir) = scratch();
    // Endless output: only what fits on the screen is read.
    let start = Instant::now();
    let body = viewed(&dir, "a.x", &preview_rule("*.x", "yes"));
    assert_eq!(lines(&body).len(), 5);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    // A single endless line.
    let body = viewed(&dir, "a.x", &preview_rule("*.x", "tr '\\0' a </dev/zero"));
    assert!(lines(&body)[0].len() <= 1 << 20);
    // Silence: stopped after three seconds, with its children.
    let start = Instant::now();
    let body = viewed(&dir, "a.x", &preview_rule("*.x", "sleep 30; touch tarde"));
    assert!(matches!(body, Body::Failed(_)), "{body:?}");
    let time = start.elapsed();
    assert!(
        time >= Duration::from_secs(3) && time < Duration::from_secs(6),
        "{time:?}"
    );
}

#[test]
fn a_viewer_no_longer_wanted_is_stopped() {
    let (_tmp, dir) = scratch();
    let entry = list(&dir, Sort::default()).unwrap().entries;
    let entry = entry.into_iter().find(|e| e.name == "a.x").unwrap();
    let request = preview::Request {
        path: dir.join("a.x"),
        entry,
        width: 40,
        height: 5,
        show_hidden: false,
        viewers: Arc::from(rules(&preview_rule("*.x", "sleep 30"))),
        archives: true,
    };
    let start = Instant::now();
    let cancelled = || start.elapsed() > Duration::from_millis(200);
    assert!(preview::compute(&request, &mut None, &cancelled).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn running_down_the_list_does_not_start_a_viewer_per_file() {
    let (_tmp, dir) = scratch();
    let log = dir.join("lanzados");
    let rule = preview_rule("*.x", &format!("echo x >> {}; echo %c", log.display()));
    let viewers: Arc<[Rule]> = Arc::from(rules(&rule));
    for i in 0..30 {
        fs::write(dir.join(format!("f{i:02}.x")), "x\n").unwrap();
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = preview::Worker::start(None, move |p| {
        let _ = sender.send(p);
    });
    for entry in list(&dir, Sort::default()).unwrap().entries {
        worker.request(preview::Request {
            path: dir.join(&entry.name),
            entry,
            width: 40,
            height: 5,
            show_hidden: false,
            viewers: viewers.clone(),
            archives: true,
        });
        // About the rate of a held key.
        std::thread::sleep(Duration::from_millis(5));
    }
    receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(receiver.recv_timeout(Duration::from_millis(200)).is_err());
    let started = fs::read_to_string(&log).unwrap_or_default().lines().count();
    assert!(started <= 1, "{started}");
}
