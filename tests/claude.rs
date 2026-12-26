//! Section 15: what Claude sees and what it can do. The answers are those that
//! `core` gives to the socket.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::time::Duration;

use common::{Harness, write};
use ferruxe::claude::{Call, Cancel, News, Order, Reply};
use ferruxe::config::state::{decode, encode};
use ferruxe::core::{Effect, Message};
use serde_json::{Value, json};

/// A ferruxe that does not leave its temporary directory, with Claude at the
/// side.
struct Side {
    h: Harness,
    next: u64,
}

impl Side {
    fn new(fill: impl FnOnce(&Path)) -> Self {
        Self::with("", fill)
    }

    fn with(config: &str, fill: impl FnOnce(&Path)) -> Self {
        let config = format!("[behavior]\nconfine = \"@home@\"\n{config}");
        let mut h = Harness::new((120, 40), &config, |home| {
            fs::create_dir(home.join("d")).unwrap();
            fill(&home.join("d"));
            home.join("d")
        });
        let news = Message::Claude(News::Connected(1));
        let effects = h.state.message(news);
        h.carry_out(effects);
        let mut side = Self { h, next: 0 };
        side.rest();
        side
    }

    fn twenty() -> Self {
        Self::new(|dir| {
            for i in 1..=20 {
                write(&dir.join(format!("f{i:02}")), &format!("fichero {i}\n"));
            }
        })
    }

    /// Long enough for Claude to be let in.
    fn rest(&mut self) {
        self.after(2000);
    }

    fn after(&mut self, ms: u64) -> &mut Self {
        self.h.advance(Duration::from_millis(ms));
        self
    }

    fn call(&mut self) -> Call {
        self.next += 1;
        Call {
            client: 1,
            id: self.next,
            cancel: Cancel::default(),
        }
    }

    /// Asks, and gives the call and its answer if there is one already.
    fn ask(&mut self, tool: &str, args: Value) -> (Call, Option<Reply>) {
        let call = self.call();
        let news = News::Asked {
            call: call.clone(),
            tool: tool.into(),
            args,
        };
        let effects = self.h.state.message(Message::Claude(news));
        self.h.carry_out(effects);
        let reply = self.answer(&call);
        (call, reply)
    }

    fn answer(&mut self, call: &Call) -> Option<Reply> {
        let is_it =
            |e: &Effect| matches!(e, Effect::Claude(Order::Reply { call: c, .. }) if c == call);
        let at = self.h.others.iter().position(is_it)?;
        match self.h.others.remove(at) {
            Effect::Claude(Order::Reply { reply, .. }) => Some(reply),
            _ => unreachable!(),
        }
    }

    fn ok(&mut self, tool: &str, args: Value) -> Value {
        match self.ask(tool, args.clone()).1 {
            Some(Ok(value)) => value,
            other => panic!("{tool} {args}: {other:?}"),
        }
    }

    fn state(&mut self) -> Value {
        self.ok("state", json!({}))
    }

    fn path(&self, name: &str) -> String {
        encode(&self.h.home.join(name))
    }
}

/// The active pane of a state.
fn pane(state: &Value) -> &Value {
    let side = usize::from(state["active_pane"] == "right");
    &state["panes"][side]
}

#[test]
fn k06_the_state_says_what_a_directory_shows() {
    let mut s = Side::new(|dir| {
        for name in [&b"a%41"[..], b"b\xff", b".oculto", b"c \xc3\xb1", b"z.log"] {
            write(&dir.join(OsStr::from_bytes(name)), "hola");
        }
        fs::create_dir(dir.join("sub")).unwrap();
        symlink("sub", dir.join("vinculo")).unwrap();
        symlink("nada", dir.join("roto")).unwrap();
    });
    s.h.keys("jtjt");
    let state = s.state();
    let here = pane(&state);
    assert_eq!(here["kind"], "directory");
    assert_eq!(here["directory"], s.path("d"));
    assert_eq!((&here["entries"], &here["visible"]), (&json!(8), &json!(7)));
    assert_eq!(here["shows_hidden"], false);
    assert_eq!(here["sort"], json!({ "by": "name", "reverse": false }));
    // Each path leads to the file that the screen has.
    let real = |v: &Value| decode(v.as_str().unwrap());
    let on_screen = s.h.state.pane();
    assert_eq!(
        real(&here["cursor"]["path"]),
        on_screen.current_path().unwrap()
    );
    assert_eq!(here["cursor"]["position"], on_screen.cursor + 1);
    assert_eq!(here["marked"]["count"], 2);
    let marked = here["marked"]["paths"].as_array().unwrap();
    let marked: Vec<_> = marked.iter().map(real).collect();
    let shown: Vec<_> = on_screen
        .marked_entries()
        .map(|e| on_screen.path_of(e))
        .collect();
    assert_eq!(marked, shown);
    assert!(here["filter"].is_null() && here["selection"].is_null());

    s.h.keys("gg");
    let mut seen = Vec::new();
    for _ in 0..7 {
        let state = s.state();
        let cursor = &pane(&state)["cursor"];
        assert!(real(&cursor["path"]).symlink_metadata().is_ok(), "{cursor}");
        seen.push(cursor.clone());
        s.h.keys("j");
    }
    s.h.keys("gg");
    let of = |name: &str| {
        let path = s.path(&format!("d/{name}"));
        seen.iter().find(|c| c["path"] == path.as_str()).unwrap()
    };
    // The names are escaped as `state.toml` does.
    assert!(seen.iter().any(|c| c["path"] == s.path("d") + "/a%2541"));
    assert!(seen.iter().any(|c| c["path"] == s.path("d") + "/b%FF"));
    assert_eq!(of("z.log")["type"], "file");
    assert_eq!(of("z.log")["size"], 4);
    assert_eq!(of("z.log")["modified"], "2026-12-21T10:00:00Z");
    assert_eq!(of("sub")["type"], "directory");
    assert_eq!(of("vinculo")["type"], "link");
    assert_eq!(of("vinculo")["leads_to"], "directory");
    assert_eq!(of("roto")["leads_to"], "nothing");

    s.h.keys("za=log<cr>Sj<cr>");
    let state = s.state();
    let here = pane(&state);
    assert_eq!(
        here["filter"],
        json!({ "text": "log", "hides_what_matches": false })
    );
    assert_eq!(here["shows_hidden"], true);
    assert_eq!(here["sort"]["by"], "iname");
    assert_eq!(here["visible"], 1);
}

#[test]
fn k06_the_state_says_where_the_user_is() {
    let mut s = Side::twenty();
    let state = s.state();
    assert_eq!(state["mode"], "normal");
    assert_eq!(state["language"], "es");
    assert_eq!(state["view"], "miller");
    assert_eq!(
        (&state["tab"], &state["tabs"]),
        (&json!(1), &json!([s.path("d")]))
    );
    assert_eq!(state["panes"][0]["on_screen"], true);
    assert_eq!(state["panes"][1]["on_screen"], false);
    assert_eq!(state["limit"], s.path("").trim_end_matches('/'));
    assert_eq!(state["jobs"], json!([]));
    s.h.keys("2jV3k");
    let state = s.state();
    assert_eq!(state["mode"], "visual");
    assert_eq!(pane(&state)["selection"]["count"], 3);
    assert_eq!(pane(&state)["selection"]["paths"][0], s.path("d/f01"));
    s.h.keys("<esc>MT<space>gh");
    let state = s.state();
    assert_eq!(state["view"], "dual");
    assert_eq!(state["tab"], 2);
    assert_eq!(state["active_pane"], "right");
    assert_eq!(pane(&state)["directory"], s.path("").trim_end_matches('/'));
    assert_eq!(state["tabs"][0], s.path("d"));
    // What is being typed is not told.
    for (keys, mode) in [
        (":cd<space>secreto", "command"),
        ("<esc><esc>cwsecreto", "rename"),
        ("<esc>/secreto", "finder"),
        ("<esc>DD", "question"),
    ] {
        s.h.keys(keys);
        let state = s.state();
        assert_eq!(state["mode"], mode);
        assert!(!state.to_string().contains("secreto"), "{state}");
        assert!(state["practice"].is_null());
    }
}

#[test]
fn k06_the_state_says_what_a_list_shows() {
    let config = "shell = true\n[commands]\nlogs = \"!find . -name '*.log' | sort %u\"\n";
    let mut s = Side::with(config, |dir| {
        for name in ["a/x.log", "b/x.log", "b/y.log"] {
            write(&dir.join(name), "x");
        }
    });
    s.h.keys("/log");
    s.h.keys("<c-q>j");
    let state = s.state();
    let here = pane(&state);
    assert_eq!(here["kind"], "list");
    assert_eq!(here["directory"], s.path("d"));
    let title = here["title"].as_str().unwrap();
    assert!(title.contains("log") && title.contains('3'), "{title}");
    assert_eq!(here["sort"]["by"], "original");
    let path = s.h.state.pane().current_path().unwrap();
    assert_eq!(here["cursor"]["path"], encode(&path));
    assert!(here["shows_hidden"].is_null());
}

