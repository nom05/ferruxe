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
    for keys in ["dx", "df", "dl", "d<f9>", "\"ad<esc>\"a3dz"] {
        let mut h = Harness::twenty();
        h.keys(keys);
        assert_eq!(h.cursor(), "f01", "{keys}");
        assert_eq!(h.state.pane().len(), 20);
        assert_eq!(h.state.parser.pending(), "");
        assert_ne!(h.notice(), "");
    }
}

/// `f01`, `f02`…
fn numbered(range: std::ops::RangeInclusive<u32>) -> Vec<String> {
    range.map(|i| format!("f{i:02}")).collect()
}

/// The keys cut exactly these files: they are in the trash and in the
/// register, and the rest stay.
fn assert_cut(keys: &str, range: std::ops::RangeInclusive<u32>) -> Harness {
    let mut h = Harness::twenty();
    h.keys(keys);
    let cut = numbered(range);
    let left: Vec<String> = numbered(1..=20)
        .into_iter()
        .filter(|n| !cut.contains(n))
        .collect();
    assert_eq!(h.names("d"), left, "{keys}");
    assert_eq!(h.state.pane().len(), left.len(), "{keys}");
    assert_eq!(h.register('"'), cut, "{keys}");
    assert_eq!(h.names("../Trash/files"), cut, "{keys}");
    let notes: Vec<String> = cut.iter().map(|n| format!("{n}.trashinfo")).collect();
    assert_eq!(h.names("../Trash/info"), notes, "{keys}");
    assert!(matches!(h.state.mode, Mode::Normal));
    h
}

#[test]
fn g06_a_count_before_a_doubled_operator() {
    let h = assert_cut("3dd", 1..=3);
    assert_eq!(h.cursor(), "f04");
    assert!(h.notice().starts_with("3 ficheros a la papelera"));
}

#[test]
fn g07_an_operator_takes_both_ends() {
    assert_cut("d4j", 1..=5);
}

#[test]
fn g08_counts_multiply() {
    assert_cut("2d3j", 1..=7);
}

#[test]
fn g09_an_operator_goes_up() {
    let h = assert_cut("5jd2k", 4..=6);
    assert_eq!(h.cursor(), "f07");
}

#[test]
fn g10_to_the_end() {
    let h = assert_cut("18GdG", 18..=20);
    assert_eq!(h.cursor(), "f17");
    assert_cut("ma4jd'a", 1..=5);
    assert_cut("5jdgg", 1..=6);
    assert_cut("jjd50k", 1..=3);
}

#[test]
fn g11_undo_brings_files_back_as_they_were() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let mut h = Harness::twenty();
    let dir = h.home.join("d");
    let odd = std::fs::Permissions::from_mode(0o640);
    std::fs::set_permissions(dir.join("f02"), odd).unwrap();
    let look = |dir: &std::path::Path| -> Vec<_> {
        numbered(1..=20)
            .iter()
            .map(|n| {
                let m = std::fs::metadata(dir.join(n)).unwrap();
                let content = std::fs::read(dir.join(n)).unwrap();
                (content, m.ino(), m.mode(), m.mtime(), m.mtime_nsec())
            })
            .collect()
    };
    let before = look(&dir);
    h.keys("V3jd");
    assert_eq!(h.names("d").len(), 16);
    h.keys("u");
    assert_eq!(look(&dir), before);
    assert_eq!(h.state.pane().len(), 20);
    assert!(h.names("../Trash/files").is_empty());
    h.keys("<c-r>");
    assert_eq!(h.names("d").len(), 16);
    h.keys("u");
    assert_eq!(look(&dir), before);
}

#[test]
fn g12_named_registers() {
    let mut h = Harness::twenty();
    std::fs::create_dir(h.home.join("otro")).unwrap();
    h.keys("\"ayyjyyhjl");
    assert_eq!(h.dir(), "~/otro");
    h.keys("\"ap");
    assert_eq!(h.names("otro"), ["f01"]);
    assert_eq!(h.names("d").len(), 20, "a copy");
    h.keys("p");
    assert_eq!(h.names("otro"), ["f01", "f02"]);
    assert_eq!(h.cursor(), "f02");
}

#[test]
fn g14_repeat() {
    let h = assert_cut_all("dd.", 2);
    assert_eq!(h.register('"'), ["f02"]);
}

#[test]
fn g15_a_new_count_replaces_the_old_one() {
    let h = assert_cut_all("2dd3.", 5);
    assert_eq!(h.register('"'), ["f03", "f04", "f05"]);
    assert_cut_all("Vjd.", 4);
}

