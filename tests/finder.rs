//! The fuzzy finder: what it finds, and what its keys do.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use common::{Harness, write};
use ferruxe::core::Mode;
use ferruxe::find::{self, Found, Query, Worker};

/// A project with git, something ignored and something hidden.
fn project(home: &Path) -> PathBuf {
    let root = home.join("p");
    for path in [
        "Makefile",
        "src/main.rs",
        "src/ui/mod.rs",
        "docs/Manual.md",
        "target/debug/main.o",
        ".env",
        ".git/config",
    ] {
        write(&root.join(path), "x\n");
    }
    write(&root.join(".gitignore"), "target/\n");
    root
}

fn harness() -> Harness {
    Harness::new((100, 30), "", project)
}

fn search(root: &Path, text: &str, hidden: bool) -> Found {
    find::search(&Query {
        id: 1,
        root: root.to_path_buf(),
        text: text.into(),
        hidden,
    })
}

fn paths(found: &Found) -> Vec<String> {
    found
        .hits
        .iter()
        .map(|h| h.path.to_string_lossy().into_owned())
        .collect()
}

fn results(h: &Harness) -> Vec<String> {
    match &h.state.mode {
        Mode::Find(finder) => finder
            .hits
            .iter()
            .map(|h| h.path.to_string_lossy().into_owned())
            .collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_respects_gitignore_and_hidden_files_until_told_otherwise() {
    let tmp = tempfile::tempdir().unwrap();
    let root = project(tmp.path());
    let mut plain = paths(&search(&root, "", false));
    plain.sort();
    assert_eq!(
        plain,
        [
            "Makefile",
            "docs",
            "docs/Manual.md",
            "src",
            "src/main.rs",
            "src/ui",
            "src/ui/mod.rs",
        ]
    );
    let all = paths(&search(&root, "", true));
    for path in [".env", ".gitignore", "target/debug/main.o", ".git/config"] {
        assert!(all.contains(&path.to_string()), "{path}: {all:?}");
    }
}

#[test]
fn smartcase_ranking_and_highlights() {
    let tmp = tempfile::tempdir().unwrap();
    let root = project(tmp.path());
    assert_eq!(paths(&search(&root, "manual", false)), ["docs/Manual.md"]);
    assert_eq!(paths(&search(&root, "Manual", false)), ["docs/Manual.md"]);
    assert!(paths(&search(&root, "MANUAL", false)).is_empty());
    let found = search(&root, "mainrs", false);
    assert_eq!(paths(&found), ["src/main.rs"]);
    assert_eq!(found.hits[0].matched, [4, 5, 6, 7, 9, 10]);
    assert_eq!((found.matched, found.total), (1, 7));
    // A run at the start of a name beats scattered letters.
    assert_eq!(paths(&search(&root, "mod", false))[0], "src/ui/mod.rs");
}

#[test]
fn names_that_are_not_text_are_found_too() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    let name = OsStr::from_bytes(b"a\xff\x1b[31mzz");
    fs::write(tmp.path().join(name), "").unwrap();
    let found = search(tmp.path(), "zz", false);
    assert_eq!(found.hits[0].path.as_os_str(), name, "the path stays whole");
}

#[test]
fn the_worker_answers_the_last_query_and_ends() {
    let tmp = tempfile::tempdir().unwrap();
    for i in 0..3000 {
        write(&tmp.path().join(format!("d{}/f{i:04}", i % 7)), "");
    }
    let (sender, receiver) = mpsc::channel();
    let worker = Worker::start(move |found| {
        let _ = sender.send(found);
    });
    let query = |text: &str| Query {
        id: 4,
        root: tmp.path().to_path_buf(),
        text: text.into(),
        hidden: false,
    };
    worker.ask(query(""));
    worker.ask(query("f2999"));
    let last = loop {
        let found = receiver.recv_timeout(Duration::from_secs(20)).unwrap();
        if found.done && found.text == "f2999" {
            break found;
        }
    };
    assert_eq!((last.id, last.total), (4, 3007));
    assert_eq!(paths(&last), ["d3/f2999"]);
    // A new query over a finished walk does not walk again.
    worker.ask(query("d0/"));
    let found = receiver.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(found.done && found.matched > 400, "{}", found.matched);
}

#[test]
fn enter_goes_to_the_file() {
    let mut h = harness();
    h.keys("/");
    assert!(matches!(h.state.mode, Mode::Find(_)), "{}", h.notice());
    assert_eq!(results(&h).len(), 7);
    h.keys("modrs<cr>");
    assert!(matches!(h.state.mode, Mode::Normal));
    assert_eq!(
        (h.dir().as_str(), h.cursor().as_str()),
        ("~/p/src/ui", "mod.rs")
    );
}

#[test]
fn escape_leaves_the_cursor_where_it_was() {
    let mut h = harness();
    h.keys("j");
    let before = (h.dir(), h.cursor());
    h.keys("/main<esc>");
    assert!(matches!(h.state.mode, Mode::Normal));
    assert_eq!((h.dir(), h.cursor()), before);
}

#[test]
fn arrows_choose_and_control_v_marks() {
    let mut h = harness();
    h.keys("/rs<down>");
    let second = results(&h)[1].clone();
    h.keys("<c-v>");
    assert!(matches!(h.state.mode, Mode::Normal));
    let pane = h.state.pane();
    assert_eq!(pane.dir.join(h.cursor()), h.home.join("p").join(&second));
    assert!(
        pane.marked
            .contains(pane.current().unwrap().name.as_os_str())
    );
    // In the directory already shown it is marked at once.
    h.keys("/");
    h.keys(&format!("{}<c-v>", h.cursor()));
    assert_eq!(
        h.state.pane().marked.len(),
        1,
        "marking twice keeps the mark"
    );
}

#[test]
fn control_h_shows_hidden_and_ignored_files_and_they_can_be_reached() {
    let mut h = harness();
    h.keys("/main.o");
    assert!(results(&h).is_empty());
    h.keys("<c-h>");
    assert_eq!(results(&h), ["target/debug/main.o"]);
    h.keys("<cr>");
    assert_eq!(h.cursor(), "main.o");
    h.keys("hhh/");
    h.keys("<c-h>.env<cr>");
    assert_eq!(
        h.cursor(),
        ".env",
        "the pane shows hidden files to get there"
    );
}

#[test]
fn control_q_turns_the_results_into_a_list() {
    let mut h = harness();
    h.keys("/rs<c-q>");
    let Mode::List { lines, paths, .. } = &h.state.mode else {
        panic!("{:?}", h.state.mode);
    };
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(paths.iter().all(Option::is_some));
    let second = lines[1].clone();
    h.keys("j<cr>");
    assert_eq!(
        h.state.pane().dir.join(h.cursor()),
        h.home.join("p").join(second)
    );
}

#[test]
fn the_chosen_result_is_previewed() {
    let mut h = harness();
    h.keys("/makefile");
    let preview = h.state.preview.as_ref().expect("a preview");
    assert_eq!(preview.path, h.home.join("p/Makefile"));
    h.keys("<esc>");
    let preview = h.state.preview.as_ref().expect("the one of the pane again");
    assert_ne!(preview.path, h.home.join("p/Makefile"));
}

#[test]
fn the_screen_of_the_finder() {
    let mut h = harness();
    h.keys("/mrs");
    insta::assert_snapshot!("finder_100x30", h.screen());
    h.state.resize((50, 14));
    insta::assert_snapshot!("finder_50x14", h.screen());
}