#[test]
fn k06_the_state_says_what_an_archive_shows() {
    let mut s = Side::new(|dir| {
        write(&dir.join("t/uno 100%.txt"), "1");
        let done = std::process::Command::new("tar")
            .args(["-cf", "a.tar", "t"])
            .current_dir(dir)
            .status();
        assert!(done.unwrap().success());
        fs::remove_dir_all(dir.join("t")).unwrap();
    });
    s.h.keys("ll");
    let state = s.state();
    let here = pane(&state);
    assert_eq!(here["kind"], "archive");
    assert_eq!(here["archive"], s.path("d/a.tar"));
    assert_eq!(here["directory"], s.path("d/a.tar/t"));
    assert_eq!(here["cursor"]["path"], s.path("d/a.tar/t/uno 100%.txt"));
}

#[test]
fn k06_many_marks_are_cut_and_it_is_said() {
    let long = "ñ".repeat(100);
    let mut s = Side::new(|dir| {
        for i in 0..1000 {
            fs::write(dir.join(format!("{i:04}{long}")), "").unwrap();
        }
    });
    s.h.keys("VGt");
    let state = s.state();
    let marked = &pane(&state)["marked"];
    assert_eq!(
        (&marked["count"], &marked["cut"]),
        (&json!(1000), &json!(true))
    );
    assert_eq!(marked["paths"].as_array().unwrap().len(), 200);
    // The worst names still fit in a line of the socket.
    let worst = "\u{1}".repeat(255);
    let mut s = Side::new(|dir| {
        let deep = dir.join(&worst).join(&worst).join(&worst);
        for i in 0..300 {
            write(&deep.join(format!("{i:03}{}", &worst[..252])), "");
        }
    });
    s.h.keys("lllVGt");
    let state = s.state();
    assert_eq!(pane(&state)["marked"]["count"], 300);
    assert!(state.to_string().len() < ferruxe::claude::wire::MAX_LINE);
}

#[test]
fn k07_a_wait_ends_with_the_change_and_its_revision() {
    let mut s = Side::twenty();
    let first = s.state()["revision"].as_u64().unwrap();
    assert_eq!(s.state()["revision"], first);
    let (call, now) = s.ask("wait", json!({ "revision": first }));
    assert!(now.is_none());
    // Not with each key of `5j`, nor before some calm.
    s.h.keys("5");
    s.after(3000);
    assert!(s.answer(&call).is_none());
    s.h.keys("j");
    assert!(s.answer(&call).is_none());
    s.after(400);
    assert!(s.answer(&call).is_none());
    s.after(100);
    let state = s.answer(&call).unwrap().unwrap();
    assert_eq!(state["changed"], true);
    assert_eq!(state["revision"], first + 1);
    assert_eq!(pane(&state)["cursor"]["path"], s.path("d/f06"));
    // From an old one, it does not wait.
    let state = s.ok("wait", json!({ "revision": first }));
    assert_eq!(
        (&state["changed"], &state["revision"]),
        (&json!(true), &json!(first + 1))
    );
    // To be somewhere else and back is not a change.
    let (call, _) = s.ask("wait", json!({ "revision": first + 1 }));
    s.h.keys("jk");
    s.after(5000);
    assert!(s.answer(&call).is_none());
    // Neither is another call that looks in the meantime.
    s.h.keys("j");
    assert_eq!(s.state()["revision"], first + 2);
    s.after(500);
    assert_eq!(s.answer(&call).unwrap().unwrap()["revision"], first + 2);
}

#[test]
fn k07_a_wait_ends_when_its_time_is_over() {
    let mut s = Side::twenty();
    let revision = s.state()["revision"].clone();
    let (call, _) = s.ask("wait", json!({ "revision": revision }));
    let (short, _) = s.ask("wait", json!({ "revision": revision, "seconds": 10 }));
    let (long, _) = s.ask("wait", json!({ "revision": revision, "seconds": 5000 }));
    s.after(9_999);
    assert!(s.answer(&short).is_none());
    assert_eq!(
        s.h.state.deadline(),
        Some(s.h.now + Duration::from_millis(1))
    );
    s.after(1);
    let state = s.answer(&short).unwrap().unwrap();
    assert_eq!(
        (&state["changed"], &state["revision"]),
        (&json!(false), &revision)
    );
    s.after(79_999);
    assert!(s.answer(&call).is_none());
    s.after(1);
    assert_eq!(s.answer(&call).unwrap().unwrap()["changed"], false);
    assert!(s.answer(&long).unwrap().is_ok());
    assert_eq!(s.h.state.deadline(), None);
}

#[test]
fn k07_a_wait_sees_what_changes_on_its_own() {
    let mut s = Side::twenty();
    let revision = s.state()["revision"].clone();
    let (call, _) = s.ask("wait", json!({ "revision": revision }));
    let dir = s.h.home.join("d");
    // As many as before, and the cursor on the same one.
    fs::rename(dir.join("f15"), dir.join("f15-bis")).unwrap();
    s.h.changed(&dir);
    s.after(500);
    assert_eq!(s.answer(&call).unwrap().unwrap()["changed"], true);
}

#[test]
fn a_wait_that_nobody_wants_is_forgotten() {
    let mut s = Side::twenty();
    let revision = s.state()["revision"].clone();
    let (call, _) = s.ask("wait", json!({ "revision": revision }));
    let effects =
        s.h.state
            .message(Message::Claude(News::Cancelled(call.clone())));
    s.h.carry_out(effects);
    let (other, _) = s.ask("wait", json!({ "revision": revision }));
    let effects = s.h.state.message(Message::Claude(News::Gone(1)));
    s.h.carry_out(effects);
    s.h.keys("j");
    s.after(100_000);
    assert!(s.answer(&call).is_none() && s.answer(&other).is_none());
    assert_eq!(s.h.state.deadline(), None);
}

#[test]
fn wrong_calls_get_an_error() {
    let mut s = Side::twenty();
    for (tool, args) in [
        ("nada", json!({})),
        ("state", json!({ "x": 1 })),
        ("state", json!([1])),
        ("wait", json!({})),
        ("wait", json!({ "revision": -1 })),
        ("wait", json!({ "revision": "1" })),
    ] {
        let (_, reply) = s.ask(tool, args.clone());
        assert!(matches!(reply, Some(Err(_))), "{tool} {args}: {reply:?}");
    }
}

#[test]
fn the_status_bar_says_that_claude_is_there() {
    let mut s = Side::twenty();
    assert!(s.h.screen().contains(" Claude "));
    let effects = s.h.state.message(Message::Claude(News::Gone(1)));
    s.h.carry_out(effects);
    assert!(!s.h.screen().contains("Claude"));
}

// --- Changing what the user sees -------------------------------------------

/// Everything that `go`, `mark` and `show_list` could change.
fn seen(s: &Side) -> String {
    let state = &s.h.state;
    let panes = state.current_tab().panes.iter().map(|p| {
        let mut marked: Vec<_> = p.marked.iter().collect();
        marked.sort();
        format!(
            "{:?} {} {marked:?} {:?}",
            p.source,
            p.cursor,
            p.history.places()
        )
    });
    let panes: Vec<String> = panes.collect();
    format!(
        "{} {} {panes:?} {:?}",
        state.tab,
        state.tabs.len(),
        state.registers
    )
}

impl Side {
    fn error(&mut self, tool: &str, args: Value) -> String {
        match self.ask(tool, args.clone()).1 {
            Some(Err(why)) => why,
            other => panic!("{tool} {args}: {other:?}"),
        }
    }

    fn changes(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("go", json!({ "path": self.path("d/f07") })),
            ("mark", json!({ "paths": [self.path("d/f07")] })),
            (
                "show_list",
                json!({ "title": "x", "paths": [self.path("d/f07")] }),
            ),
        ]
    }
}

#[test]
fn k08_go_leads_to_a_directory_and_to_a_file() {
    let mut s = Side::new(|dir| {
        for name in ["a", "b", "otro/uno", "otro/.oculto", "otro/dos"] {
            write(&dir.join(name), "x");
        }
        symlink("otro", dir.join("enlace")).unwrap();
    });
    let to = s.path("d/otro");
    let reply = s.ok("go", json!({ "path": to }));
    assert_eq!(reply["directory"], s.path("d/otro"));
    assert_eq!(reply["revision"], s.state()["revision"]);
    assert_eq!(s.h.dir(), "~/d/otro");
    assert_eq!(s.h.notice(), "Claude: a ~/d/otro");
    s.rest();
    s.h.keys("<c-o>");
    assert_eq!(s.h.dir(), "~/d");

    s.rest();
    let to = s.path("d/otro/.oculto");
    let reply = s.ok("go", json!({ "path": to }));
    assert_eq!(reply["cursor"], to);
    assert_eq!(
        (s.h.dir().as_str(), s.h.cursor().as_str()),
        ("~/d/otro", ".oculto")
    );
    // A filter does not hide it either, and is left alone if it does not.
    s.rest();
    s.h.keys("=uno<cr>");
    s.rest();
    let to = s.path("d/otro/uno");
    s.ok("go", json!({ "path": to }));
    assert_eq!(s.h.names_shown(), ["uno"]);
    let to = s.path("d/otro/dos");
    s.ok("go", json!({ "path": to }));
    assert_eq!(s.h.cursor(), "dos");
    // As `cd` does: the path of a link is kept.
    let to = s.path("d/enlace/");
    s.ok("go", json!({ "path": to }));
    assert_eq!(s.h.dir(), "~/d/enlace");
    // Nothing was opened.
    assert!(s.h.others.is_empty(), "{:?}", s.h.others);
}