/// The first `n` are gone, in several steps.
fn assert_cut_all(keys: &str, n: u32) -> Harness {
    let mut h = Harness::twenty();
    h.keys(keys);
    assert_eq!(h.names("d"), numbered(n + 1..=20), "{keys}");
    h
}

#[test]
fn g17_the_path_goes_to_the_clipboard_and_not_to_the_register() {
    let mut h = Harness::twenty();
    h.keys("jyyk");
    let before = h.state.registers.clone();
    h.keys("yf");
    let path = h.home.join("d/f01").to_str().unwrap().as_bytes().to_vec();
    assert_eq!(h.others, [Effect::Clipboard(path)]);
    assert_eq!(h.state.registers, before);
    h.others.clear();
    h.keys("yd");
    let path = h.home.join("d").to_str().unwrap().as_bytes().to_vec();
    assert_eq!(h.others, [Effect::Clipboard(path)]);
}

#[test]
fn cut_and_put_elsewhere() {
    let mut h = Harness::twenty();
    std::fs::create_dir(h.home.join("otro")).unwrap();
    h.keys("2ddhjl");
    h.keys("p");
    assert_eq!(h.names("otro"), ["f01", "f02"]);
    assert!(
        h.names("../Trash/files").is_empty(),
        "taken out of the trash"
    );
    assert!(h.names("../Trash/info").is_empty());
    // Now they are ordinary files: putting them again copies them.
    std::fs::create_dir(h.home.join("tres")).unwrap();
    h.keys("hjlp");
    assert_eq!(h.names("tres"), ["f01", "f02"]);
    assert_eq!(h.names("otro"), ["f01", "f02"]);
    for _ in 0..3 {
        h.keys("u");
        assert!(h.notice().starts_with("deshecho"), "{}", h.notice());
    }
    assert_eq!(h.names("d"), numbered(1..=20));
    assert!(h.names("otro").is_empty() && h.names("tres").is_empty());
}

#[test]
fn undo_goes_on_through_another_disk() {
    let mut h = Harness::twenty();
    std::os::unix::fs::symlink(h.far.path(), h.home.join("otro")).unwrap();
    h.keys("2ddhjlp");
    assert_eq!(h.dir(), "~/otro");
    assert_eq!(h.names("otro"), ["f01", "f02"]);
    for _ in 0..2 {
        for (key, word, left) in [("u", "deshecho", 20), ("<c-r>", "rehecho", 18)] {
            for _ in 0..2 {
                h.keys(key);
                assert!(h.notice().starts_with(word), "{}", h.notice());
            }
            assert_eq!(h.names("d").len(), left);
            assert_eq!(h.names("otro").len(), 20 - left);
        }
    }
}

#[test]
fn a_capital_register_appends() {
    let mut h = Harness::twenty();
    h.keys("\"ayyjj\"Ayy");
    assert_eq!(h.register('a'), ["f01", "f03"]);
    h.keys("j\"Add");
    assert_eq!(h.register('a'), ["f01", "f03", "f04"]);
    std::fs::create_dir(h.home.join("otro")).unwrap();
    h.keys("hjl\"aP");
    assert_eq!(h.names("otro"), ["f01", "f03", "f04"]);
    assert_eq!(h.names("d").len(), 17);
}

#[test]
fn marked_files_are_what_operators_take() {
    let mut h = Harness::twenty();
    h.keys("tjjtGtgg");
    h.keys("dd");
    assert_eq!(h.register('"'), ["f01", "f03", "f20"]);
    assert!(h.state.pane().marked.is_empty());
    h.keys("u");
    assert_eq!(h.names("d"), numbered(1..=20));
    // A mark that cannot be seen is not deleted by surprise.
    h.keys("ggt=2<cr>dd");
    assert!(h.notice().contains("oculta"));
    assert_eq!(h.names("d"), numbered(1..=20));
}

#[test]
fn deleting_for_good_asks_first() {
    let mut h = Harness::twenty();
    h.keys("2DD");
    let Mode::Confirm(question) = &h.state.mode else {
        panic!("no question");
    };
    let text = h.state.question(question);
    assert!(text.contains("2 ficheros") && text.contains("No se puede deshacer"));
    h.keys("n");
    assert_eq!(h.names("d").len(), 20);
    h.keys("2DDs");
    assert_eq!(h.names("d"), numbered(3..=20));
    h.keys("u");
    assert!(h.notice().contains("no hay nada que deshacer"));
}

