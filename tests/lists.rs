//! Section 14: lists of files from any directory that a pane works on.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::Duration;

use common::{Harness, write};
use ferruxe::core::{Effect, Message, Mode, Question};
use ferruxe::fs::{Change, Watcher};
use ferruxe::input::macros::Output;
use ferruxe::input::parse_keys;
use proptest::prelude::*;

const FILES: [&str; 9] = [
    "a/uno.log",
    "a/dos.log",
    "b/uno.log",
    "b/tres.log",
    "c/cuatro.log",
    "c/sub/cinco.log",
    "c/sub/seis.log",
    ".oculto/siete.log",
    "suelto.txt",
];
const PLAIN: &str = "[ui]\nicons = \"none\"\n";
const FIVE: [&str; 5] = [
    "a/uno.log",
    "b/uno.log",
    "c/cuatro.log",
    "a/dos.log",
    "c/sub/cinco.log",
];

/// `~/p` with the files above, each with its own path as its content.
fn harness() -> Harness {
    sized((120, 40))
}

fn sized(size: (u16, u16)) -> Harness {
    Harness::new(size, PLAIN, |home| {
        for name in FILES {
            write(&home.join("p").join(name), name);
        }
        fs::create_dir_all(home.join("destino")).unwrap();
        home.join("p")
    })
}

/// What a command with `%u` printed in the directory shown.
fn printed(h: &mut Harness, lines: &[&[u8]]) {
    let message = Message::Output {
        title: "!orden".into(),
        dir: h.state.pane().dir().to_path_buf(),
        output: Output::Files,
        lines: lines.iter().map(|l| l.to_vec()).collect(),
        cut: false,
    };
    let effects = h.state.message(message);
    h.carry_out(effects);
}

fn list(h: &mut Harness, files: &[&str]) {
    let lines: Vec<&[u8]> = files.iter().map(|f| f.as_bytes()).collect();
    printed(h, &lines);
    assert!(h.state.pane().is_list(), "{}", h.notice());
}

/// `~/p` showing the five files.
fn five() -> Harness {
    let mut h = harness();
    list(&mut h, &FIVE);
    h
}

fn rows(h: &Harness) -> Vec<String> {
    rows_of(h, h.state.current_tab().active)
}

fn rows_of(h: &Harness, side: usize) -> Vec<String> {
    let pane = &h.state.current_tab().panes[side];
    let label = |i| pane.label(pane.entry(i).unwrap()).to_string_lossy().into();
    (0..pane.len()).map(label).collect()
}

fn row(h: &Harness) -> String {
    rows(h)
        .get(h.state.pane().cursor)
        .cloned()
        .unwrap_or_default()
}

fn text(h: &Harness, path: &str) -> String {
    fs::read_to_string(h.home.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn exists(h: &Harness, path: &str) -> bool {
    h.home.join(path).symlink_metadata().is_ok()
}

/// Every file under the home of the test, with its content.
fn disk(h: &Harness) -> Vec<(PathBuf, Vec<u8>)> {
    everything_in(&h.home)
}

fn everything_in(top: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_symlink() {
                out.push((path, b"link".to_vec()));
            } else if path.is_dir() {
                out.push((path.clone(), b"dir".to_vec()));
                walk(&path, out);
            } else {
                let content = fs::read(&path).unwrap();
                out.push((path, content));
            }
        }
    }
    let mut out = Vec::new();
    if top.exists() {
        walk(top, &mut out);
    }
    out.sort();
    out
}

fn asks_for_numbers(h: &Harness) -> bool {
    matches!(h.state.mode, Mode::Confirm(Question::SameNames { .. }))
}