#[test]
fn k08_go_to_what_is_not_there_changes_nothing() {
    let mut s = Side::twenty();
    std::process::Command::new("tar")
        .args(["-cf", "a.tar", "f01"])
        .current_dir(s.h.home.join("d"))
        .status()
        .unwrap();
    let before = seen(&s);
    for path in ["d/nada", "d/nada/mas", "d/f01/x", "d/a.tar/f01"] {
        let path = s.path(path);
        let why = s.error("go", json!({ "path": path }));
        assert!(!why.starts_with("Busy"), "{why}");
        assert_eq!(seen(&s), before, "{path}");
    }
    for args in [
        json!({}),
        json!({ "path": 3 }),
        json!({ "path": "" }),
        json!({ "path": "d" }),
        json!({ "path": s.path("d/../d") }),
        json!({ "path": s.path("d%00") }),
        json!({ "path": s.path("d"), "open": true }),
    ] {
        s.error("go", args);
        assert_eq!(seen(&s), before);
    }
    // It is not the end of the keys: nothing changed.
    s.h.keys("j");
    assert_eq!(s.h.cursor(), "f02");
}

#[test]
fn k09_mark_marks_all_or_none() {
    let mut s = Side::twenty();
    let of = |s: &Side, names: &[&str]| {
        let paths: Vec<String> = names.iter().map(|n| s.path(&format!("d/{n}"))).collect();
        json!({ "paths": paths })
    };
    let marked = |s: &Side| {
        let pane = s.h.state.pane();
        let names = pane
            .marked_entries()
            .map(|e| e.name.to_string_lossy().into_owned());
        names.collect::<Vec<_>>()
    };
    let args = of(&s, &["f03", "f05", "nada"]);
    let why = s.error("mark", args);
    assert!(
        why.contains(&s.path("d/nada")) && why.starts_with("1 of"),
        "{why}"
    );
    assert!(marked(&s).is_empty());
    let args = of(&s, &["f05", "f03", "f05"]);
    assert_eq!(s.ok("mark", args)["marked"], 2);
    assert_eq!(marked(&s), ["f03", "f05"]);
    assert_eq!(s.h.notice(), "Claude: 2 ficheros marcados");
    // Its own may be changed, and taken away.
    let args = of(&s, &["f07"]);
    s.ok("mark", args);
    assert_eq!(marked(&s), ["f07"]);
    s.ok("mark", json!({ "paths": [] }));
    assert!(marked(&s).is_empty());
    // Not once the user has put a hand on them.
    let args = of(&s, &["f07"]);
    s.ok("mark", args);
    s.rest();
    s.h.keys("t");
    s.rest();
    for names in [&["f09"][..], &[]] {
        let args = of(&s, names);
        let why = s.error("mark", args);
        assert!(why.contains("already marked"), "{why}");
        assert_eq!(marked(&s), ["f01", "f07"]);
    }
    // What a filter hides is not visible.
    s.h.keys("<esc>=f1<cr>");
    s.rest();
    let args = of(&s, &["f12", "f05"]);
    s.error("mark", args);
    assert!(marked(&s).is_empty());
    // Neither the registers nor the undo list know about it.
    let args = of(&s, &["f12", "f14"]);
    s.ok("mark", args);
    assert!(s.h.state.registers.is_empty());
    s.rest();
    s.h.keys("dd");
    assert_eq!(s.h.names("d").len(), 18);
    s.h.keys("u");
    assert_eq!(s.h.names("d").len(), 20);
}

#[test]
fn k10_show_list_opens_a_list_to_work_on() {
    let mut s = Side::new(|dir| {
        for name in ["a/x.log", "b/x.log", "b/y.log", "c/z.log", "c/otro"] {
            write(&dir.join(name), "x");
        }
    });
    let paths: Vec<String> = [
        "c/z.log", "a/x.log", "nada", "b/y.log", "a/x.log", "b/x.log",
    ]
    .iter()
    .map(|name| s.path(&format!("d/{name}")))
    .collect();
    let args = json!({ "title": "registros viejos", "paths": paths });
    let reply = s.ok("show_list", args);
    assert_eq!(
        (&reply["listed"], &reply["missing"]),
        (&json!(4), &json!(1))
    );
    assert_eq!(s.h.notice(), "Claude: registros viejos, 4 ficheros");
    assert_eq!(s.h.names_shown(), ["z.log", "x.log", "y.log", "x.log"]);
    assert!(s.h.screen().contains("registros viejos · 4"));
    s.rest();
    s.h.keys("zd3dd");
    assert_eq!(s.h.names("d/c"), ["otro", "z.log"]);
    assert_eq!((s.h.names("d/a").len(), s.h.names("d/b").len()), (0, 0));
    s.h.keys("u");
    assert_eq!((s.h.names("d/a").len(), s.h.names("d/b").len()), (1, 2));
    assert_eq!(s.h.names_shown(), ["x.log", "y.log", "x.log"]);
    s.h.keys("<c-o>");
    assert_eq!(
        (s.h.dir().as_str(), s.h.state.pane().is_list()),
        ("~/d", false)
    );
}

/// The files that a key leaves in `d`, pressed as the answer says.
fn pressed(config: &str, tool: &str, does: &str) -> (Vec<String>, String) {
    let mut s = Side::with(config, |dir| {
        for name in ["a", "b", "c", "d", "e"] {
            write(&dir.join(name), "x");
        }
    });
    let paths = [s.path("d/b"), s.path("d/d")];
    let args = match tool {
        "mark" => json!({ "paths": paths }),
        _ => json!({ "title": "dos", "paths": paths }),
    };
    let reply = s.ok(tool, args);
    let keys = reply["keys"].as_object().unwrap();
    let found = keys
        .iter()
        .find(|(_, d)| d.as_str().unwrap().contains(does));
    let Some((key, _)) = found else {
        return (s.h.names("d"), String::new());
    };
    s.rest();
    s.h.keys(key);
    (s.h.names("d"), key.clone())
}

#[test]
fn k24_the_answers_say_keys_that_do_what_they_say() {
    let trash = "to the trash";
    for (config, tool, does, key, left) in [
        ("", "show_list", "Cuts all 2", "2dd", "a c e"),
        ("", "show_list", "under the cursor", "dd", "a c d e"),
        ("", "show_list", "out of the list", "zd", "a b c d e"),
        ("", "mark", trash, "dd", "a c e"),
        // As this user has them.
        (
            "[keys.normal]\nx = \"dd\"\ndd = \"<nop>\"\nd = \"j\"",
            "mark",
            trash,
            "x",
            "a c e",
        ),
        ("[keys.normal]\ndd = \"yy\"", "mark", trash, "", "a b c d e"),
        // Without trash it asks, and nothing has gone yet.
        ("trash = false", "mark", trash, "", "a b c d e"),
        ("trash = false", "mark", "asks", "dd", "a b c d e"),
    ] {
        let (names, pressed) = pressed(config, tool, does);
        assert_eq!(
            (pressed.as_str(), names.join(" ").as_str()),
            (key, left),
            "{config} {tool}"
        );
    }
    // Nothing is marked: there is nothing to press.
    let mut s = Side::twenty();
    assert!(s.ok("mark", json!({ "paths": [] })).get("keys").is_none());
}

#[test]
fn k10_a_list_of_nothing_is_not_opened() {
    let mut s = Side::twenty();
    let before = seen(&s);
    let (nothing, one) = (s.path("d/nada"), s.path("d/f01"));
    for args in [
        json!({ "title": "x", "paths": [nothing] }),
        json!({ "title": "x", "paths": [] }),
        json!({ "title": " \n ", "paths": [one] }),
        json!({ "paths": [one] }),
        json!({ "title": "x" }),
        json!({ "title": "x", "paths": one }),
        json!({ "title": "x", "paths": [1] }),
        json!({ "title": "x", "paths": ["f01"] }),
        json!({ "title": "x", "paths": vec!["/x"; 10_001] }),
    ] {
        s.error("show_list", args);
        assert_eq!(seen(&s), before);
    }
}

