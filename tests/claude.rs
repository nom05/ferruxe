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