#[test]
fn v01_control_q_opens_the_results_as_a_list_in_their_order() {
    let mut h = harness();
    h.keys("/log");
    let Mode::Find(finder) = &h.state.mode else {
        panic!("{:?}", h.state.mode);
    };
    let found: Vec<String> = finder
        .hits
        .iter()
        .map(|hit| hit.path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(found.len(), 7);
    h.keys("<c-q>");
    assert!(matches!(h.state.mode, Mode::Normal));
    assert_eq!(rows(&h), found);
    let screen = h.screen();
    assert!(
        screen.contains("buscar «log» · 7 ficheros · ~/p"),
        "{screen}"
    );
}

#[test]
fn v01_the_title_says_that_the_list_is_cut() {
    let mut h = Harness::new((120, 40), "", |home| {
        for i in 0..1003 {
            write(&home.join(format!("d/f{i}")), "");
        }
        home.join("d")
    });
    h.keys("/f<c-q>");
    assert_eq!(h.state.pane().len(), 1000);
    assert!(h.screen().contains("1000 de 1003"), "{}", h.screen());
}

#[test]
fn v01_the_title_says_that_the_search_was_not_over() {
    let mut h = harness();
    h.keys("/log");
    let Mode::Find(finder) = &mut h.state.mode else {
        panic!("{:?}", h.state.mode);
    };
    finder.done = false;
    h.keys("<c-q>");
    assert!(
        h.screen().contains("7 de 7, sin terminar"),
        "{}",
        h.screen()
    );
}

#[test]
fn v02_the_output_of_a_command_opens_as_a_list() {
    let mut h = harness();
    write(&h.home.join("fuera/x"), "");
    let odd = OsStr::from_bytes(b"a/raro\xff");
    write(&h.home.join("p").join(odd), "");
    let outside = h.home.join("fuera/x");
    let lines: Vec<&[u8]> = vec![
        b"b/uno.log",
        b"a/uno.log",
        b"./b/uno.log",
        b"no existe",
        b"",
        b"a/raro\xff",
        b"no existe",
        outside.as_os_str().as_bytes(),
        b".oculto/siete.log",
    ];
    printed(&mut h, &lines);
    let paths = (0..h.state.pane().len()).map(|i| h.state.pane().path(i).unwrap());
    let p = h.home.join("p");
    assert_eq!(
        paths.collect::<Vec<_>>(),
        [
            p.join("b/uno.log"),
            p.join("a/uno.log"),
            p.join(odd),
            outside.clone(),
            p.join(".oculto/siete.log"),
        ]
    );
    assert_eq!(rows(&h)[3], outside.to_string_lossy(), "the whole path");
    assert_eq!(
        h.notice(),
        "2 líneas de la salida no llevan a ningún fichero"
    );
    assert!(h.screen().contains("!orden · 5 ficheros · ~/p"));
}

#[test]
fn v02_without_any_file_there_is_no_list() {
    let mut h = harness();
    for lines in [&[b"nada".as_slice(), b"de nada"][..], &[]] {
        printed(&mut h, lines);
        assert!(!h.state.pane().is_list());
        assert_eq!(h.dir(), "~/p");
        assert_eq!(h.notice(), "!orden: ningún fichero en la salida");
    }
}

#[test]
fn v03_each_pane_gets_its_own_differences() {
    let mut h = Harness::new((160, 40), PLAIN, |home| {
        for (name, a, b) in [
            ("igual", "x", "x"),
            ("otro", "abc", "abd"),
            ("sub/dentro", "1", "2"),
        ] {
            write(&home.join("a").join(name), a);
            write(&home.join("b").join(name), b);
        }
        write(&home.join("a/aqui"), "");
        write(&home.join("b/alli"), "");
        home.join("a")
    });
    h.keys("M<tab>:cd<space>~/b<cr><tab>:compare<cr>");
    assert_eq!(rows_of(&h, 0), ["aqui", "otro", "sub/dentro"]);
    assert_eq!(rows_of(&h, 1), ["alli", "otro", "sub/dentro"]);
    let screen = h.screen();
    for sign in ["+ aqui", "+ alli", "≠ otro", "≠ sub/dentro"] {
        assert!(screen.contains(sign), "{sign}: {screen}");
    }
    assert!(screen.contains("diferencias con ~/b"), "{screen}");
    h.keys("jdd");
    assert!(!exists(&h, "a/otro") && exists(&h, "b/otro"));
    assert_eq!(rows_of(&h, 0), ["aqui", "sub/dentro"]);
    assert_eq!(rows_of(&h, 1), ["alli", "otro", "sub/dentro"]);
    h.keys(":compare<cr>");
    assert!(h.notice().contains("lista"), "{}", h.notice());
}

#[test]
fn v03_a_pane_without_differences_stays_in_its_directory() {
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("a/igual"), "");
        write(&home.join("a/aqui"), "");
        write(&home.join("b/igual"), "");
        home.join("a")
    });
    h.keys("<tab>:cd<space>~/b<cr><tab>:compare<cr>");
    let panes = &h.state.current_tab().panes;
    assert!(panes[0].is_list() && !panes[1].is_list());
    assert_eq!(rows(&h), ["aqui"]);
}

#[test]
fn v04_moving_is_as_in_a_directory() {
    let mut h = five();
    let mut go = |keys: &str| {
        h.keys(keys);
        row(&h)
    };
    assert_eq!(go("3j"), "a/dos.log");
    assert_eq!(go("G"), "c/sub/cinco.log");
    assert_eq!(go("3G"), "c/cuatro.log");
    assert_eq!(go("gg<c-d>"), "c/sub/cinco.log");
    assert_eq!(go("ggfu"), "b/uno.log", "by its name and not by its path");
    assert_eq!(go(";"), "a/uno.log");
    assert_eq!(go("fc"), "c/cuatro.log");
    assert_eq!(go(";"), "c/sub/cinco.log");
    h.keys("fa");
    assert!(h.notice().contains("«a»"), "{}", h.notice());
}

#[test]
fn v05_three_files_of_three_directories_go_and_come_back() {
    let mut h = five();
    let before = disk(&h);
    h.keys("3dd");
    for gone in ["p/a/uno.log", "p/b/uno.log", "p/c/cuatro.log"] {
        assert!(!exists(&h, gone), "{gone}");
    }
    assert_eq!(h.register('"'), ["uno.log", "uno.log", "cuatro.log"]);
    assert_eq!(rows(&h), ["a/dos.log", "c/sub/cinco.log"]);
    h.keys("u");
    assert_eq!(rows(&h), FIVE);
    assert_eq!(disk(&h), before);
    h.keys("<c-r>");
    assert_eq!(rows(&h), ["a/dos.log", "c/sub/cinco.log"]);
    h.keys("u");
    assert_eq!(rows(&h), FIVE);
}

#[test]
fn v06_repeat_visual_and_marks() {
    let mut h = five();
    h.keys("2dd");
    assert_eq!(rows(&h), ["c/cuatro.log", "a/dos.log", "c/sub/cinco.log"]);
    h.keys(".");
    assert_eq!(rows(&h), ["c/sub/cinco.log"]);
    h.keys("uu");
    assert_eq!(rows(&h), FIVE);
    h.keys("ggjVjd");
    assert_eq!(rows(&h), ["a/uno.log", "a/dos.log", "c/sub/cinco.log"]);
    h.keys("uggtGtdd");
    assert_eq!(rows(&h), ["b/uno.log", "c/cuatro.log", "a/dos.log"]);
    h.keys("u:2,3delete<cr>");
    assert_eq!(rows(&h), ["a/uno.log", "a/dos.log", "c/sub/cinco.log"]);
}

#[test]
fn v07_files_with_the_same_name_are_told_apart() {
    let mut h = five();
    h.keys("jt");
    assert_eq!(h.state.pane().marked.len(), 1);
    h.keys("ggdd");
    assert!(exists(&h, "p/a/uno.log") && !exists(&h, "p/b/uno.log"));
    h.keys("ujcwX<cr>");
    assert_eq!(row(&h), "c/cuatro.logX");
    h.keys("u2GcwX<cr>");
    assert_eq!(text(&h, "p/a/uno.log"), "a/uno.log");
    assert_eq!(text(&h, "p/b/uno.logX"), "b/uno.log");
    assert_eq!(rows(&h)[..2], ["a/uno.log", "b/uno.logX"]);
}