#[test]
fn k11_nothing_changes_while_the_user_does_something() {
    let mut s = Side::twenty();
    for (enter, leave) in [
        ("V", "<esc>"),
        (":mkdir", "<esc>"),
        ("cw", "<esc>"),
        ("<f7>x", "<esc>"),
        ("=f", "<cr>"),
        ("/f", "<esc>"),
        ("S", "<esc>"),
        ("DD", "n"),
        ("d", "<esc>"),
        ("\"", "<esc>"),
        ("3", "<esc>"),
        ("g", "<esc>"),
        ("ma:marks<cr>", "q"),
        ("j", "k"),
    ] {
        s.h.keys(enter);
        // The last one is only too soon.
        s.after(if enter == "j" { 999 } else { 5000 });
        let before = seen(&s);
        for (tool, args) in s.changes() {
            let (_, reply) = s.ask(tool, args);
            let busy = matches!(&reply, Some(Err(why)) if why.starts_with("Busy"));
            assert!(busy, "{enter} {tool}: {reply:?}");
            assert_eq!(seen(&s), before, "{enter} {tool}");
        }
        // It is not kept for later.
        s.h.keys(leave);
        s.after(5000);
        assert!(!s.h.state.pane().is_list() && s.h.state.pane().marked.is_empty());
        assert!(s.h.others.is_empty());
    }
    s.h.keys("j");
    s.after(1000);
    for (tool, args) in s.changes() {
        s.ok(tool, args);
    }
}

#[test]
fn k11_coming_back_from_an_editor_is_not_a_rest() {
    let mut s = Side::twenty();
    s.h.now += Duration::from_secs(600);
    let now = s.h.now;
    let effects = s.h.state.tick(now);
    s.h.carry_out(effects);
    let effects = s.h.state.returned();
    s.h.carry_out(effects);
    let (tool, args) = s.changes().remove(0);
    assert!(s.error(tool, args).starts_with("Busy"));
}

/// With room for the window at the right, where leaving it does not hide it.
fn beside() -> Side {
    Side::with("[claude]\nwindow = \"panel\"\n", |dir| {
        for i in 1..=20 {
            write(&dir.join(format!("f{i:02}")), "hola");
        }
    })
}

#[test]
fn k31_typing_to_claude_does_not_make_it_wait() {
    use ferruxe::claude::open::Opened;
    let mut s = beside();
    let go = json!({ "path": s.path("d/f05") });
    let news = Message::Claude(News::Opened(Ok(Opened::Here(1))));
    let effects = s.h.state.message(news);
    s.h.carry_out(effects);
    s.h.keys("ya he acabado<cr>");
    s.ok("go", go.clone());
    // Neither does it lose keys because of what Claude has just done.
    s.h.others.clear();
    s.h.keys("vale");
    assert_eq!(s.h.others.len(), 4);
    for back in ["<c-w>h", "<a-c>"] {
        s.after(5000);
        s.h.keys("<c-w>b").keys(back);
        s.after(900);
        assert!(s.error("go", go.clone()).starts_with("Busy"));
        s.after(200);
        s.ok("go", go.clone());
    }
}

#[test]
fn k31_telling_claude_is_not_the_last_command() {
    use ferruxe::claude::open::Opened;
    let mut s = beside();
    let made = s.ok("practice", json!({}));
    let first = made["first_lesson"].clone();
    s.rest();
    s.ok("go", json!({ "path": first }));
    s.rest();
    let effects =
        s.h.state
            .message(Message::Claude(News::Opened(Ok(Opened::Here(1)))));
    s.h.carry_out(effects);
    for keys in ["<c-w>l", "<c-w>b", "<a-c><a-c>"] {
        s.h.keys("<c-w>h3j").keys(keys);
        assert_eq!(s.state()["practice"]["last_command"], "3j", "{keys}");
        s.h.keys("hecho");
        assert_eq!(s.state()["practice"]["last_command"], "3j", "{keys}");
    }
}

#[test]
fn k43_the_state_says_where_the_window_is() {
    use ferruxe::claude::open::Opened;
    let mut s = Side::with("[claude]\ntoggle = \"<f9>\"\nwindow = \"panel\"\n", |dir| {
        write(&dir.join("uno"), "");
        write(&dir.join("dos"), "");
    });
    assert_eq!(s.state()["claude_window"], json!({ "place": "outside" }));
    let news = Message::Claude(News::Opened(Ok(Opened::Here(1))));
    let effects = s.h.state.message(news);
    s.h.carry_out(effects);
    let window = |place, visible, leave| {
        json!({
            "place": place,
            "visible": visible,
            "keys": { "to_the_files": leave, "hide": "F9" },
        })
    };
    let first = s.state();
    assert_eq!(first["claude_window"], window("panel", true, "Ctrl-w h"));
    // What is typed there is for Claude Code only.
    s.h.keys("un secreto<cr>");
    let state = s.state();
    assert!(!state.to_string().contains("secreto"));
    assert_eq!(state, first);
    // Whoever waits for the files is not told of this.
    let args = json!({ "revision": first["revision"], "seconds": 30 });
    let (call, reply) = s.ask("wait", args);
    assert!(reply.is_none());
    for (keys, place, visible, leave) in [
        ("<f9>", "panel", false, "Ctrl-w h"),
        ("<f9><c-w>f", "float", true, "F9"),
        ("<f9>", "float", false, "F9"),
        ("<f9><c-w>f<c-w>h", "panel", true, "Ctrl-w h"),
    ] {
        s.h.keys(keys);
        s.after(2000);
        assert!(s.answer(&call).is_none(), "{keys}");
        let state = s.state();
        assert_eq!(
            state["claude_window"],
            window(place, visible, leave),
            "{keys}"
        );
        assert_eq!(state["revision"], first["revision"], "{keys}");
    }
    s.h.keys("j");
    s.after(2000);
    assert!(s.answer(&call).is_some());
}

#[test]
fn k11_a_key_wins_over_a_change_that_is_on_its_way() {
    for at in ["disk", "listing"] {
        let mut s = Side::twenty();
        fs::create_dir(s.h.home.join("d/z")).unwrap();
        s.h.hold = true;
        let path = s.path("d/z");
        let (call, reply) = s.ask("go", json!({ "path": path }));
        assert!(reply.is_none());
        let Some(Effect::Claude(Order::Run(errand))) = s.h.others.pop() else {
            panic!("{:?}", s.h.others);
        };
        let found = Message::Claude(errand.run());
        if at == "listing" {
            // The disk is slow with the directory.
            let effects = s.h.state.message(found.clone());
            assert!(s.h.state.pane().is_navigating());
            assert!(s.answer(&call).is_none());
            s.after(200);
            s.h.keys("j");
            s.h.carry_out(effects);
        } else {
            s.after(200);
            s.h.keys("j");
            let effects = s.h.state.message(found);
            s.h.carry_out(effects);
        }
        // The key did its work on what was seen, and at once.
        assert_eq!((s.h.dir().as_str(), s.h.cursor().as_str()), ("~/d", "f02"));
        let why = s.answer(&call).unwrap().unwrap_err();
        assert!(why.starts_with("Busy"), "{why}");
        s.h.hold = false;
        s.rest();
        s.ok("go", json!({ "path": path }));
        assert_eq!(s.h.dir(), "~/d/z");
    }
}

#[test]
fn a_change_that_the_disk_does_not_answer_is_left() {
    let mut s = Side::twenty();
    s.h.hold = true;
    let path = s.path("");
    let (call, _) = s.ask("go", json!({ "path": path }));
    // One at a time.
    let why = s.error("go", json!({ "path": path }));
    assert!(why.starts_with("Busy"));
    s.after(29_999);
    assert!(s.answer(&call).is_none());
    s.after(1);
    assert!(s.answer(&call).unwrap().is_err());
    s.h.others.clear();
    s.h.hold = false;
    s.ok("go", json!({ "path": path }));
}

#[test]
fn k12_keys_on_their_way_are_not_for_what_claude_shows() {
    for at in 0..3 {
        let mut s = Side::twenty();
        let (tool, args) = s.changes().remove(at);
        s.ok(tool, args);
        s.after(100);
        let before = seen(&s);
        s.h.keys("dd");
        assert_eq!(s.h.names("d").len(), 20, "{tool}");
        assert_eq!(seen(&s), before, "{tool}");
        assert_eq!(
            s.h.notice(),
            "Claude acaba de cambiar el panel: tecla descartada"
        );
        s.after(399);
        s.h.keys("d");
        s.after(1);
        s.h.keys("d");
        assert_eq!(s.h.names("d").len(), 20, "{tool}: half a dd is not one");
        s.h.keys("d");
        assert_eq!(s.h.names("d").len(), 19, "{tool}");
        assert!(!s.h.names("d").contains(&"f07".into()));
    }
}

