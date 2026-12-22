//! Renaming many files at once through the editor.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{Harness, write};
use ferruxe::core::{Effect, Message, Mode};
use ferruxe::ops::{Control, Engine, Real, Request, Sys, Trash};

/// The names given to the editor.
fn asked(h: &mut Harness) -> (u64, Vec<u8>) {
    match h.others.pop() {
        Some(Effect::EditNames { id, text }) => (id, text),
        other => panic!("{other:?} / {}", h.notice()),
    }
}

fn answer(h: &mut Harness, id: u64, text: Option<&[u8]>) {
    let text = text.map(<[u8]>::to_vec);
    let effects = h.state.message(Message::Edited { id, text });
    h.carry_out(effects);
}

fn read(h: &Harness, name: &str) -> String {
    fs::read_to_string(h.home.join("d").join(name)).unwrap()
}

fn files(names: &'static [&str]) -> Harness {
    Harness::new((120, 40), "", |home| {
        for name in names {
            write(&home.join("d").join(name), name);
        }
        home.join("d")
    })
}

#[test]
fn b01_cw_on_several_files_opens_the_editor() {
    let mut h = files(&["a", "b", "c"]);
    h.keys("Vjcw");
    let (id, text) = asked(&mut h);
    assert_eq!(text, b"a\nb\n");
    assert!(matches!(h.state.mode, Mode::Normal));
    answer(&mut h, id, Some(b"x\ny\n"));
    assert_eq!(h.names("d"), ["c", "x", "y"]);
    assert_eq!(read(&h, "x"), "a");
    assert!(
        h.notice().starts_with("2 ficheros renombrados"),
        "{}",
        h.notice()
    );
    h.keys("u");
    assert_eq!(h.names("d"), ["a", "b", "c"]);
    h.keys("<c-r>");
    assert_eq!(h.names("d"), ["c", "x", "y"]);
}

#[test]
fn b01_marked_files_and_the_command_rename() {
    let mut h = files(&["a.txt", "b.tar.gz", "c"]);
    h.keys("tjtcW");
    let (id, text) = asked(&mut h);
    assert_eq!(text, b"a\nb.tar\n", "without the extension");
    answer(&mut h, id, Some(b"uno\ndos\n"));
    assert_eq!(h.names("d"), ["c", "dos.gz", "uno.txt"]);
    h.keys(":%rename<cr>");
    let (id, text) = asked(&mut h);
    assert_eq!(text, b"c\ndos.gz\nuno.txt\n");
    answer(&mut h, id, Some(&text));
    assert_eq!(h.notice(), "nada que renombrar");
    h.keys("gg:rename<cr>");
    assert_eq!(
        asked(&mut h).1,
        b"c\n",
        "one file is edited too, as vifm does"
    );
}

#[test]
fn b01_leaving_the_editor_with_an_error_changes_nothing() {
    let mut h = files(&["a", "b"]);
    h.keys("Vjcw");
    let (id, _) = asked(&mut h);
    answer(&mut h, id, None);
    assert_eq!(h.names("d"), ["a", "b"]);
    assert!(h.notice().contains("cancelado"), "{}", h.notice());
}

#[test]
fn b02_swaps_and_cycles_lose_nothing() {
    let mut h = files(&["a", "b", "c", "d"]);
    h.keys("VGcw");
    let (id, _) = asked(&mut h);
    // A cycle of three, and a chain into the name it leaves free.
    answer(&mut h, id, Some(b"b\nc\na\ne\n"));
    assert_eq!(h.names("d"), ["a", "b", "c", "e"]);
    let now = [read(&h, "a"), read(&h, "b"), read(&h, "c"), read(&h, "e")];
    assert_eq!(now, ["c", "a", "b", "d"]);
    h.keys("u");
    assert_eq!(h.names("d"), ["a", "b", "c", "d"], "{}", h.notice());
    let then = [read(&h, "a"), read(&h, "b"), read(&h, "c"), read(&h, "d")];
    assert_eq!(then, ["a", "b", "c", "d"]);
    h.keys("<c-r>");
    assert_eq!(read(&h, "a"), "c", "{}", h.notice());
    assert_eq!(h.names("d"), ["a", "b", "c", "e"]);
}

#[test]
fn b02_registers_follow_the_files() {
    let mut h = files(&["a", "b"]);
    h.keys("yyVjcw");
    let (id, _) = asked(&mut h);
    answer(&mut h, id, Some(b"b\na\n"));
    assert_eq!(h.register('"'), ["b"], "the file that was called a");
}