#[test]
fn v08_a_directory_and_something_inside_it() {
    let both = ["c/sub/cinco.log", "c/sub", "a/uno.log"];
    let mut h = harness();
    list(&mut h, &both);
    h.keys("2dd");
    assert!(!exists(&h, "p/c/sub"));
    assert_eq!(rows(&h), ["a/uno.log"]);
    assert_eq!(h.notice(), "1 fichero a la papelera · p pega, u deshace");
    h.keys("u");
    assert_eq!(rows(&h), both, "{}", h.notice());
    h.keys("gg2yy");
    assert_eq!(h.register('"'), ["sub"]);
    h.keys("gg2DDs");
    assert!(!exists(&h, "p/c/sub"), "{}", h.notice());
    assert_eq!(rows(&h), ["a/uno.log"]);

    for (key, moved) in [("<f5>", false), ("<f6>", true)] {
        let mut h = harness();
        h.keys("<tab>:cd<space>~/destino<cr><tab>");
        list(&mut h, &both);
        h.keys(&format!(":1,2select<cr>{key}"));
        assert_eq!(h.names("destino"), ["sub"], "{}", h.notice());
        assert_eq!(h.names("destino/sub"), ["cinco.log", "seis.log"]);
        assert_eq!(exists(&h, "p/c/sub"), !moved);
        assert!(h.notice().starts_with("1 "), "{}", h.notice());
    }
}

#[test]
fn v09_copies_come_from_each_real_directory() {
    let some = ["a/uno.log", "b/tres.log", "c/sub/cinco.log"];
    let there = ["cinco.log", "tres.log", "uno.log"];
    let mut h = harness();
    list(&mut h, &some);
    h.keys("3yy:cd<space>~/destino<cr>p");
    assert_eq!(h.names("destino"), there);
    assert_eq!(text(&h, "destino/cinco.log"), "c/sub/cinco.log");
    for (key, moved) in [("<f5>", false), ("<f6>", true)] {
        let mut h = harness();
        h.keys("<tab>:cd<space>~/destino<cr><tab>");
        list(&mut h, &some);
        h.keys(&format!(":%select<cr>{key}"));
        assert_eq!(h.names("destino"), there);
        assert_eq!(exists(&h, "p/b/tres.log"), !moved);
        assert_eq!(rows(&h).is_empty(), moved);
        h.keys("u");
        assert!(h.names("destino").is_empty());
        assert_eq!(rows(&h), some);
    }
}

#[test]
fn v10_repeated_names_are_asked_about_before_anything() {
    // `F5` and `F6` go to the other pane; the others put a register.
    for way in ["p", "P", "al", "<f5>", "<f6>", ":copy", ":move"] {
        for number in [false, true] {
            let mut h = harness();
            h.keys("<tab>:cd<space>~/destino<cr><tab>");
            list(&mut h, &["a/uno.log", "b/uno.log", "c/cuatro.log"]);
            let before = disk(&h);
            match way {
                "p" | "P" | "al" => h.keys(&format!("3yy<tab>{way}")),
                _ if way.starts_with(':') => h.keys(&format!(":%{}<cr>", &way[1..])),
                _ => h.keys(&format!(":%select<cr>{way}")),
            };
            assert!(asks_for_numbers(&h), "{way}: {}", h.notice());
            assert_eq!(disk(&h), before, "{way}");
            h.keys(if number { "s" } else { "n" });
            if !number {
                assert_eq!(disk(&h), before, "{way}");
                continue;
            }
            let there = ["cuatro.log", "uno (2).log", "uno.log"];
            assert_eq!(h.names("destino"), there, "{way}: {}", h.notice());
            assert_eq!(text(&h, "destino/uno.log"), "a/uno.log", "{way}");
            assert_eq!(text(&h, "destino/uno (2).log"), "b/uno.log", "{way}");
            let moved = matches!(way, "P" | "<f6>" | ":move");
            assert_eq!(exists(&h, "p/b/uno.log"), !moved, "{way}");
        }
    }
}

#[test]
fn v10_one_that_is_already_there_keeps_its_name() {
    let mut h = harness();
    h.keys("<tab>:cd<space>~/p/b<cr><tab>");
    list(&mut h, &["a/uno.log", "b/uno.log"]);
    h.keys(":%select<cr><f6>");
    assert!(asks_for_numbers(&h), "{}", h.notice());
    h.keys("s");
    assert_eq!(text(&h, "p/b/uno.log"), "b/uno.log");
    assert_eq!(text(&h, "p/b/uno (2).log"), "a/uno.log");
}

#[test]
fn v10_what_was_there_before_is_still_a_conflict() {
    let mut h = harness();
    write(&h.home.join("destino/uno.log"), "antiguo");
    h.keys("<tab>:cd<space>~/destino<cr><tab>");
    list(&mut h, &["a/uno.log", "b/uno.log"]);
    h.keys(":%select<cr><f5>s");
    assert_eq!(text(&h, "destino/uno.log"), "antiguo");
    assert_eq!(text(&h, "destino/uno (2).log"), "b/uno.log");
    assert!(h.state.jobs.iter().any(|j| j.conflicts.len() == 1));
}

#[test]
fn v11_nothing_is_put_into_a_list() {
    let mut h = harness();
    h.keys("yy");
    list(&mut h, &FIVE);
    let before = disk(&h);
    for keys in [
        "p",
        "P",
        "al",
        "rl",
        "<f7>",
        ":mkdir<space>x<cr>",
        ":touch<space>x<cr>",
    ] {
        h.keys(keys);
        assert!(matches!(h.state.mode, Mode::Normal), "{keys}");
        assert!(
            h.notice().contains("no es un directorio"),
            "{keys}: {}",
            h.notice()
        );
    }
    h.keys("<tab>gg");
    for keys in ["<f5>", "<f6>", ":copy<cr>", ":move<cr>"] {
        h.keys(keys);
        assert!(
            h.notice().contains("no es un directorio"),
            "{keys}: {}",
            h.notice()
        );
    }
    assert_eq!(disk(&h), before);
    h.keys("<tab>:touch<space>a/uno.log<cr>");
    assert!(!h.notice().contains("no es un"), "{}", h.notice());
}

