mod common;

use common::{Harness, write};
use ferruxe::core::{Effect, Mode};
use proptest::prelude::*;

/// Runs the keys on `f01`…`f20` and gives the file under the cursor.
fn after(keys: &str) -> String {
    let mut h = Harness::twenty();
    h.keys(keys);
    assert_eq!(
        h.state.parser.pending(),
        "",
        "{keys} left something pending"
    );
    h.cursor()
}

#[test]
fn g01_count_moves_down() {
    assert_eq!(after("5j"), "f06");
}

#[test]
fn g02_counts_chain() {
    assert_eq!(after("5j3k"), "f03");
}

#[test]
fn g03_too_far_stops_at_the_last_file() {
    let mut h = Harness::twenty();
    h.keys("50j");
    assert_eq!(h.cursor(), "f20");
    assert_eq!(h.notice(), "");
    assert_eq!(after("50j99k"), "f01");
}

#[test]
fn g04_go_to_position() {
    assert_eq!(after("12G"), "f12");
    assert_eq!(after("12gg"), "f12");
    assert_eq!(after("G"), "f20");
    assert_eq!(after("Ggg"), "f01");
    assert_eq!(after("99G"), "f20");
}

#[test]
fn g05_zero_continues_the_count() {
    assert_eq!(after("10j"), "f11");
}

#[test]
fn g13_escape_cancels_the_count() {
    assert_eq!(after("5<esc>j"), "f02");
}

#[test]
fn g16_count_moves_between_tabs() {
    let mut h = Harness::twenty();
    h.keys("TTTT");
    assert_eq!((h.state.tabs.len(), h.state.tab), (5, 4));
    h.keys("3H");
    assert_eq!(h.state.tab, 1, "second tab");
    h.keys("2L");
    assert_eq!(h.state.tab, 3);
    h.keys("QQQQ");
    assert_eq!(h.state.tabs.len(), 1);
    h.keys("Q");
    assert_eq!(h.others, [Effect::Quit { save: true }]);
}

#[test]
fn g18_an_invalid_key_after_an_operator_changes_nothing() {
    for keys in ["dx", "df", "dl", "d<f9>", "\"add<esc>\"a3dz"] {
        let mut h = Harness::twenty();
        h.keys(keys);
        assert_eq!(h.cursor(), "f01", "{keys}");
        assert_eq!(h.state.pane().len(), 20);
        assert_eq!(h.state.parser.pending(), "");
        assert_ne!(h.notice(), "");
    }
}

#[test]
fn operators_are_understood_and_announce_phase_2() {
    for (keys, files) in [
        ("dd", 1),
        ("3dd", 3),
        ("d4j", 5),
        ("2d3j", 7),
        ("18GdG", 3),
        ("5jd2k", 3),
        ("5jdgg", 6),
        ("V3jd", 4),
        ("ma4jd'a", 5),
        ("y50j", 20),
        ("DD", 1),
    ] {
        let mut h = Harness::twenty();
        h.keys(keys);
        let notice = h.notice();
        assert!(
            notice.contains(&format!(" {files} fichero")),
            "{keys}: {notice}"
        );
        assert!(notice.contains("fase 2"), "{keys}: {notice}");
        assert!(matches!(h.state.mode, Mode::Normal));
        assert_eq!(h.state.pane().len(), 20);
    }
}

#[test]
fn find_repeats_and_wraps_only_on_its_own() {
    let mut h = Harness::new((120, 40), "", |home| {
        for name in ["a1", "a2", "b1", "a3", "b2", "c"] {
            write(&home.join("d").join(name), "");
        }
        home.join("d")
    });
    // Sorted: a1 a2 a3 b1 b2 c
    let mut go = |keys: &str| {
        h.keys(keys);
        h.cursor()
    };
    assert_eq!(go("fb"), "b1");
    assert_eq!(go(";"), "b2");
    assert_eq!(go(";"), "b1");
    assert_eq!(go("2Fa"), "a2");
    assert_eq!(go(";"), "a1");
    assert_eq!(go(";"), "a3");
    assert_eq!(go("gg3fa"), "a1", "counts wrap too");
    assert_eq!(go("fa"), "a2");
    h.keys(",");
    assert_eq!(h.cursor(), "a2", "`,` waits: it is also a prefix");
    h.timeout();
    assert_eq!(h.cursor(), "a1");
    h.keys("Gfc");
    assert_eq!(h.cursor(), "c");
    h.keys("fz");
    assert_eq!(h.cursor(), "c");
    assert!(h.notice().contains("«z»"));
    h.keys("Vfa");
    assert_eq!(h.cursor(), "c", "a selection does not wrap");
}