#[test]
fn b03_a_wrong_list_touches_nothing_and_can_be_edited_again() {
    let mut h = files(&["a", "b", "c"]);
    let cases: [(&[u8], &str); 7] = [
        (b"x\nx\n", "repetido"),
        (b"c\nb\n", "ya existe"),
        (b"x\n", "faltan"),
        (b"x\ny\nz\n", "sobran"),
        (b"x/y\nb\n", "«/»"),
        (b"..\nb\n", "reservado"),
        (b"x\r\ny\r\n", "retorno"),
    ];
    for (text, why) in cases {
        h.keys("ggVjcw");
        let (id, _) = asked(&mut h);
        answer(&mut h, id, Some(text));
        let question = match &h.state.mode {
            Mode::Confirm(question) => h.state.question(question),
            _ => panic!("no question for {why}: {}", h.notice()),
        };
        assert!(question.contains(why), "{question}");
        assert_eq!(h.names("d"), ["a", "b", "c"]);
        h.keys("n");
    }
    h.keys("ggVjcw");
    let (id, _) = asked(&mut h);
    answer(&mut h, id, Some(b"x\nx\n"));
    h.keys("s");
    let (id, text) = asked(&mut h);
    assert_eq!(text, b"x\nx\n", "what had been written");
    answer(&mut h, id, Some(b"x\ny\n"));
    assert_eq!(h.names("d"), ["c", "x", "y"]);
}

#[test]
fn b03_an_empty_line_keeps_the_name_and_hidden_files_count() {
    let mut h = files(&["a", "b", ".h"]);
    h.keys("ggVjcw");
    let (id, _) = asked(&mut h);
    answer(&mut h, id, Some(b"\n.h\n"));
    assert!(matches!(h.state.mode, Mode::Confirm(_)), "{}", h.notice());
    h.keys("n");
    h.keys("ggVjcw");
    let (id, _) = asked(&mut h);
    answer(&mut h, id, Some(b"\nz\n"));
    assert_eq!(h.names("d"), [".h", "a", "z"]);
}

/// Fails the rename of the given ordinal.
struct Breaks(AtomicUsize, usize);

impl Sys for Breaks {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.0.fetch_add(1, Ordering::Relaxed) == self.1 {
            return Err(io::Error::from_raw_os_error(13));
        }
        Real.rename(from, to)
    }
}

#[test]
fn b04_a_failure_half_way_puts_the_names_back() {
    for broken in 0..3 {
        let tmp = tempfile::tempdir().unwrap();
        let path = |name: &str| tmp.path().join(name);
        for name in ["a", "b"] {
            write(&path(name), name);
        }
        let engine = Engine {
            sys: Arc::new(Breaks(AtomicUsize::new(0), broken)),
            trash: Trash::new(tmp.path().join("Trash")),
            threads: 1,
        };
        let request = Request::RenameMany(vec![(path("a"), path("b")), (path("b"), path("a"))]);
        let report = engine.run(&request, &Control::default());
        assert_eq!(report.failed, 1, "{broken}");
        assert!(report.steps.is_empty(), "{broken}: {report:?}");
        assert_eq!(fs::read_to_string(path("a")).unwrap(), "a");
        assert_eq!(fs::read_to_string(path("b")).unwrap(), "b");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}

#[test]
fn b04_the_engine_refuses_to_cover_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = |name: &str| tmp.path().join(name);
    for name in ["a", "b", "c"] {
        write(&path(name), name);
    }
    let engine = Engine {
        sys: Arc::new(Real),
        trash: Trash::new(tmp.path().join("Trash")),
        threads: 1,
    };
    for pairs in [
        vec![(path("a"), path("x")), (path("b"), path("c"))],
        vec![(path("a"), path("x")), (path("b"), path("x"))],
        vec![(path("a"), path("x")), (path("nada"), path("y"))],
    ] {
        let report = engine.run(&Request::RenameMany(pairs), &Control::default());
        assert!(report.failed > 0 && report.steps.is_empty(), "{report:?}");
        assert!(path("a").exists() && !path("x").exists());
    }
}

#[test]
fn b05_names_are_bytes_and_newlines_are_refused() {
    let odd = OsStr::from_bytes(b"n\xff%");
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("d").join(odd), "1");
        write(&home.join("d/z"), "2");
        home.join("d")
    });
    h.keys("VGcw");
    let (id, text) = asked(&mut h);
    assert_eq!(text, b"n\xff%\nz\n");
    answer(&mut h, id, Some(b"m\xfe\nz\n"));
    assert!(h.home.join("d").join(OsStr::from_bytes(b"m\xfe")).exists());

    let mut h = files(&["a\nb", "c"]);
    h.keys("VGcw");
    assert!(h.others.is_empty());
    assert!(h.notice().contains("salto de línea"), "{}", h.notice());
}