#[test]
fn v12_renaming_in_the_row_changes_only_the_name() {
    let mut h = five();
    h.keys("2GccX/Y<cr>");
    assert!(matches!(h.state.mode, Mode::Rename(_)), "{}", h.notice());
    h.keys("<esc>ccotro<cr>");
    assert_eq!(text(&h, "p/b/otro"), "b/uno.log");
    assert_eq!(rows(&h)[..3], ["a/uno.log", "b/otro", "c/cuatro.log"]);
    assert_eq!(row(&h), "b/otro");
    h.keys("u");
    assert_eq!(rows(&h), FIVE);
    assert_eq!(row(&h), "b/uno.log");
    h.keys("<c-r>");
    assert_eq!(rows(&h)[1], "b/otro");
}

/// The names given to the editor, and its answer.
fn edit(h: &mut Harness, answer: &str) -> String {
    let Some(Effect::EditNames { id, text }) = h.others.pop() else {
        panic!("no editor: {}", h.notice());
    };
    let answer = Some(answer.as_bytes().to_vec());
    let effects = h.state.message(Message::Edited { id, text: answer });
    h.carry_out(effects);
    String::from_utf8(text).unwrap()
}

fn refused(h: &mut Harness, reason: &str) {
    let Mode::Confirm(question @ Question::EditAgain { .. }) = &h.state.mode else {
        panic!("not refused: {:?} {}", h.state.mode, h.notice());
    };
    let asked = h.asked(question);
    assert!(asked.contains(reason), "{asked}");
    h.keys("n");
}

#[test]
fn v13_renaming_many_checks_each_directory() {
    let mut h = harness();
    let some = ["a/uno.log", "b/uno.log", "c/cuatro.log"];
    list(&mut h, &some);
    let before = disk(&h);

    h.keys("VGcw");
    let text = edit(&mut h, "a/uno.log\na/dos.log\nc/cuatro.log\n");
    assert_eq!(text, "a/uno.log\nb/uno.log\nc/cuatro.log\n");
    refused(&mut h, "solo se cambia el nombre");
    h.keys("VGcw");
    edit(&mut h, "uno.log\nb/uno.log\nc/cuatro.log\n");
    refused(&mut h, "solo se cambia el nombre");
    // Not in the list, but in the directory.
    h.keys("VGcw");
    edit(&mut h, "a/x\nb/tres.log\nc/y\n");
    refused(&mut h, "ya existe");
    assert_eq!(disk(&h), before);

    h.keys("VGcw");
    edit(&mut h, "a/mismo\nb/mismo\nc/otro\n");
    assert_eq!(rows(&h), ["a/mismo", "b/mismo", "c/otro"], "{}", h.notice());
    assert_eq!(self::text(&h, "p/b/mismo"), "b/uno.log");
    h.keys("u");
    assert_eq!(rows(&h), some);
    assert_eq!(disk(&h), before);

    h.keys(":%select<cr>cW");
    assert_eq!(edit(&mut h, "a/1\nb/2\nc/3\n"), "a/uno\nb/uno\nc/cuatro\n");
    assert_eq!(rows(&h), ["a/1.log", "b/2.log", "c/3.log"]);
}

#[test]
fn v13_not_a_directory_and_something_inside_it() {
    let mut h = harness();
    list(&mut h, &["c/sub", "c/sub/cinco.log"]);
    h.keys("VGcw");
    assert!(h.others.is_empty());
    assert!(h.notice().contains("dentro"), "{}", h.notice());
}

#[test]
fn v13_names_can_be_swapped() {
    let mut h = harness();
    list(&mut h, &["a/uno.log", "a/dos.log", "b/uno.log"]);
    h.keys("Vjcw");
    edit(&mut h, "a/dos.log\na/uno.log\n");
    assert_eq!(rows(&h), ["a/dos.log", "a/uno.log", "b/uno.log"]);
    assert_eq!(text(&h, "p/a/dos.log"), "a/uno.log");
    h.keys("u");
    assert_eq!(rows(&h), ["a/uno.log", "a/dos.log", "b/uno.log"]);
}

#[test]
fn v14_what_is_inside_a_renamed_directory_stays() {
    let mut h = harness();
    list(&mut h, &["c/sub/cinco.log", "c", "c/sub", "a/uno.log"]);
    h.keys("jccd<cr>");
    let new = ["d/sub/cinco.log", "d", "d/sub", "a/uno.log"];
    assert_eq!(rows(&h), new);
    h.keys("3Gccs<cr>");
    assert_eq!(rows(&h), ["d/s/cinco.log", "d", "d/s", "a/uno.log"]);
    h.keys("uu");
    assert_eq!(rows(&h), ["c/sub/cinco.log", "c", "c/sub", "a/uno.log"]);
    // Away and back, with what is inside.
    h.keys("2Gdd");
    assert_eq!(rows(&h), ["a/uno.log"]);
    h.keys("u");
    assert_eq!(rows(&h).len(), 4);
}

#[test]
fn v14_a_name_left_free_can_be_used_and_undone() {
    let mut h = harness();
    list(&mut h, &["a/uno.log", "a/dos.log"]);
    h.keys("ddccuno.log<cr>");
    assert_eq!(rows(&h), ["a/uno.log"]);
    h.keys("u");
    assert_eq!(rows(&h), ["a/dos.log"]);
    h.keys("u");
    assert_eq!(rows(&h), ["a/uno.log", "a/dos.log"]);
}

#[test]
fn v15_entries_leave_the_list_and_the_disk_stays() {
    let mut h = five();
    let before = disk(&h);
    h.keys("jzd");
    assert_eq!(rows(&h).len(), 4);
    assert_eq!(row(&h), "c/cuatro.log");
    h.keys("gg3zd");
    assert_eq!(rows(&h), ["c/sub/cinco.log"]);
    assert_eq!(disk(&h), before);
    list(&mut h, &FIVE);
    h.keys("jVjzd");
    assert_eq!(rows(&h), ["a/uno.log", "a/dos.log", "c/sub/cinco.log"]);
    h.keys("ggtGtzd");
    assert_eq!(rows(&h), ["a/dos.log"]);
    assert_eq!(disk(&h), before);
    list(&mut h, &FIVE);
    h.keys("2zddd");
    assert!(!exists(&h, "p/c/cuatro.log"));
    assert_eq!(rows(&h), ["a/dos.log", "c/sub/cinco.log"]);
    h.keys("u");
    assert_eq!(rows(&h).len(), 3, "what was taken out does not come back");
    h.keys("ghzd");
    assert!(h.notice().contains("lista"), "{}", h.notice());
}