#[test]
fn directories_history_and_marks() {
    let mut h = Harness::new((120, 40), "[marks]\nh = \"~/\"\n", |home| {
        for name in ["a/b/c/f", "a/z", "a/b/y"] {
            write(&home.join(name), "");
        }
        std::os::unix::fs::symlink("b", home.join("a/enlace")).unwrap();
        home.join("a")
    });
    assert_eq!(h.cursor(), "b");
    h.keys("ll");
    assert_eq!(h.dir(), "~/a/b/c");
    h.keys("2h");
    assert_eq!((h.dir(), h.cursor()), ("~/a".into(), "b".into()));
    h.keys("jl");
    assert_eq!(h.dir(), "~/a/enlace", "links keep their path");
    h.keys("jmxh");
    assert_eq!((h.dir(), h.cursor()), ("~/a".into(), "enlace".into()));
    h.keys("'x");
    assert_eq!((h.dir(), h.cursor()), ("~/a/enlace".into(), "y".into()));
    h.keys("'h");
    assert_eq!(h.dir(), "~");
    h.keys("2<c-o>");
    assert_eq!(h.dir(), "~/a");
    h.keys("<c-i>");
    assert_eq!(h.dir(), "~/a/enlace");
    h.keys("99<c-o>");
    assert_eq!(h.dir(), "~/a");
    h.keys("'q");
    assert!(h.notice().contains("no existe"));
}

#[test]
fn filter_hidden_and_sort() {
    let mut h = Harness::new((120, 40), "", |home| {
        for (name, size) in [("uno.txt", 3), ("dos.txt", 2), ("tres.md", 1), (".x", 9)] {
            write(&home.join("d").join(name), &"x".repeat(size));
        }
        home.join("d")
    });
    h.keys("G=txt");
    assert!(matches!(h.state.mode, Mode::Filter { .. }));
    assert_eq!((h.state.pane().len(), h.cursor()), (2, "uno.txt".into()));
    h.keys("<cr>");
    assert_eq!(h.state.pane().filter.text(), "txt");
    h.keys("=<esc>");
    assert_eq!((h.state.pane().len(), h.cursor()), (3, "uno.txt".into()));
    h.keys("za");
    assert_eq!((h.state.pane().len(), h.cursor()), (4, "uno.txt".into()));
    h.keys("zaSjjj<cr>gg");
    assert_eq!(h.cursor(), "tres.md", "smallest first");
    h.keys("Sr<cr>gg");
    assert_eq!(h.cursor(), "uno.txt");
}

#[test]
fn panes_views_and_split() {
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("d/a/f"), "");
        write(&home.join("d/b"), "");
        home.join("d")
    });
    let width = |h: &Harness| h.state.layout().panes[0].1.width;
    h.keys("M");
    assert_eq!(width(&h), 60);
    h.keys("2-");
    assert_eq!(width(&h), 50);
    h.keys("99_");
    let widest = width(&h);
    h.keys("-");
    assert_eq!(width(&h), widest - 5, "the split does not wind up");
    h.keys(",o");
    assert_eq!((h.state.current_tab().active, h.dir()), (1, "~/d/a".into()));
    h.keys("<tab>");
    assert_eq!(h.dir(), "~/d");
    h.keys("<c-u>");
    assert_eq!(h.dir(), "~/d/a");
    h.keys("<a-i>  ");
    assert_eq!(h.dir(), "~/d/a");
    h.keys("<c-w>o");
    assert_eq!(h.state.layout().panes.len(), 1);
}

#[test]
fn the_cursor_follows_its_file_when_the_list_changes() {
    let mut h = Harness::twenty();
    let dir = h.home.join("d");
    h.keys("9jV2j");
    std::fs::remove_file(dir.join("f01")).unwrap();
    write(&dir.join("f00a"), "");
    write(&dir.join("f00b"), "");
    h.changed(&dir);
    assert_eq!(h.cursor(), "f12");
    assert_eq!(h.state.pane().selection(), Some((10, 12)));
    h.keys("<esc>");
    std::fs::remove_file(dir.join("f12")).unwrap();
    h.changed(&dir);
    assert_eq!(h.cursor(), "f13", "same position");
    std::fs::remove_dir_all(&dir).unwrap();
    h.changed(&dir);
    assert_eq!(h.dir(), "~", "a directory that is gone leads to its parent");
}

