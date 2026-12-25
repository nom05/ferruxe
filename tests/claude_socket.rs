//! Section 15: the socket.

#[path = "common/client.rs"]
mod client;

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use client::Client;
use ferruxe::claude::server::{Server, directory};
use ferruxe::claude::wire::MAX_LINE;
use ferruxe::claude::{Call, News, VERSION};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Listening {
    server: Server,
    news: Receiver<News>,
    tmp: TempDir,
}

impl Listening {
    fn new() -> Self {
        Self::within(tempfile::tempdir().unwrap())
    }

    fn within(tmp: TempDir) -> Self {
        let (sender, news) = channel();
        let report = move |n| {
            let _ = sender.send(n);
        };
        let server = Server::start(tmp.path(), "/x/%ñ".into(), report).unwrap();
        Self { server, news, tmp }
    }

    fn connect(&self) -> Client {
        let client = Client::connect(self.server.path());
        assert!(matches!(self.next(), News::Connected(_)));
        client
    }

    fn next(&self) -> News {
        self.news.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    fn asked(&self) -> (Call, String, Value) {
        match self.next() {
            News::Asked { call, tool, args } => (call, tool, args),
            other => panic!("{other:?}"),
        }
    }

    /// It still works for a well behaved client.
    fn works(&self) {
        let mut client = self.connect();
        client.ask(1, "state", json!({}));
        let (call, ..) = self.asked();
        self.server.reply(&call, Ok(json!("fine")));
        assert_eq!(client.read(), Some(json!({ "id": 1, "ok": "fine" })));
        drop(client);
        assert!(matches!(self.next(), News::Gone(_)));
    }
}

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

#[test]
fn k02_only_its_owner_can_reach_the_socket() {
    let tmp = tempfile::tempdir().unwrap();
    // Somebody left it open.
    fs::create_dir(directory(tmp.path())).unwrap();
    fs::set_permissions(directory(tmp.path()), fs::Permissions::from_mode(0o755)).unwrap();
    let l = Listening::within(tmp);
    let path = l.server.path().to_path_buf();
    assert_eq!(mode(&directory(l.tmp.path())), 0o700);
    assert_eq!(mode(&path), 0o600);
    let name = format!("{}.sock", std::process::id());
    assert_eq!(path.file_name().unwrap(), name.as_str());
    drop(l.server);
    assert!(!path.exists());
}

#[test]
fn k02_a_directory_that_is_a_link_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let real = tmp.path().join("real");
    fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, directory(tmp.path())).unwrap();
    assert!(Server::start(tmp.path(), "/".into(), |_| {}).is_err());
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);
}

#[test]
fn k02_what_the_dead_left_is_removed_and_the_living_are_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = directory(tmp.path());
    fs::create_dir(&dir).unwrap();
    let socket = |pid: u32| -> PathBuf { dir.join(format!("{pid}.sock")) };
    let mut gone = Command::new("true").spawn().unwrap();
    gone.wait().unwrap();
    // The file stays when the listener goes.
    drop(UnixListener::bind(socket(gone.id())).unwrap());
    let mut alive = Command::new("sleep").arg("60").spawn().unwrap();
    drop(UnixListener::bind(socket(alive.id())).unwrap());
    // Nobody has this number, but somebody listens.
    let heard = UnixListener::bind(socket(u32::MAX - 1)).unwrap();
    fs::write(dir.join("notas"), "x").unwrap();

    let l = Listening::within(tmp);
    assert!(!socket(gone.id()).exists());
    assert!(socket(alive.id()).exists());
    assert!(socket(u32::MAX - 1).exists());
    assert!(dir.join("notas").exists());
    alive.kill().unwrap();
    alive.wait().unwrap();
    drop(heard);
    l.works();
}

#[test]
fn k03_the_greeting_says_who_is_here_and_takes_no_place() {
    let l = Listening::new();
    let (client, greeting) = Client::knock(l.server.path());
    assert_eq!(greeting, json!({ "ferruxe": VERSION, "dir": "/x/%25ñ" }));
    // While it says nothing, others can.
    l.works();
    drop(client);
    l.server.set_dir(Path::new("/y"));
    let (_, greeting) = Client::knock(l.server.path());
    assert_eq!(greeting["dir"], "/y");
}

#[test]
fn k03_another_version_is_refused() {
    let l = Listening::new();
    for hello in [
        json!({ "version": "0.0.1" }),
        json!({ "version": 3 }),
        json!([]),
    ] {
        let (mut client, _) = Client::knock(l.server.path());
        client.say(&hello);
        let answer = client.read().unwrap();
        assert!(answer["error"].as_str().is_some(), "{answer}");
        if hello["version"] == "0.0.1" {
            let why = answer["error"].as_str().unwrap();
            assert!(why.contains(VERSION) && why.contains("0.0.1"), "{why}");
        }
        assert_eq!(client.read(), None);
    }
    l.works();
}