#[test]
fn renaming_in_the_row() {
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("d/foto.jpeg"), "x");
        write(&home.join("d/otra"), "x");
        home.join("d")
    });
    h.keys("cw.bak<cr>");
    assert_eq!(h.names("d"), ["foto.jpeg.bak", "otra"]);
    assert_eq!(h.cursor(), "foto.jpeg.bak");
    h.keys("u");
    assert_eq!(h.cursor(), "foto.jpeg");
    h.keys("cW2<cr>");
    assert_eq!(h.cursor(), "foto2.jpeg");
    h.keys("Imi <cr>");
    assert_eq!(h.cursor(), "mi foto2.jpeg");
    h.keys("cca/b<cr>");
    assert!(h.notice().contains('/') && h.state.is_typing());
    h.keys("<c-u>otra<cr>");
    assert!(h.notice().contains("ya existe"));
    assert_eq!(h.names("d"), ["mi foto2.jpeg", "otra"]);
    h.keys("ccx<esc>");
    assert_eq!(h.names("d"), ["mi foto2.jpeg", "otra"]);
    // Several are renamed in the editor: see `tests/rename.rs`.
    h.keys("Vjcw");
    assert!(matches!(h.others.pop(), Some(Effect::EditNames { .. })));
}

#[test]
fn directories_and_the_other_pane() {
    let mut h = Harness::twenty();
    h.keys("<f7>sub<cr>");
    assert_eq!(h.cursor(), "sub");
    h.keys("M<tab>l<tab>");
    // The other pane is in `sub` and this one in `d`.
    h.keys("<tab>");
    if h.dir() != "~/d/sub" {
        h.keys("ggl");
    }
    h.keys("<tab>j<f5>j<f6>");
    assert_eq!(h.names("d/sub"), ["f01", "f02"]);
    assert_eq!(h.names("d").len(), 20, "one moved, and the directory");
    h.keys("uuu");
    assert_eq!(h.names("d"), numbered(1..=20));
}

#[test]
fn links_are_put() {
    let mut h = Harness::twenty();
    std::fs::create_dir(h.home.join("otro")).unwrap();
    h.keys("yyhjlal");
    let link = std::fs::read_link(h.home.join("otro/f01")).unwrap();
    assert_eq!(link, h.home.join("d/f01"));
    h.keys("urrl");
    h.keys("rl");
    let link = std::fs::read_link(h.home.join("otro/f01")).unwrap();
    assert_eq!(link, std::path::Path::new("../d/f01"));
}

#[test]
fn conflicts_are_asked_and_undone() {
    let mut h = Harness::twenty();
    for name in ["f01", "f02", "f03"] {
        write(&h.home.join("otro").join(name), "viejo");
    }
    let read =
        |h: &Harness, name: &str| std::fs::read_to_string(h.home.join("otro").join(name)).unwrap();
    h.keys("4yyhjlp");
    assert!(matches!(h.state.mode, Mode::Conflict { .. }));
    assert_eq!(h.names("otro").len(), 4, "f04 did not wait");
    h.keys("s");
    assert!(
        matches!(h.state.mode, Mode::Conflict { .. }),
        "the next one"
    );
    h.keys("T");
    assert!(matches!(h.state.mode, Mode::Normal));
    assert_eq!(read(&h, "f01"), "fichero 1\n");
    assert_eq!(read(&h, "f02"), "viejo");
    h.keys("u");
    assert_eq!(h.names("otro"), ["f01", "f02", "f03"]);
    assert_eq!(read(&h, "f01"), "viejo");
}

#[test]
fn registers_survive_the_session() {
    let mut h = Harness::twenty();
    h.keys("\"add");
    let saved = h.state.snapshot();
    let mut other = Harness::twenty();
    let effects = other.state.start(&[], &saved, &h.home);
    other.carry_out(effects);
    assert_eq!(other.state.registers, h.state.registers);
}

#[test]
fn keys_after_a_cut_wait_for_the_list_without_it() {
    let mut h = Harness::twenty();
    for key in ferruxe::input::parse_keys("ddj").unwrap() {
        h.state.push_key(key);
    }
    h.state.step(true).unwrap();
    let effects = h.state.step(true).unwrap();
    assert!(h.state.step(true).is_none(), "`j` waits");
    h.carry_out(effects);
    let effects = h.state.step(true).unwrap();
    h.carry_out(effects);
    assert_eq!(h.cursor(), "f03");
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
    assert_eq!(h.state.current_tab().active, 1);
    assert_eq!(h.cursor(), "f11", "the other pane came here");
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