#[test]
fn k15_titles_and_names_reach_the_screen_harmless() {
    let mut s = Side::new(|dir| write(&dir.join("a\u{1b}[31mb\u{202e}c"), "x"));
    let path = s.path("d/a\u{1b}[31mb\u{202e}c");
    let title = format!("uno\n\tdos \u{1b}[2J\u{9b}31m\u{202e}{}", "ñ漢".repeat(60));
    s.ok("show_list", json!({ "title": title, "paths": [path] }));
    let shown = s.state();
    let title = pane(&shown)["title"].as_str().unwrap();
    let (what, _) = title.rsplit_once(" · ").unwrap();
    assert!(ferruxe::text::width(what) <= 60, "{what}");
    assert!(what.starts_with("uno dos ␛[2J"), "{what}");
    let harmful = |c: char| c.is_control() && c != '\n' || c == '\u{202e}';
    assert!(!s.h.screen().contains(harmful));
    assert!(!s.h.notice().contains(harmful));
    s.ok("go", json!({ "path": path }));
    assert!(!s.h.notice().contains(harmful));
    assert!(!s.h.screen().contains(harmful));
}

#[test]
fn k22_nothing_leads_out_of_the_limit() {
    let mut s = Side::new(|dir| {
        write(&dir.join("dentro"), "x");
        // Out of the home, that is the limit.
        let out = dir.parent().unwrap().parent().unwrap().join("fuera");
        write(&out.join("f"), "x");
        symlink(&out, dir.join("puerta")).unwrap();
    });
    let limit = s.path("").trim_end_matches('/').to_string();
    let out = encode(&s.h.home.parent().unwrap().join("fuera"));
    let before = seen(&s);
    for path in [
        out.clone(),
        format!("{out}/f"),
        format!("{out}/nada"),
        s.path("d/puerta"),
        s.path("d/puerta/f"),
        "/".into(),
        "/etc/passwd".into(),
    ] {
        let why = s.error("go", json!({ "path": path }));
        assert!(
            why.starts_with("Outside the limit") && why.contains(&limit),
            "{path}: {why}"
        );
        assert_eq!(seen(&s), before, "{path}");
    }
    let (inside, door) = (s.path("d/dentro"), s.path("d/puerta/f"));
    let beyond = [format!("{out}/f"), door];
    let why = s.error("show_list", json!({ "title": "x", "paths": beyond }));
    assert!(why.contains("2 are outside the limit"), "{why}");
    assert_eq!(seen(&s), before);
    let args = json!({ "title": "x", "paths": [beyond[0], inside, beyond[1]] });
    let reply = s.ok("show_list", args);
    assert_eq!(
        (&reply["listed"], &reply["outside_the_limit"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(s.h.names_shown(), ["dentro"]);
    let notice = s.h.notice();
    assert!(notice.contains("2 ficheros descartados"), "{notice}");
}

// --- Looking for files, the manual and practising --------------------------

/// The names of what was found, from `d`.
fn names(s: &Side, found: &Value) -> Vec<String> {
    let base = s.path("d/");
    let found = found["found"].as_array().unwrap().iter();
    found
        .map(|f| {
            f["path"]
                .as_str()
                .unwrap()
                .strip_prefix(&base)
                .unwrap()
                .into()
        })
        .collect()
}

fn dated(path: &Path, size: u64, time: &str) {
    write(path, "");
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_len(size).unwrap();
    let time: jiff::Timestamp = time.parse().unwrap();
    let since = Duration::from_secs(time.as_second().try_into().unwrap());
    file.set_modified(std::time::SystemTime::UNIX_EPOCH + since)
        .unwrap();
}

#[test]
fn k13_find_respects_what_it_is_asked() {
    let mut s = Side::new(|dir| {
        for (name, size, time) in [
            ("a.mkv", 3_000_000_000, "2025-03-01T10:00:00Z"),
            ("b.MP4", 2_000_000_000, "2026-06-01T10:00:00Z"),
            ("c.mp4", 10, "2025-01-01T00:00:00Z"),
            ("sub/d.mkv", 1_000_000_000, "2025-05-05T05:05:05Z"),
            ("sub/.oculto/e.mkv", 5, "2025-05-05T05:05:05Z"),
            ("sub/nota 50%.txt", 5, "2025-05-05T05:05:05Z"),
        ] {
            dated(&dir.join(name), size, time);
        }
        symlink("sub", dir.join("vinculo")).unwrap();
        fs::write(dir.join(".gitignore"), "*.mkv").unwrap();
    });
    let dir = s.path("d");
    let mut look = |args: Value| {
        let mut args = args;
        args["directory"] = json!(dir);
        let found = s.ok("find", args);
        assert_eq!(found["cut"], false);
        assert_eq!(found["count"], found["found"].as_array().unwrap().len());
        names(&s, &found)
    };
    // The example of the specification.
    let old = json!({
        "pattern": "*.{mkv,mp4}",
        "min_size": 1_000_000_001,
        "modified_before": "2026-01-01",
    });
    assert_eq!(look(old), ["a.mkv"]);
    assert_eq!(
        look(json!({})),
        [
            "a.mkv",
            "b.MP4",
            "c.mp4",
            "sub",
            "sub/d.mkv",
            "sub/nota 50%25.txt",
            "vinculo"
        ]
    );
    assert_eq!(look(json!({ "pattern": "*.mp4" })), ["b.MP4", "c.mp4"]);
    assert_eq!(look(json!({ "pattern": "*.MP4" })), ["b.MP4"]);
    assert_eq!(
        look(json!({ "pattern": "*.mkv", "hidden": true })),
        ["a.mkv", "sub/.oculto/e.mkv", "sub/d.mkv"]
    );
    assert_eq!(look(json!({ "type": "directory" })), ["sub"]);
    assert_eq!(look(json!({ "type": "link" })), ["vinculo"]);
    assert_eq!(look(json!({ "type": "file", "recursive": false })).len(), 3);
    assert_eq!(
        look(json!({ "max_size": 10 })),
        ["c.mp4", "sub/nota 50%25.txt"]
    );
    assert_eq!(
        look(json!({ "min_size": 1_000_000_000, "max_size": 2_000_000_000 })),
        ["b.MP4", "sub/d.mkv"]
    );
    let after = json!({ "modified_after": "2026-06-01T10:00:00Z", "type": "file" });
    assert_eq!(look(after), ["b.MP4"]);
    let before = json!({ "modified_before": "2025-01-01T00:00:00Z" });
    assert!(look(before).is_empty());
    let found = s.ok("find", json!({ "directory": s.path("d/sub") }));
    assert_eq!(found["hidden_left_out"], 1);
    let file = &found["found"][0];
    assert_eq!(
        (&file["type"], &file["size"]),
        (&json!("file"), &json!(1_000_000_000))
    );
    assert_eq!(file["modified"], "2025-05-05T05:05:05Z");
    // A link that was asked for is walked.
    let link = s.ok("find", json!({ "directory": s.path("d/vinculo") }));
    assert_eq!(
        names(&s, &link),
        ["vinculo/d.mkv", "vinculo/nota 50%25.txt"]
    );
}

#[test]
fn k13_find_says_when_it_cuts() {
    let mut s = Side::new(|dir| {
        for i in 0..1200 {
            fs::write(dir.join(format!("{i:04}")), "").unwrap();
        }
    });
    let dir = s.path("d");
    let found = s.ok("find", json!({ "directory": dir }));
    assert_eq!(
        (&found["count"], &found["cut"]),
        (&json!(1000), &json!(true))
    );
    let found = s.ok("find", json!({ "directory": dir, "limit": 5 }));
    assert_eq!((&found["count"], &found["cut"]), (&json!(5), &json!(true)));
    let found = s.ok(
        "find",
        json!({ "directory": dir, "limit": 9999, "pattern": "0*" }),
    );
    assert_eq!(
        (&found["count"], &found["cut"]),
        (&json!(1000), &json!(false))
    );
    // It may be done while the user is busy: nothing changes.
    s.h.keys("V");
    let before = seen(&s);
    s.ok("find", json!({ "directory": dir, "pattern": "11*" }));
    assert_eq!(seen(&s), before);
}

#[test]
fn k13_wrong_searches_get_an_error() {
    let mut s = Side::twenty();
    let dir = s.path("d");
    for args in [
        json!({}),
        json!({ "directory": "d" }),
        json!({ "directory": s.path("nada") }),
        json!({ "directory": s.path("d/f01") }),
        json!({ "directory": dir, "pattern": "a/b" }),
        json!({ "directory": dir, "pattern": "[" }),
        json!({ "directory": dir, "type": "video" }),
        json!({ "directory": dir, "modified_after": "enero" }),
        json!({ "directory": dir, "min_size": "1G" }),
        json!({ "directory": dir, "recursive": "no" }),
        json!({ "directory": dir, "content": "x" }),
    ] {
        s.error("find", args);
    }
}

#[test]
fn k13_searches_are_few_and_can_be_cancelled() {
    let mut s = Side::twenty();
    s.h.hold = true;
    let dir = s.path("d");
    let calls: Vec<Call> = (0..4)
        .map(|_| s.ask("find", json!({ "directory": dir })).0)
        .collect();
    s.error("find", json!({ "directory": dir }));
    calls[0].cancel.set();
    let effects =
        s.h.state
            .message(Message::Claude(News::Cancelled(calls[0].clone())));
    s.h.carry_out(effects);
    s.ask("find", json!({ "directory": dir }));
    let errands: Vec<Effect> = std::mem::take(&mut s.h.others);
    s.h.hold = false;
    s.h.carry_out(errands);
    assert!(s.answer(&calls[0]).is_none());
    for call in &calls[1..] {
        assert_eq!(s.answer(call).unwrap().unwrap()["count"], 20);
    }
}

#[test]
fn k22_find_and_practice_stay_inside_too() {
    let mut s = Side::new(|dir| {
        symlink("/etc", dir.join("puerta")).unwrap();
        write(&dir.join("f"), "x");
    });
    for dir in [
        "/etc".to_string(),
        "/".into(),
        s.path("d/puerta"),
        "/nada".into(),
    ] {
        let why = s.error("find", json!({ "directory": dir }));
        assert!(why.starts_with("Outside the limit"), "{why}");
    }
    s.h.configure("[behavior]\nconfine = \"@home@/d\"\n");
    let before = seen(&s);
    let why = s.error("practice", json!({}));
    assert!(
        why.starts_with("Outside the limit") && why.contains(&s.path("d")),
        "{why}"
    );
    assert_eq!(seen(&s), before);
    assert!(!s.h.home.join(".local").exists());
}

#[test]
fn the_manual_is_that_of_the_repository() {
    use ferruxe::claude::manual::{CHAPTERS, LANGS};
    let mut s = Side::twenty();
    for lang in LANGS {
        let dir = Path::new("docs/manual").join(lang);
        let files = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name());
        let mut files: Vec<String> = files.map(|n| n.into_string().unwrap()).collect();
        files.retain(|name| name != "README.md");
        files.sort();
        let known = CHAPTERS.map(|(name, _)| format!("{name}.md"));
        assert_eq!(files, known);
        for file in &files {
            let page = s.ok("manual", json!({ "chapter": file, "language": lang }));
            assert_eq!(page, fs::read_to_string(dir.join(file)).unwrap());
        }
        let index = s.ok("manual", json!({ "language": lang }));
        assert_eq!(index.as_str().unwrap().lines().count(), CHAPTERS.len() + 1);
    }
    // In that of the user, if there is one.
    let of = |s: &mut Side| s.ok("manual", json!({ "chapter": "lists" }));
    let spanish = of(&mut s);
    assert!(spanish.as_str().unwrap().starts_with("# Listas"));
    s.h.configure("[ui]\nlanguage = \"gl\"\n");
    assert_eq!(of(&mut s), spanish);
    s.h.configure("[ui]\nlanguage = \"fr\"\n");
    assert_ne!(of(&mut s), spanish);
    let why = s.error("manual", json!({ "chapter": "../../../etc/passwd" }));
    assert!(why.contains("- lists: "), "{why}");
}

#[test]
fn k14_practice_opens_a_new_directory_in_a_new_tab() {
    let mut s = Side::twenty();
    let made = s.ok("practice", json!({}));
    let dir = decode(made["directory"].as_str().unwrap());
    assert!(dir.starts_with(s.h.home.join(".local/state/ferruxe/claude")));
    assert_eq!(s.h.state.tabs.len(), 2);
    assert_eq!(s.h.names_shown(), ["1", "2", "3", "4", "5", "6", "7", "8"]);
    let panes = &s.h.state.current_tab().panes;
    assert!(panes.iter().all(|p| p.dir() == dir));
    assert!(s.h.notice().starts_with("Claude: carpeta de prácticas"));
    // Another one, and not the same.
    s.rest();
    let other = s.ok("practice", json!({}));
    assert_ne!(other["directory"], made["directory"]);
    assert_eq!(s.h.state.practice_dirs().len(), 2);
    // Nothing of them is for the next session.
    s.rest();
    s.h.keys("ma");
    let saved = s.h.state.snapshot();
    assert_eq!((saved.tabs.len(), saved.active_tab), (1, 0));
    assert!(saved.marks.is_empty());
    assert_eq!(s.h.state.last_dir(), s.h.home.join("d"));
}

#[test]
fn k14_a_key_during_practice_leaves_the_tabs_alone() {
    let mut s = Side::twenty();
    s.h.hold = true;
    let (call, _) = s.ask("practice", json!({}));
    let Some(Effect::Claude(Order::Run(errand))) = s.h.others.pop() else {
        panic!("{:?}", s.h.others);
    };
    // The directory is there, and the pane is reading it.
    let effects = s.h.state.message(Message::Claude(errand.run()));
    assert_eq!(s.h.state.tabs.len(), 2);
    s.h.keys("j");
    s.h.carry_out(effects);
    assert_eq!((s.h.state.tabs.len(), s.h.cursor().as_str()), (1, "f02"));
    assert!(s.answer(&call).unwrap().unwrap_err().starts_with("Busy"));
    // It will be removed all the same.
    assert_eq!(s.h.state.practice_dirs().len(), 1);
}

#[test]
fn k16_the_last_command_is_told_only_where_one_practises() {
    let mut s = Side::twenty();
    let told = |s: &mut Side| s.state()["practice"].clone();
    s.h.keys("5j");
    assert!(told(&mut s).is_null());
    s.rest();
    let made = s.ok("practice", json!({}));
    let dir = made["directory"].as_str().unwrap().to_string();
    let practice = told(&mut s);
    assert_eq!(practice["directory"], dir.as_str());
    assert!(
        practice["last_command"].is_null(),
        "that was outside: {practice}"
    );
    s.rest();
    s.h.keys("ma");
    let practice = told(&mut s);
    assert_eq!(practice["last_command"], "ma");
    assert_eq!(practice["marks"], json!({ "a": format!("{dir}/1") }));
    s.h.keys("l5j");
    assert_eq!(told(&mut s)["last_command"], "5j");
    s.h.keys("3");
    assert_eq!(
        told(&mut s)["last_command"],
        "5j",
        "half of one is not told"
    );
    s.h.keys("dd");
    assert_eq!(told(&mut s)["last_command"], "3dd");
    // Never what is typed in a line.
    for keys in [
        "cwsecreto<cr>",
        ":cd<space>secreto<cr>",
        "=secreto<esc>",
        "/secreto<esc>",
    ] {
        s.h.keys(keys);
        let state = s.state();
        let last = state["practice"]["last_command"].as_str().unwrap();
        assert!(keys.starts_with(last), "{keys}: {last}");
        assert!(
            !state["practice"].to_string().contains("secreto"),
            "{state}"
        );
    }
    // Outside, and back.
    s.h.keys("H");
    let state = s.state();
    assert!(state["practice"].is_null(), "{state}");
    s.h.keys("yyL");
    let last = told(&mut s)["last_command"].clone();
    assert!(last.is_null() || last == "L", "{last}");
}

/// The names in the active pane, and which are marked.
fn rows(h: &Harness) -> (Vec<String>, Vec<String>) {
    let pane = h.state.pane();
    let name = |p: &Path| encode(p.strip_prefix(&h.home).unwrap());
    let mut marked: Vec<String> = pane.marked.iter().map(|p| name(p)).collect();
    marked.sort();
    let all = (0..pane.len()).map(|i| name(&pane.path(i).unwrap()));
    (all.collect(), marked)
}

#[test]
fn k23_another_ferruxe_goes_on_where_this_one_was() {
    for keys in [
        "",
        "5jyy",
        "SG<cr>kk",
        "za3j",
        "=f1<cr>jtjjt",
        ":filter<space>f1<cr>3j",
        "/f1<c-q>jjzdtjt",
        // A list left behind, with its filter.
        "/f1<c-q>=f11<cr>gf",
        "M<tab>/f1<c-q>j",
        "3ddu5jma",
    ] {
        let mut h = Harness::twenty();
        write(&h.home.join("d").join(OsStr::from_bytes(b"f1\xff%")), "");
        let dir = h.home.join("d");
        h.changed(&dir);
        h.keys("Tj").keys(keys);
        let before = (rows(&h), h.cursor(), h.state.pane().is_list(), h.screen());
        h.moves();
        let after = (rows(&h), h.cursor(), h.state.pane().is_list());
        assert_eq!(
            (&before.0, &before.1, &before.2),
            (&after.0, &after.1, &after.2),
            "{keys}"
        );
        // Except for the last notice, it looks the same.
        let looks = |screen: &str| {
            let lines: Vec<&str> = screen.lines().collect();
            lines[..lines.len() - 1].join("\n")
        };
        assert_eq!(looks(&before.3), looks(&h.screen()), "{keys}");
        h.keys("H");
        assert_eq!(h.dir(), "~/d", "{keys}");
    }
}

#[test]
fn k23_what_was_done_can_be_undone_by_the_other() {
    let mut h = Harness::twenty();
    h.keys("3dd:mkdir<space>nuevo<cr>ggcw<c-u>x<cr>");
    let done = h.names("d");
    h.moves().keys("u");
    assert!(!h.names("d").contains(&"x".to_string()), "{}", h.notice());
    // What was undone can be redone, also after another.
    h.moves().keys("<c-r>");
    assert_eq!(h.names("d"), done);
    h.keys("uuu");
    assert_eq!(h.names("d").len(), 20);
    // A list goes on after its files.
    h.keys("/f1<c-q>2dd").moves();
    let (left, _) = rows(&h);
    h.keys("u");
    assert_eq!(rows(&h).0.len(), left.len() + 2);
    // And its way back.
    h.keys("gh").moves().keys("<c-o>");
    assert!(h.state.pane().is_list(), "{}", h.screen());
    // Someone changed it meanwhile: as ever, nothing is touched.
    h.keys("gh").keys("ggcw<c-u>otro<cr>").moves();
    fs::write(h.home.join("d/otro"), "distinto").unwrap();
    h.keys("u");
    assert!(h.names("d").contains(&"otro".to_string()));
}

#[test]
fn k23_it_moves_only_if_nothing_is_under_way() {
    use ferruxe::claude::open::{Multiplexer, Opened, Start};
    let moves = |s: &mut Side| {
        let opened = Opened::Outside(Multiplexer::Tmux, Start::Open);
        let news = Message::Claude(News::Opened(Ok(opened)));
        let effects = s.h.state.message(news);
        let moves = |e: &Effect| matches!(e, Effect::Claude(Order::Move(..)));
        effects.iter().any(moves)
    };
    assert!(moves(&mut Side::twenty()));
    // The user went on with something else.
    let mut s = Side::twenty();
    s.h.keys("cwx");
    assert!(!moves(&mut s));
    // An operation would be cut short.
    let mut s = Side::twenty();
    s.h.hold = true;
    s.h.keys("yyp");
    assert!(!moves(&mut s));
    assert!(s.h.notice().contains(":claude"), "{}", s.h.notice());
}

mod any_call {
    use super::*;
    use proptest::prelude::*;

    fn value() -> impl Strategy<Value = Value> {
        prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(|b| json!(b)),
            any::<i64>().prop_map(|n| json!(n)),
            (0u64..50).prop_map(|n| json!(n)),
            ".{0,12}".prop_map(|s| json!(s)),
            prop::sample::select(vec![
                "@/d",
                "@/d/f01",
                "@/d/.oculto",
                "@/d/sub",
                "@/d/sub/g",
                "@/d/puerta",
                "@",
                "/",
                "/etc",
                "@/d/..",
                "@/d/%00",
                "@/d/a.tar/f01",
                "",
                "file",
                "link",
                "*",
                "f0*",
                "es",
                "lists",
                "2026-01-01",
            ])
            .prop_map(|s| json!(s)),
        ]
    }

    fn call() -> impl Strategy<Value = (String, Value, u64)> {
        let tools = vec![
            "state",
            "find",
            "go",
            "mark",
            "show_list",
            "wait",
            "manual",
            "practice",
            "rm",
            "",
        ];
        let names = vec![
            "path",
            "paths",
            "title",
            "directory",
            "pattern",
            "type",
            "min_size",
            "limit",
            "modified_after",
            "recursive",
            "hidden",
            "revision",
            "seconds",
            "chapter",
            "language",
            "otro",
        ];
        let one = prop_oneof![3 => value(), 1 => prop::collection::vec(value(), 0..4)
            .prop_map(Value::Array)];
        let args = prop::collection::hash_map(prop::sample::select(names), one, 0..4);
        let args = args.prop_map(|args| json!(args));
        let whole = prop_oneof![8 => args, 1 => value()];
        // Calls that make sense, too: at random they seldom do.
        let good = prop::sample::select(vec![
            ("go", json!({ "path": "@/d/f01" })),
            ("go", json!({ "path": "@/d/sub" })),
            ("go", json!({ "path": "@/d" })),
            ("mark", json!({ "paths": ["@/d/f01", "@/d/f02"] })),
            ("mark", json!({ "paths": ["@/d/sub/g"] })),
            ("mark", json!({ "paths": [] })),
            (
                "show_list",
                json!({ "title": "x\u{1b}", "paths": ["@/d/f01", "@/d/sub/g"] }),
            ),
            ("find", json!({ "directory": "@/d", "hidden": true })),
            ("wait", json!({ "revision": 1, "seconds": 1 })),
            ("practice", json!({})),
        ]);
        let good = good.prop_map(|(tool, args)| (tool.to_string(), args));
        let any = (prop::sample::select(tools), whole);
        let any = any.prop_map(|(tool, args)| (tool.to_string(), args));
        (prop_oneof![good, any], 0u64..2500).prop_map(|((tool, args), ms)| (tool, args, ms))
    }

    fn at_home(value: &mut Value, home: &str) {
        match value {
            Value::String(text) => *text = text.replace('@', home),
            Value::Array(all) => all.iter_mut().for_each(|v| at_home(v, home)),
            Value::Object(all) => all.values_mut().for_each(|v| at_home(v, home)),
            _ => {}
        }
    }

    /// Everything that there is: names, contents, permissions and dates.
    fn tree(dir: &Path, except: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        names.sort();
        for path in names.into_iter().filter(|path| path != except) {
            let meta = path.symlink_metadata().unwrap();
            let time = (!meta.is_dir()).then(|| meta.modified().unwrap());
            let content = meta.is_file().then(|| fs::read(&path).unwrap());
            out.push(format!(
                "{path:?} {:?} {time:?} {content:?}",
                meta.permissions()
            ));
            if meta.is_dir() {
                out.extend(tree(&path, except));
            }
        }
        out
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(96))]

        #[test]
        fn k14_no_call_changes_a_file(calls in prop::collection::vec(call(), 1..25)) {
            let mut s = Side::new(|dir| {
                for name in ["f01", "f02", ".oculto", "sub/g"] {
                    write(&dir.join(name), name);
                }
                symlink("/etc", dir.join("puerta")).unwrap();
                fs::create_dir_all(dir.parent().unwrap().join(".local/state/ferruxe")).unwrap();
            });
            let home = s.h.home.clone();
            let claude = home.join(".local/state/ferruxe/claude");
            let before = tree(&home, &claude);
            for (tool, mut args, ms) in calls {
                at_home(&mut args, home.to_str().unwrap());
                s.ask(&tool, args);
                s.after(ms);
                s.h.screen();
            }
            s.after(100_000);
            prop_assert_eq!(tree(&home, &claude), before);
            // Nothing is asked of the rest of the program but answers.
            let odd = s.h.others.iter().find(|e| {
                !matches!(e, Effect::Claude(Order::Reply { .. }))
            });
            prop_assert!(odd.is_none(), "{:?}", odd);
            prop_assert!(s.h.state.registers.is_empty());
            let there = fs::read_dir(&claude).map_or(0, Iterator::count);
            prop_assert_eq!(there, s.h.state.practice_dirs().len());
            for dir in s.h.state.practice_dirs() {
                prop_assert!(ferruxe::claude::practice::remove(dir));
            }
        }
    }
}