#[test]
fn k03_a_second_client_is_told_that_there_is_another() {
    let l = Listening::new();
    let first = l.connect();
    let (mut second, _) = Client::knock(l.server.path());
    second.say(&json!({ "version": VERSION }));
    let answer = second.read().unwrap();
    let why = answer["error"].as_str().unwrap();
    assert!(why.contains("Another client"), "{why}");
    assert_eq!(second.read(), None);
    drop(first);
    assert!(matches!(l.next(), News::Gone(_)));
    l.works();
}

#[test]
fn k03_wrong_lines_get_an_error_and_the_next_ones_an_answer() {
    let l = Listening::new();
    let mut client = l.connect();
    let mut long = vec![b' '; MAX_LINE + 10];
    long.push(b'\n');
    for line in [
        &b"{\"id\": 1, \n"[..],
        b"\xff\xfe\n",
        b"[]\n",
        b"{\"id\": -1, \"tool\": \"state\"}\n",
        &long,
    ] {
        client.raw(line);
        let answer = client.read().unwrap();
        assert!(answer["error"].as_str().is_some(), "{answer}");
    }
    client.ask(7, "state", json!({ "a": 1 }));
    let (call, tool, args) = l.asked();
    assert_eq!(
        (call.id, tool.as_str(), args),
        (7, "state", json!({ "a": 1 }))
    );
    l.server.reply(&call, Err("no".into()));
    assert_eq!(client.read(), Some(json!({ "id": 7, "error": "no" })));
    // Once each.
    l.server.reply(&call, Ok(json!("late")));
    client.ask(8, "state", json!({}));
    let (call, ..) = l.asked();
    l.server.reply(&call, Ok(json!("x".repeat(MAX_LINE))));
    assert_eq!(
        client.read(),
        Some(json!({ "id": 8, "error": "The answer is too long." }))
    );
}

#[test]
fn k03_a_call_can_be_cancelled() {
    let l = Listening::new();
    let mut client = l.connect();
    client.ask(1, "wait", json!({}));
    let (call, ..) = l.asked();
    assert!(!call.cancel.is_set());
    client.say(&json!({ "cancel": 1 }));
    assert!(matches!(l.next(), News::Cancelled(c) if c == call));
    assert!(call.cancel.is_set());
    // It gets no answer, and its number is free.
    l.server.reply(&call, Ok(json!("late")));
    client.ask(1, "state", json!({}));
    let (call, ..) = l.asked();
    l.server.reply(&call, Ok(json!(1)));
    assert_eq!(client.read(), Some(json!({ "id": 1, "ok": 1 })));
}

#[test]
fn k04_a_client_that_dies_half_way_leaves_its_place() {
    let l = Listening::new();
    let mut client = l.connect();
    client.ask(1, "wait", json!({}));
    let (call, ..) = l.asked();
    client.raw(b"{\"id\": 2, \"tool\": \"go");
    drop(client);
    assert!(matches!(l.next(), News::Gone(id) if id == call.client));
    assert!(call.cancel.is_set());
    // Nobody is there to read it.
    l.server.reply(&call, Ok(json!("late")));
    l.works();
}

#[test]
fn k04_a_client_that_does_not_read_holds_nobody() {
    let l = Listening::new();
    let mut client = l.connect();
    let big = json!("x".repeat(MAX_LINE / 2));
    for id in 0..20 {
        client.ask(id, "state", json!({}));
        let (call, ..) = l.asked();
        let start = Instant::now();
        l.server.reply(&call, Ok(big.clone()));
        assert!(start.elapsed() < Duration::from_millis(50), "{id}");
    }
    // It is left when its time is over, and there is room for another.
    assert!(matches!(l.next(), News::Gone(_)));
    l.works();
}

#[test]
fn k04_a_client_that_only_asks_is_dismissed() {
    let l = Listening::new();
    let mut client = l.connect();
    let lines: String = (0..200)
        .map(|id| format!("{}\n", json!({ "id": id, "tool": "wait", "args": {} })))
        .collect();
    client.raw(lines.as_bytes());
    let mut asked = 0;
    while let News::Asked { .. } = l.next() {
        asked += 1;
    }
    assert!((10..=64).contains(&asked), "{asked}");
    drop(client);
    l.works();
}

#[test]
fn while_the_terminal_is_lent_the_answer_does_not_wait() {
    let l = Listening::new();
    let mut client = l.connect();
    l.server.set_away(true);
    client.ask(1, "state", json!({}));
    let answer = client.read().unwrap();
    assert!(answer["error"].as_str().unwrap().starts_with("Busy"));
    l.server.set_away(false);
    client.ask(2, "state", json!({}));
    assert_eq!(l.asked().0.id, 2);
}

#[test]
fn k01_turning_it_off_removes_the_socket_and_drops_the_client() {
    let l = Listening::new();
    let mut client = l.connect();
    let path = l.server.path().to_path_buf();
    drop(l.server);
    assert!(!path.exists());
    assert_eq!(client.read(), None);
}
