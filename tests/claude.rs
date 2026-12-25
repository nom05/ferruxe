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