// --- the course -------------------------------------------------------------

mod course {
    use super::*;

    const SKILL: &str = include_str!("../claude/skills/cursillo/SKILL.md");

    /// The user and Claude in the middle of a lesson.
    struct Lesson {
        s: Side,
        root: String,
        /// What the course says about it.
        text: &'static str,
    }

    impl Lesson {
        fn new(number: usize) -> Self {
            let mut s = Side::twenty();
            let made = s.ok("practice", json!({}));
            let root = made["directory"].as_str().unwrap().to_string();
            let title = format!("\n### {number}. ");
            let (_, text) = SKILL.split_once(&title).expect("the lesson");
            let text = text.split("\n#").next().unwrap();
            let mut lesson = Self { s, root, text };
            lesson.s.rest();
            lesson.go(&number.to_string());
            lesson
        }

        fn go(&mut self, to: &str) {
            let path = format!("{}/{to}", self.root);
            self.s.ok("go", json!({ "path": path }));
            self.s.rest();
        }

        /// The user does what the lesson says, that has to say it.
        fn types(&mut self, keys: &str) -> &mut Self {
            let (_, said) = self.text.split_once("**Ejercicio:**").unwrap();
            let said = said.split("**Se comprueba:**").next().unwrap();
            for part in keys.split_inclusive("<cr>") {
                let name = match part {
                    "<c-o>" => "Ctrl-o",
                    "<c-q>" => "Ctrl-q",
                    "<a-i>" => "Alt-i",
                    "<tab>" => "Tab",
                    "<f5>" => "F5",
                    "<cr>" => "Intro",
                    other => other,
                };
                let is_there = said.contains(&format!("`{name}`")) || name == "Intro";
                assert!(is_there, "{name} is not in the exercise");
            }
            self.s.h.keys(keys);
            self.s.rest();
            self
        }

