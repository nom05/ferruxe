//! `:compare`, between the directories of the two panes.

mod common;

use std::os::unix::fs::symlink;

use common::{Harness, write};
use ferruxe::core::{Effect, Message, Mode};
use ferruxe::fs::compare::Side;

/// Two directories, `a` in the left pane and `b` in the right one.
fn harness() -> Harness {
    let mut h = Harness::new((120, 40), "", |home| {
        for (name, a, b) in [
            ("igual", "x", "x"),
            ("otro-contenido", "abc", "abd"),
            ("otro-tamano", "a", "aa"),
            ("sub/dentro", "1", "2"),
            ("sub/igual", "1", "1"),
            (".oculto", "1", "2"),
        ] {
            write(&home.join("a").join(name), a);
            write(&home.join("b").join(name), b);
        }
        write(&home.join("a/aqui/f"), "");
        write(&home.join("b/alli"), "");
        symlink("x", home.join("a/enlace")).unwrap();
        symlink("y", home.join("b/enlace")).unwrap();
        write(&home.join("a/tipo/f"), "");
        write(&home.join("b/tipo"), "");
        home.join("a")
    });
    h.keys("<tab>:cd<space>~/b<cr><tab>");
    assert_eq!(h.dir(), "~/a");
    h
}

/// The rows of a pane, with what the comparison said of each.
fn rows(h: &Harness, side: usize) -> Vec<String> {
    let pane = &h.state.current_tab().panes[side];
    assert!(pane.is_list(), "no list: {}", h.notice());
    let row = |i| {
        let entry = pane.entry(i).unwrap();
        let sign = match entry.sign.unwrap() {
            Side::OnlyLeft | Side::OnlyRight => '+',
            Side::Different => '≠',
            Side::Unknown => '?',
        };
        format!("{sign} {}", pane.label(entry).to_string_lossy())
    };
    (0..pane.len()).map(row).collect()
}

#[test]
fn d01_lists_what_is_only_on_one_side_or_differs() {
    let mut h = harness();
    h.keys(":compare<cr>");
    let both = [
        "≠ enlace",
        "≠ otro-contenido",
        "≠ otro-tamano",
        "≠ sub/dentro",
        "≠ tipo",
    ];
    assert_eq!(rows(&h, 0), [&["+ aqui"], &both[..]].concat());
    assert_eq!(rows(&h, 1), [&["+ alli"], &both[..]].concat());
    assert_eq!(h.notice(), "6 en este panel y 6 en el otro");
    assert!(h.state.pane().marked.is_empty());
    h.keys("jjjjgf");
    assert_eq!((h.dir(), h.cursor()), ("~/a/sub".into(), "dentro".into()));
}

#[test]
fn d01_hidden_files_count_when_shown() {
    let mut h = harness();
    h.keys("za:compare<cr>");
    assert!(rows(&h, 0).contains(&"≠ .oculto".to_string()));
}

#[test]
fn d01_equal_directories_say_so() {
    let mut h = Harness::twenty();
    h.keys("<tab>:cd<space>~<cr>:mkdir<space>e<cr>:cd<space>e<cr><tab>");
    h.keys(":mkdir<space>../f<cr>:cd<space>../f<cr>:compare<cr>");
    assert_eq!(h.notice(), "los dos directorios son iguales");
    h.keys(":cd<space>../e<cr>:compare<cr>");
    assert!(h.notice().contains("mismo directorio"), "{}", h.notice());
}

#[test]
fn d02_with_a_bang_the_differences_are_marked_in_both_panes() {
    let mut h = harness();
    h.keys(":compare!<cr>q");
    let marked = |side: usize| {
        let mut names: Vec<_> = h.state.current_tab().panes[side]
            .marked
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
            .collect();
        names.sort();
        names
    };
    let both = ["enlace", "otro-contenido", "otro-tamano", "sub", "tipo"];
    let mut left = vec!["aqui"];
    left.extend(both);
    left.sort_unstable();
    let mut right = vec!["alli"];
    right.extend(both);
    right.sort_unstable();
    assert_eq!(marked(0), left);
    assert_eq!(marked(1), right);
}

#[test]
fn d03_it_is_asked_of_a_worker_and_can_be_cancelled() {
    let mut h = harness();
    // Without the harness, so that the answer does not arrive at once.
    for key in ferruxe::input::parse_keys(":compare<cr>").unwrap() {
        h.state.push_key(key);
        while let Some(effects) = h.state.step(true) {
            if let Some(Effect::CompareDirs { id, .. }) = effects
                .iter()
                .find(|e| matches!(e, Effect::CompareDirs { .. }))
            {
                let id = *id;
                assert!(matches!(h.state.mode, Mode::Comparing { .. }));
                h.state
                    .push_key(ferruxe::input::parse_keys("<esc>").unwrap()[0]);
                let effects = h.state.step(true).unwrap();
                assert!(effects.contains(&Effect::CancelCompare));
                assert!(matches!(h.state.mode, Mode::Normal));
                // A late answer changes nothing.
                h.state.message(Message::Compared {
                    id,
                    result: Ok(Default::default()),
                });
                assert_eq!(h.notice(), "comparación cancelada");
                return;
            }
        }
    }
    panic!("nothing was asked");
}