#[test]
fn v16_to_the_real_directory_and_out_of_the_list() {
    let mut h = harness();
    h.keys("fc");
    list(
        &mut h,
        &[".oculto/siete.log", "a/uno.log", "c/sub/cinco.log"],
    );
    h.keys("Ggf");
    assert_eq!(
        (h.dir(), h.cursor()),
        ("~/p/c/sub".into(), "cinco.log".into())
    );
    h.keys("<c-o>h");
    assert_eq!((h.dir(), h.cursor()), ("~/p".into(), "c".into()));
    assert!(!h.state.pane().is_list());
    h.keys("<c-o>gh");
    assert_eq!((h.dir(), h.cursor()), ("~/p".into(), "c".into()));
    h.keys("gh");
    assert_eq!(
        (h.dir(), h.cursor()),
        ("~".into(), "p".into()),
        "one level up"
    );
    h.keys("gf");
    assert!(h.notice().contains("lista"), "{}", h.notice());

    let mut h = harness();
    write(&h.home.join("p/a/.escondido"), "");
    list(&mut h, &["a/.escondido"]);
    h.keys("gf");
    assert_eq!((h.dir(), h.cursor()), ("~/p/a".into(), ".escondido".into()));
}

#[test]
fn v17_coming_back_finds_the_list_as_it_was() {
    let mut h = harness();
    let some = ["c/sub", "b/uno.log", "a/uno.log", "a/dos.log", "suelto.txt"];
    list(&mut h, &some);
    h.keys("=o<cr>:sort<space>-name<cr>gg");
    let shown = rows(&h);
    assert_eq!(shown, ["b/uno.log", "a/uno.log", "suelto.txt", "a/dos.log"]);
    h.keys("jt=<bs><cr>ggl");
    assert_eq!(h.dir(), "~/p/c/sub");
    assert_eq!(h.names_shown(), ["cinco.log", "seis.log"], "its own order");
    assert!(h.state.pane().marked.is_empty());
    h.keys("<c-o>");
    assert_eq!(row(&h), "c/sub");
    assert_eq!(h.state.pane().marked.len(), 1);
    assert!(h.state.pane().sort.reverse);
    h.keys("=uno<cr>gg");
    fs::remove_file(h.home.join("p/b/uno.log")).unwrap();
    h.keys("gf<c-o>");
    assert_eq!(h.state.pane().filter.text(), "uno");
    assert_eq!(rows(&h), ["a/uno.log"], "without what is gone");
}

#[test]
fn v18_what_another_program_deletes_leaves_the_screen() {
    let mut h = five();
    let dir = h.home.join("p/b");
    assert!(h.state.watched().contains(&dir), "{:?}", h.state.watched());
    fs::remove_file(dir.join("uno.log")).unwrap();
    h.changed(&dir);
    assert_eq!(rows(&h).len(), 4);
    assert!(!rows(&h).contains(&"b/uno.log".to_string()));
}