        fn state(&mut self) -> Value {
            self.s.state()
        }

        fn last(&mut self) -> String {
            let state = self.state();
            state["practice"]["last_command"]
                .as_str()
                .unwrap_or("")
                .into()
        }

        fn cursor(&mut self) -> String {
            let state = self.state();
            self.short(pane(&state)["cursor"]["path"].as_str().unwrap_or("nothing"))
        }

        fn dir(&mut self) -> String {
            let state = self.state();
            self.short(pane(&state)["directory"].as_str().unwrap_or("nowhere"))
        }

        fn short(&self, path: &str) -> String {
            let short = path.strip_prefix(&self.root).unwrap_or(path);
            short.trim_start_matches('/').into()
        }

        /// What `find` says that there is, as Claude would look.
        fn files(&mut self, dir: &str) -> Vec<String> {
            let path = format!("{}/{dir}", self.root);
            let found = self
                .s
                .ok("find", json!({ "directory": path, "type": "file" }));
            let files = found["found"].as_array().unwrap().iter();
            let mut files: Vec<_> = files
                .map(|f| self.short(f["path"].as_str().unwrap()))
                .collect();
            files.sort();
            files
        }
    }

    #[test]
    fn k19_lesson_1_moving_and_counting() {
        let mut l = Lesson::new(1);
        assert_eq!(l.cursor(), "1/f01.txt");
        l.types("5j");
        assert_eq!((l.cursor(), l.last()), ("1/f06.txt".into(), "5j".into()));
        l.types("G").types("3k");
        assert_eq!((l.cursor(), l.last()), ("1/f17.txt".into(), "3k".into()));
    }