#[test]
fn a_directory_that_cannot_be_opened_leaves_things_as_they_were() {
    let mut h = Harness::twenty();
    std::fs::create_dir(h.home.join("d/sub")).unwrap();
    let dir = h.home.join("d");
    h.changed(&dir);
    std::fs::remove_dir(h.home.join("d/sub")).unwrap();
    h.keys("ggl");
    assert_eq!((h.dir(), h.cursor()), ("~/d".into(), "sub".into()));
    assert!(h.notice().contains("~/d/sub"));
}

#[test]
fn keys_wait_for_the_directory_they_were_typed_for() {
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("d/s/a"), "");
        write(&home.join("d/s/b"), "");
        write(&home.join("d/t"), "");
        home.join("d")
    });
    for key in ferruxe::input::parse_keys("lj").unwrap() {
        h.state.push_key(key);
    }
    let effects = h.state.step(true).unwrap();
    assert!(h.state.step(true).is_none(), "`j` waits");
    h.carry_out(effects);
    let effects = h.state.step(true).unwrap();
    h.carry_out(effects);
    assert_eq!(h.cursor(), "b");
}

#[test]
fn user_keys_and_hints() {
    let config = "[keys.normal]\n\"gx\" = \"5j\"\n\"X\" = \",o\"\n\"e\" = \":sync %c\"\n";
    let mut h = Harness::new((120, 40), config, |home| {
        for i in 1..=20 {
            write(&home.join(format!("d/f{i:02}")), "");
        }
        home.join("d")
    });
    h.keys("gxgx");
    assert_eq!(h.cursor(), "f11");
    h.keys("X");
    assert_eq!(h.state.current_tab().active, 1);
    h.keys("e");
    assert!(h.notice().contains("fase 3"));
    h.keys("g");
    assert!(h.state.hints().contains(&("x".into(), "5j".into())));
}

#[test]
fn hints_close_when_the_short_meaning_runs() {
    let mut h = Harness::twenty();
    h.keys("ff,");
    h.state.show_hints = true;
    assert!(!h.state.hints().is_empty());
    h.timeout();
    assert!(!h.state.show_hints);
    assert!(h.state.hints().is_empty(), "nothing is pending");
}

#[test]
fn the_session_is_restored() {
    let mut h = Harness::twenty();
    h.keys("zaMTmaG");
    let saved = h.state.snapshot();
    let mut other = Harness::twenty();
    let effects = other.state.start(&[], &saved, &h.home);
    other.state.tabs.truncate(2);
    other.carry_out(effects);
    assert_eq!((other.state.tabs.len(), other.state.tab), (2, 1));
    assert_eq!(other.cursor(), "f20");
    assert!(other.state.pane().show_hidden);
    assert!(other.state.mark('a').is_some());
}

/// Keys that the grammar gives a meaning to, more likely than others.
fn any_key() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => proptest::sample::select(vec![
            "j", "k", "h", "l", "g", "G", "d", "y", "D", "p", "z", "t", "b", "f", "F", ";", ",",
            "n", "m", "'", "\"", "a", "x", "V", "v", "c", "w", "W", "=", "S", "T", "Q", "H", "L",
            "M", "o", "-", "_", ".", "u", "r", "<space>", "<tab>", "<cr>", "<bs>", "<c-w>",
            "<c-d>", "<c-f>", "<c-b>", "<c-o>", "<c-i>", "<c-u>", "<a-i>", "<a-o>", "<up>",
            "<left>", "<f5>", "/", ":",
        ]).prop_map(str::to_string),
        3 => "[0-9]",
        2 => Just("<esc>".to_string()),
        1 => any::<char>().prop_filter("notation", |c| *c != '<').prop_map(|c| c.to_string()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn no_sequence_of_keys_panics(
        keys in proptest::collection::vec(any_key(), 0..60),
        size in (0u16..180, 0u16..50),
    ) {
        let mut h = Harness::new(size, "", |home| {
            for name in ["s/a", "s/t/b", "uno", "dos.txt", ".o"] {
                write(&home.join("d").join(name), "x\n");
            }
            home.join("d")
        });
        for (i, key) in keys.iter().enumerate() {
            h.keys(key);
            if i % 7 == 3 {
                h.timeout();
            }
            h.state.show_hints = h.state.parser.wants_hints();
            h.terminal(ferruxe::ui::Depth::True);
            let pane = h.state.pane();
            prop_assert!(pane.cursor < pane.len().max(1));
        }
    }
}