#[test]
fn v18_only_the_directories_of_the_rows_on_screen_are_watched() {
    let mut h = Harness::new((60, 20), "", |home| {
        for i in 0..200 {
            write(&home.join(format!("d/{i:03}/f")), "");
        }
        home.join("d")
    });
    let files: Vec<String> = (0..200).map(|i| format!("{i:03}/f")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    list(&mut h, &files);
    assert!(h.state.watched().len() < 25, "{}", h.state.watched().len());
    h.keys("G");
    let last = h.home.join("d/199");
    assert!(h.state.watched().contains(&last));
}

#[test]
fn v19_if_one_is_missing_none_is_touched() {
    for (keys, answer) in [
        ("5dd", ""),
        ("5DD", "s"),
        (":%select<cr><f6>", ""),
        (":%chmod<space>600<cr>", ""),
    ] {
        let mut h = harness();
        h.keys("<tab>:cd<space>~/destino<cr><tab>");
        list(
            &mut h,
            &[
                "a/uno.log",
                "b/tres.log",
                "c/cuatro.log",
                "a/dos.log",
                "c/sub/cinco.log",
            ],
        );
        fs::remove_file(h.home.join("p/c/cuatro.log")).unwrap();
        let before = disk(&h);
        h.keys(keys).keys(answer);
        assert_eq!(disk(&h), before, "{keys}");
        assert!(
            h.notice().contains("no se ha tocado"),
            "{keys}: {}",
            h.notice()
        );
        assert_eq!(rows(&h).len(), 4, "{keys}");
    }
}

#[test]
fn v20_filter_marks_and_order() {
    let mut h = five();
    h.keys("=^b/<cr>");
    assert_eq!(rows(&h), ["b/uno.log"]);
    h.keys("=<esc>:filter!<space>sub/<cr>");
    assert_eq!(rows(&h), ["c/sub/cinco.log"]);
    h.keys("=<esc>:select<space>a/*<cr>");
    assert_eq!(h.state.pane().marked.len(), 2, "{}", h.notice());
    let before = disk(&h);
    h.keys("=^b<cr>dd");
    assert!(h.notice().contains("oculta"), "{}", h.notice());
    assert_eq!(disk(&h), before);
    h.keys("=<esc><esc>gg:search<space>c/<cr>");
    assert_eq!(row(&h), "c/cuatro.log");
    h.keys("n");
    assert_eq!(row(&h), "c/sub/cinco.log");
    h.keys("Sggjr<cr>");
    let names = ["b/uno.log", "a/uno.log"];
    h.keys(":sort<space>name<cr>");
    assert_ne!(rows(&h), FIVE);
    assert!(names.iter().all(|n| rows(&h).contains(&n.to_string())));
    h.keys("S");
    assert!(h.screen().contains("orden original"), "{}", h.screen());
    h.keys("G<cr>");
    assert_eq!(rows(&h), FIVE);
    h.keys("za");
    assert!(h.notice().contains("lista"), "{}", h.notice());
    h.keys("ghS");
    assert!(!h.screen().contains("orden original"));
}

#[test]
fn v21_macros_work_from_the_origin() {
    let config = "[behavior]\nshell = true\n";
    let odd = ["a b/it's", "-x/-y", "$HOME/;ls"];
    let mut h = Harness::new((120, 40), config, |home| {
        for name in odd {
            write(&home.join("p").join(name), name);
        }
        write(&home.join("fuera/z"), "fuera");
        home.join("p")
    });
    let outside = h.home.join("fuera/z").to_string_lossy().into_owned();
    let mut files = odd.to_vec();
    files.push(&outside);
    list(&mut h, &files);
    let mut run = |line: &str| {
        h.keys(line);
        let Some(Effect::Run(run)) = h.others.pop() else {
            panic!("{line}: {}", h.notice());
        };
        assert_eq!(run.dir, h.home.join("p"));
        let out = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(&run.script)
            .current_dir(&run.dir)
            .envs(run.env.iter().map(|(name, value)| (name, value)))
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(run(":%!cat<space>%f<cr>"), "a b/it's-x/-y$HOME/;lsfuera");
    assert_eq!(run("2G:!cat<space>%c<cr>"), "-x/-y");
    assert_eq!(run(":!echo<space>%c:t<space>%c:h<cr>"), "./-y ./-x\n");
    h.keys("<tab>:!echo<space>%C<cr>");
    let Some(Effect::Run(run)) = h.others.pop() else {
        panic!("{}", h.notice());
    };
    assert_eq!(run.env[0].1, h.home.join("p/-x/-y"), "whole from the other");
}

#[test]
fn v22_marks_inside_a_list_and_from_elsewhere() {
    let mut h = five();
    h.keys("2Gmxgg'x");
    assert_eq!(row(&h), "b/uno.log");
    assert!(h.state.pane().is_list());
    h.keys("Gzd'x");
    assert!(h.state.pane().is_list());
    h.keys("zd'x");
    assert!(!h.state.pane().is_list(), "no longer in the list");
    assert_eq!((h.dir(), h.cursor()), ("~/p/b".into(), "uno.log".into()));
    h.keys("<c-o>gg:'a,.select<cr>");
    assert!(h.notice().contains("marca"), "{}", h.notice());
}

#[test]
fn the_other_pane_the_tabs_and_the_session() {
    let mut h = harness();
    h.keys("fb");
    list(&mut h, &FIVE);
    h.keys("G<a-i>");
    let other = &h.state.current_tab().panes[1];
    assert_eq!(other.dir(), h.home.join("p/c/sub"));
    assert_eq!(other.current().unwrap().name, "cinco.log");
    h.keys("T");
    assert_eq!(rows(&h), FIVE);
    h.keys("Q<c-u>");
    assert_eq!(rows_of(&h, 1), FIVE);
    h.keys("<c-u>");
    let saved = h.state.snapshot();
    let pane = &saved.tabs[0].panes[0];
    assert_eq!(pane.dir, h.home.join("p"));
    assert_eq!(pane.sort, "name");
    assert_eq!(pane.cursor, PathBuf::from("b"));
    assert_eq!(pane.history, [h.home.join("p")]);
    assert_eq!(pane.history_at, 0);
}

#[test]
fn the_left_column_shows_where_h_leads() {
    let mut h = sized((160, 45));
    h.keys("fb");
    list(&mut h, &FIVE);
    let screen = h.screen();
    let first = screen.lines().nth(1).unwrap();
    assert!(first.starts_with("\"╭ ~/p ─"), "{first}");
    assert!(screen.contains("│▌ b "), "{screen}");
}

/// What the watcher says when another program renames, from the home.
fn told(h: &mut Harness, from: &str, to: &str) {
    let (from, to) = (h.home.join(from), h.home.join(to));
    let dir = from.parent().unwrap().to_path_buf();
    h.renamed(vec![(from, to)]);
    h.changed(&dir);
}

fn rename_outside(h: &mut Harness, from: &str, to: &str) {
    fs::rename(h.home.join(from), h.home.join(to)).unwrap();
    told(h, from, to);
}

fn marked(h: &Harness) -> Vec<PathBuf> {
    let marked = &h.state.pane().marked;
    let mut marked: Vec<PathBuf> = marked
        .iter()
        .map(|p| p.strip_prefix(&h.home).unwrap().to_path_buf())
        .collect();
    marked.sort();
    marked
}

#[test]
fn v26_a_name_from_outside_keeps_place_mark_and_cursor() {
    let mut h = five();
    h.keys("2Gt");
    rename_outside(&mut h, "p/b/uno.log", "p/b/z.log");
    let new = [
        "a/uno.log",
        "b/z.log",
        "c/cuatro.log",
        "a/dos.log",
        "c/sub/cinco.log",
    ];
    assert_eq!(rows(&h), new);
    assert_eq!(row(&h), "b/z.log");
    assert_eq!(marked(&h), [PathBuf::from("p/b/z.log")]);
    // It is the same entry: it comes back to the same place.
    h.keys("ddu");
    assert_eq!(rows(&h), new);
    assert_eq!(text(&h, "p/b/z.log"), "b/uno.log");
    // With another order and a filter, the original place is still known.
    h.keys(":sort<space>name<cr>=log<cr>");
    rename_outside(&mut h, "p/a/uno.log", "p/a/zz.log");
    assert_eq!(rows(&h).last().unwrap(), "a/zz.log");
    h.keys("=<esc>SG<cr>");
    assert_eq!(rows(&h)[0], "a/zz.log");
}

#[test]
fn v26_both_ends_of_a_selection_are_followed() {
    let mut h = five();
    h.keys("2GVj");
    rename_outside(&mut h, "p/b/uno.log", "p/b/z.log");
    rename_outside(&mut h, "p/c/cuatro.log", "p/c/y.log");
    assert!(matches!(h.state.mode, Mode::Visual));
    assert_eq!(h.state.pane().selection(), Some((1, 2)));
    // The file above goes under the name of the first one.
    rename_outside(&mut h, "p/a/uno.log", "p/a/dos.log");
    assert_eq!(
        rows(&h),
        ["a/dos.log", "b/z.log", "c/y.log", "c/sub/cinco.log"]
    );
    assert_eq!(h.state.pane().selection(), Some((1, 2)));
    h.keys("<esc>");
    rename_outside(&mut h, "p/b/z.log", "p/b/x.log");
    h.keys("Ggvd");
    assert_eq!(rows(&h), ["a/dos.log", "c/sub/cinco.log"]);
}

#[test]
fn v26_a_list_left_behind_follows_what_is_seen_from_elsewhere() {
    let mut h = five();
    h.keys("2Gtgf");
    assert_eq!(h.dir(), "~/p/b");
    rename_outside(&mut h, "p/b/uno.log", "p/b/z.log");
    h.keys("<c-o>");
    assert_eq!(rows(&h)[1], "b/z.log");
    assert_eq!(row(&h), "b/z.log");
    assert_eq!(marked(&h), [PathBuf::from("p/b/z.log")]);
}

#[test]
fn v26_a_directory_takes_what_is_listed_inside() {
    let mut h = harness();
    list(&mut h, &["c/sub/cinco.log", "c/sub", "a/uno.log", "c"]);
    h.keys("t");
    rename_outside(&mut h, "p/c/sub", "p/c/s");
    assert_eq!(rows(&h), ["c/s/cinco.log", "c/s", "a/uno.log", "c"]);
    assert_eq!(row(&h), "c/s/cinco.log");
    assert_eq!(marked(&h), [PathBuf::from("p/c/s/cinco.log")]);
    assert!(h.state.watched().contains(&h.home.join("p/c/s")));
}

#[test]
fn v26_a_file_that_takes_a_listed_name() {
    // Both in the list: the row of the one that moved is left.
    let mut h = five();
    h.keys("4GtggG4G");
    rename_outside(&mut h, "p/a/uno.log", "p/a/dos.log");
    let left = ["a/dos.log", "b/uno.log", "c/cuatro.log", "c/sub/cinco.log"];
    assert_eq!(rows(&h), left);
    assert_eq!(row(&h), "a/dos.log");
    assert!(marked(&h).is_empty(), "the file with the mark is gone");

    // A file written elsewhere and put in its place: it was never listed.
    let mut h = five();
    h.keys("4Gt");
    write(&h.home.join("p/a/.tmp"), "nuevo");
    rename_outside(&mut h, "p/a/.tmp", "p/a/dos.log");
    assert_eq!(rows(&h), FIVE);
    assert_eq!(row(&h), "a/dos.log");
    assert_eq!(marked(&h), [PathBuf::from("p/a/dos.log")]);
}

#[test]
fn v26_what_was_being_read_with_the_old_name_is_read_again() {
    let mut h = five();
    h.keys("2Gt");
    let dir = h.home.join("p/b");
    let late = h.state.message(Message::DirChanged(dir.clone()));
    fs::rename(dir.join("uno.log"), dir.join("z.log")).unwrap();
    let pair = (dir.join("uno.log"), dir.join("z.log"));
    let again = h.state.message(Message::Renamed(vec![pair]));
    assert_eq!(rows(&h)[1], "b/z.log", "without waiting for the disk");
    h.carry_out(late);
    assert_eq!(row(&h), "b/z.log");
    h.carry_out(again);
    h.changed(&dir);
    assert_eq!(rows(&h).len(), 5);
    assert_eq!(row(&h), "b/z.log");
    assert_eq!(marked(&h), [PathBuf::from("p/b/z.log")]);
}

#[test]
fn v26_a_list_read_before_the_news_finds_the_row_again() {
    let new = |h: &Harness| h.home.join("p/b/z.log");
    let early = |keys: &str| {
        let mut h = five();
        h.keys(keys);
        let dir = h.home.join("p/b");
        fs::rename(dir.join("uno.log"), new(&h)).unwrap();
        h.changed(&dir);
        assert_eq!(rows(&h).len(), 4);
        h
    };
    let mut h = early("2Gt");
    told(&mut h, "p/b/uno.log", "p/b/z.log");
    assert_eq!(rows(&h)[1], "b/z.log");
    assert_eq!(row(&h), "b/z.log");
    assert_eq!(marked(&h), [PathBuf::from("p/b/z.log")]);

    let mut h = early("2GVj");
    told(&mut h, "p/b/uno.log", "p/b/z.log");
    assert_eq!(h.state.pane().selection(), Some((1, 2)));

    // Whoever has moved meanwhile stays there.
    let mut h = early("2Gt");
    h.keys("G");
    told(&mut h, "p/b/uno.log", "p/b/z.log");
    assert_eq!(row(&h), "c/sub/cinco.log");
    assert_eq!(marked(&h), [PathBuf::from("p/b/z.log")]);

    // What is deleted does not come back, nor does its mark.
    let mut h = early("2Gt");
    fs::remove_file(new(&h)).unwrap();
    h.changed(&h.home.join("p/b"));
    rename_outside(&mut h, "p/a/uno.log", "p/a/z.log");
    assert_eq!(rows(&h).len(), 4);
    assert!(marked(&h).is_empty());
}

#[test]
fn v26_what_came_back_does_not_take_the_cursor() {
    let mut h = harness();
    list(&mut h, &["a/uno.log", "c/sub", "b/uno.log", "c"]);
    // The cursor falls on `c`, and both come back.
    h.keys("2G2ddggu4G");
    assert_eq!(row(&h), "c");
    rename_outside(&mut h, "p/c", "p/n");
    assert_eq!(rows(&h), ["a/uno.log", "n/sub", "b/uno.log", "n"]);
    assert_eq!(row(&h), "n");
}

#[test]
fn v26_what_ferruxe_renames_is_not_followed_twice() {
    let mut h = harness();
    let some = ["a/uno.log", "a/dos.log", "b/uno.log"];
    list(&mut h, &some);
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = Watcher::start(move |change| {
        let _ = tx.send(change);
    });
    watcher.watch(vec![h.home.join("p/a")]);
    std::thread::sleep(Duration::from_millis(300));
    let echo = |h: &mut Harness| {
        let mut n = 0;
        while let Ok(change) = rx.recv_timeout(Duration::from_millis(500)) {
            n += 1;
            match change {
                Change::Renamed(pairs) => h.renamed(pairs),
                Change::Dir(dir) => h.changed(&dir),
            }
        }
        assert!(n > 0, "the watcher said nothing");
    };
    for (names, new) in [
        // Swapped, and one that takes the name that the other leaves.
        ("a/dos.log\na/uno.log\n", ["a/dos.log", "a/uno.log"]),
        ("a/dos.log\na/tres.log\n", ["a/dos.log", "a/tres.log"]),
        ("a/x\na/uno.log\n", ["a/x", "a/uno.log"]),
    ] {
        h.keys("ggVjcw");
        edit(&mut h, names);
        echo(&mut h);
        assert_eq!(rows(&h)[..2], new);
        assert_eq!(text(&h, &format!("p/{}", new[0])), "a/uno.log");
        h.keys("u");
        echo(&mut h);
        assert_eq!(rows(&h), some);
        assert_eq!(text(&h, "p/a/uno.log"), "a/uno.log");
    }
    h.keys("ggccz<cr>");
    echo(&mut h);
    assert_eq!(rows(&h), ["a/z", "a/dos.log", "b/uno.log"]);
}

#[test]
fn v26_the_watcher_may_speak_before_the_operation_ends() {
    let mut h = harness();
    let some = ["a/uno.log", "a/dos.log", "b/uno.log"];
    list(&mut h, &some);
    h.keys("Vjcw");
    edit(&mut h, "a/dos.log\na/tres.log\n");
    assert_eq!(rows(&h), ["a/dos.log", "a/tres.log", "b/uno.log"]);
    h.state.push_key(parse_keys("u").unwrap()[0]);
    let undo = h.state.step(true).unwrap();
    // Half way: one of the two already has its old name.
    let a = h.home.join("p/a");
    h.renamed(vec![(a.join("tres.log"), a.join("dos.log"))]);
    h.carry_out(undo);
    assert_eq!(rows(&h), some);
    // Once it is over, those names are like any other.
    rename_outside(&mut h, "p/a/dos.log", "p/a/tres.log");
    assert_eq!(rows(&h)[1], "a/tres.log");
}

#[test]
fn v26_if_the_list_does_not_know_yet_nothing_is_touched() {
    let mut h = five();
    fs::rename(h.home.join("p/b/uno.log"), h.home.join("p/b/z.log")).unwrap();
    let before = disk(&h);
    h.keys("5dd");
    assert_eq!(disk(&h), before);
    assert!(h.notice().contains("no se ha tocado"), "{}", h.notice());
}

#[derive(Debug, Clone)]
enum Step {
    Keys(&'static str),
    Rename(u8),
    /// By another program. The odd ones are read before they are known.
    Outside(u8),
}

fn steps() -> impl Strategy<Value = Vec<(u8, Step)>> {
    let step = prop_oneof![
        Just(Step::Keys("dd")),
        Just(Step::Keys("2dd")),
        Just(Step::Keys("zd")),
        Just(Step::Keys("<f6>")),
        Just(Step::Keys("tjt<f6>")),
        Just(Step::Keys("u")),
        Just(Step::Keys("uu")),
        Just(Step::Keys("<c-r>")),
        (0..4_u8).prop_map(Step::Rename),
        (0..4_u8).prop_map(Step::Outside),
    ];
    prop::collection::vec((0..8_u8, step), 1..24)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, ..ProptestConfig::default() })]

    #[test]
    fn v25_no_file_is_lost_and_every_row_exists(steps in steps()) {
        let mut h = harness();
        h.keys("<tab>:cd<space>~/destino<cr><tab>");
        list(&mut h, &["a/uno.log", "c/sub", "b/uno.log", "c", "c/sub/cinco.log", "a", "b/tres.log"]);
        for (at, step) in &steps {
            h.keys(&format!("{}G", at + 1));
            match step {
                Step::Keys(keys) => {
                    h.keys(keys);
                }
                Step::Rename(n) => {
                    h.keys(&format!("ccn{n}<cr>"));
                }
                Step::Outside(n) => {
                    let from = h.state.pane().current_path();
                    let to = from.as_ref().map(|path| path.with_file_name(format!("n{n}")));
                    if let (Some(from), Some(to)) = (from, to)
                        && to.symlink_metadata().is_err()
                    {
                        let from = from.strip_prefix(&h.home).unwrap().to_str().unwrap();
                        let to = to.strip_prefix(&h.home).unwrap().to_str().unwrap();
                        let shown = h.state.pane().len();
                        fs::rename(h.home.join(from), h.home.join(to)).unwrap();
                        if n % 2 == 1 {
                            h.changed(h.home.join(from).parent().unwrap());
                        }
                        told(&mut h, from, to);
                        let now = h.state.pane().current_path();
                        prop_assert_eq!(now, Some(h.home.join(to)), "the cursor");
                        prop_assert_eq!(h.state.pane().len(), shown, "a row lost");
                    }
                }
            }
            // Numbered if it asks; what was there before is left alone.
            if asks_for_numbers(&h) {
                h.keys("s");
            }
            while matches!(h.state.mode, Mode::Conflict { .. }) {
                h.keys("t");
            }
            h.keys("<esc><esc>");
            let pane = h.state.pane();
            let paths: Vec<PathBuf> = (0..pane.len()).map(|i| pane.path(i).unwrap()).collect();
            for path in &paths {
                prop_assert!(path.symlink_metadata().is_ok(), "{path:?} after {step:?}");
            }
            let once: std::collections::HashSet<_> = paths.iter().collect();
            prop_assert_eq!(once.len(), paths.len(), "a row twice after {:?}", step);
        }
        let trashed = everything_in(&h.trash.join("files"));
        let mut contents: Vec<String> = disk(&h)
            .into_iter()
            .chain(trashed)
            .map(|(_, content)| String::from_utf8_lossy(&content).into_owned())
            .filter(|content| FILES.contains(&content.as_str()))
            .collect();
        contents.sort();
        let mut all = FILES.map(String::from).to_vec();
        all.sort();
        prop_assert_eq!(contents, all);
    }
}