    #[test]
    fn k19_lesson_2_directories_history_and_marks() {
        let mut l = Lesson::new(2);
        l.types("l").types("ma");
        assert_eq!(l.dir(), "2/alfa");
        let marks = l.state()["practice"]["marks"].clone();
        let mark = l.short(marks["a"].as_str().unwrap());
        assert!(mark.starts_with("2/alfa"), "{mark}");
        l.types("h").types("j").types("l");
        assert_eq!(l.dir(), "2/beta");
        l.types("<c-o>");
        assert_eq!(l.dir(), "2");
        l.types("'a");
        assert_eq!(l.dir(), "2/alfa");
    }

    #[test]
    fn k19_lesson_3_cutting_putting_and_undoing() {
        let mut l = Lesson::new(3);
        l.types("l").types("3dd");
        let last = ["3/alfa/f4.txt", "3/alfa/f5.txt", "3/alfa/f6.txt"];
        assert_eq!(l.files("3/alfa"), last);
        l.types("u");
        assert_eq!(l.files("3/alfa").len(), 6);
        l.types("gg").types("3dd").types("hjl");
        assert_eq!(l.dir(), "3/beta");
        l.types("p");
        assert_eq!(l.files("3/alfa"), last);
        let put = ["3/beta/f1.txt", "3/beta/f2.txt", "3/beta/f3.txt"];
        assert_eq!(l.files("3/beta"), put);
    }

    #[test]
    fn k19_lesson_4_ranges_and_repeating() {
        let mut l = Lesson::new(4);
        for (keys, left) in [("d4j", 10), (".", 5), ("Vjd", 3)] {
            l.types(keys);
            assert_eq!(l.files("4").len(), left, "{keys}");
        }
        l.types("tjjt");
        let marked = pane(&l.state())["marked"]["paths"].clone();
        let marked: Vec<String> = marked
            .as_array()
            .unwrap()
            .iter()
            .map(|p| l.short(p.as_str().unwrap()))
            .collect();
        assert_eq!(marked, ["4/f13.txt", "4/f15.txt"]);
        l.types("dd");
        assert_eq!(l.files("4"), ["4/f14.txt"]);
    }

    #[test]
    fn k19_lesson_5_renaming() {
        let mut l = Lesson::new(5);
        l.types("tjtjt");
        assert_eq!(pane(&l.state())["marked"]["count"], 3);
        l.types("cW");
        let Some(Effect::EditNames { id, text }) = l.s.h.others.pop() else {
            panic!("{}", l.s.h.notice());
        };
        assert_eq!(text, b"img1\nimg2\nimg3\n");
        let text = Some(b"uno\ndos\ntres\n".to_vec());
        let effects = l.s.h.state.message(Message::Edited { id, text });
        l.s.h.carry_out(effects);
        l.s.rest();
        let files = l.files("5");
        assert_eq!(files.len(), 4);
        assert!(!files.iter().any(|f| f.contains("img")), "{files:?}");
        assert_eq!(files.iter().filter(|f| f.ends_with(".jpg")).count(), 3);
        l.types("gg");
        while l.cursor() != "5/nota.txt" {
            let before = l.cursor();
            assert_ne!(l.types("j").cursor(), before, "there is no more");
        }
        l.types("cw");
        // What the user writes is up to them.
        l.s.h.keys("<c-u>carta.txt<cr>");
        l.s.rest();
        let files = l.files("5");
        assert_eq!(files.len(), 4, "{files:?}");
        assert!(!files.contains(&"5/nota.txt".to_string()), "{files:?}");
    }

    #[test]
    fn k19_lesson_6_panes_and_tabs() {
        let mut l = Lesson::new(6);
        for keys in ["M", "<a-i>", "l", "<tab>", "jl", "<tab>"] {
            l.types(keys);
        }
        let state = l.state();
        assert_eq!(state["view"], "dual");
        let dirs = [0, 1].map(|i| l.short(state["panes"][i]["directory"].as_str().unwrap()));
        assert_eq!(dirs, ["6/alfa", "6/beta"]);
        l.types("<f5>");
        assert_eq!(l.files("6/beta"), ["6/beta/f1.txt"]);
        assert_eq!(l.files("6/alfa").len(), 3);
        let tabs = |l: &mut Lesson| l.state()["tabs"].as_array().unwrap().len();
        let before = tabs(&mut l);
        l.types("T");
        assert_eq!(tabs(&mut l), before + 1);
        l.types("Q");
        assert_eq!(tabs(&mut l), before);
        assert_eq!(l.dir(), "6/alfa");
    }

    #[test]
    fn k19_lesson_7_finding_and_filtering() {
        let mut l = Lesson::new(7);
        l.types("=").types("log").types("<cr>");
        let state = l.state();
        assert_eq!(pane(&state)["filter"]["text"], "log");
        assert_eq!(pane(&state)["visible"], 2);
        l.types("/").types(".log").types("<c-q>");
        let state = l.state();
        assert_eq!(pane(&state)["kind"], "list");
        assert_eq!(pane(&state)["visible"], 4);
    }

    #[test]
    fn k19_lesson_8_lists() {
        let mut l = Lesson::new(8);
        let shows = |l: &mut Lesson| {
            let state = l.state();
            let pane = pane(&state);
            (pane["kind"].clone(), pane["visible"].clone())
        };
        l.types("/").types(".log").types("<c-q>");
        assert_eq!(shows(&mut l), (json!("list"), json!(4)));
        l.types("zd");
        assert_eq!(shows(&mut l), (json!("list"), json!(3)));
        assert_eq!(l.files("8").len(), 6);
        l.types("gf");
        assert_eq!(shows(&mut l).0, "directory");
        l.types("<c-o>");
        assert_eq!(shows(&mut l), (json!("list"), json!(3)));
        l.types("2dd");
        assert_eq!(shows(&mut l), (json!("list"), json!(1)));
        assert_eq!(l.files("8").len(), 4);
        l.s.h.keys("u");
        assert_eq!(l.files("8").len(), 6);
    }

    /// What the course says that there is, there is.
    #[test]
    fn k19_the_course_names_what_exists() {
        let tools = ferruxe::claude::tools::all();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        for tool in ["state", "wait", "go", "find", "manual", "practice"] {
            assert!(names.contains(&tool) && SKILL.contains(&format!("`{tool}`")));
        }
        assert!(ferruxe::claude::manual::read(Some("from-vifm"), 0).is_ok());
        assert!(SKILL.contains("`from-vifm`"));
        // One explanation, one exercise and one way to check it in each.
        let lessons: Vec<&str> = SKILL.split("\n### ").skip(1).collect();
        assert_eq!(lessons.len(), 8);
        for (i, lesson) in lessons.iter().enumerate() {
            assert!(lesson.starts_with(&format!("{}. ", i + 1)), "{lesson}");
            for part in ["**Explica:**", "**Ejercicio:**", "**Se comprueba:**"] {
                assert_eq!(lesson.matches(part).count(), 1, "{part} {lesson}");
            }
        }
    }
}
