//! Not leaving a directory: `confine` (section 9). What is outside is another
//! directory of the same test, compared before and after.

mod common;

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};

use common::{Harness, write};
use ferruxe::core::{Effect, Message, Mode};
use ferruxe::fs::SortKey;
use ferruxe::input::macros::Output;
use ferruxe::ui::Depth;
use proptest::prelude::*;

const CONFINED: &str = "[behavior]\nconfine = \"@home@/ana\"\n";
const FREE: &str = "";

fn fill(home: &Path) {
    for i in 1..=5 {
        write(&home.join(format!("ana/d/f{i}")), &format!("f{i}"));
    }
    write(&home.join("ana/d/sub/hondo"), "hondo");
    write(&home.join("ana/otra/x"), "x");
    write(&home.join("ana2/z"), "z");
    write(&home.join("fuera/secreto"), "secreto");
    write(&home.join("fuera/dir/y"), "y");
    symlink("../../fuera", home.join("ana/d/salida")).unwrap();
    symlink("../../fuera/secreto", home.join("ana/d/secreto")).unwrap();
    symlink("sub", home.join("ana/d/dentro")).unwrap();
}

/// `~/ana/d` on the screen, with the limit in `~/ana`.
fn harness() -> Harness {
    with(CONFINED, "ana/d")
}

fn with(config: &str, start: &str) -> Harness {
    Harness::new((200, 45), config, |home| {
        fill(home);
        home.join(start)
    })
}

/// Puts the cursor on a name of the directory shown.
fn on(h: &mut Harness, name: &str) {
    h.keys(&format!(":select<space>{name}<cr><esc>gg"));
    for _ in 0..h.state.pane().len() {
        if h.cursor() == name {
            return;
        }
        h.keys("j");
    }
    panic!("{name} is not in {}", h.dir());
}

type Disk = Vec<(PathBuf, u32, i64, Vec<u8>)>;

/// Everything below, with its permissions, its date and its content.
fn all_in(top: &Path) -> Disk {
    fn walk(dir: &Path, out: &mut Disk) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = path.symlink_metadata().unwrap();
            let content = if meta.is_symlink() {
                fs::read_link(&path)
                    .unwrap()
                    .into_os_string()
                    .into_encoded_bytes()
            } else if meta.is_dir() {
                walk(&path, out);
                b"dir".to_vec()
            } else {
                fs::read(&path).unwrap()
            };
            out.push((path, meta.mode(), meta.mtime(), content));
        }
    }
    let mut out = Vec::new();
    if top.exists() {
        walk(top, &mut out);
    }
    out.sort();
    out
}

fn outside(h: &Harness) -> Disk {
    let mut all = all_in(&h.home.join("fuera"));
    all.extend(all_in(&h.home.join("ana2")));
    all
}

/// The notice gives the limit, whole, and the option that sets it.
fn assert_refused(h: &Harness, what: &str) {
    let limit = h.home.join("ana");
    let notice = h.notice();
    assert!(
        notice.contains(limit.to_str().unwrap()) && notice.contains("confine"),
        "{what}: «{notice}»"
    );
}

fn printed(h: &mut Harness, lines: &[String]) {
    let message = Message::Output {
        title: "!orden".into(),
        dir: h.state.pane().dir().to_path_buf(),
        output: Output::Files,
        lines: lines.iter().map(|l| l.clone().into_bytes()).collect(),
        cut: false,
    };
    let effects = h.state.message(message);
    h.carry_out(effects);
}

#[test]
fn t02_nobody_climbs_beyond_the_limit() {
    let mut h = harness();
    assert_eq!(h.notice(), "");
    h.keys("h");
    assert_eq!((h.dir(), h.cursor()), ("~/ana".into(), "d".into()));
    assert_eq!(h.notice(), "");
    for keys in ["h", "gh", "<left>", "9h"] {
        h.state.notice = None;
        h.keys(keys);
        assert_eq!(h.dir(), "~/ana", "{keys}");
        assert_refused(&h, keys);
    }
    on(&mut h, "d");
    h.keys("l");
    on(&mut h, "sub");
    h.keys("l9h");
    assert_eq!((h.dir(), h.cursor()), ("~/ana".into(), "d".into()));
}

#[test]
fn t02_the_left_column_is_empty_at_the_limit() {
    let mut h = harness();
    h.keys(",M");
    assert!(h.screen().contains("otra"), "{}", h.screen());
    h.keys("h");
    assert!(!h.screen().contains("ana2"), "{}", h.screen());
    assert!(!h.screen().contains("fuera"), "{}", h.screen());
    assert!(h.state.above(h.state.pane()).is_none());
}

#[test]
fn t03_every_way_out_is_refused() {
    let mut h = with(FREE, "fuera");
    h.keys("ma:cd<space>~/ana/d<cr>");
    h.configure(CONFINED);
    let shown = h.dir();
    for keys in [
        ":cd<space>/<cr>",
        ":cd<space>~<cr>",
        ":cd<space>..<cr>:cd<space>..<cr>",
        ":cd<space>~/fuera<cr>",
        ":cd<space>salida<cr>",
        ":cd<space>salida/dir<cr>",
        ":cd<space>~/ana2<cr>",
        ":cd<space>../../ana2<cr>",
        ":sync<space>~/fuera<cr>",
        ":tabnew<space>~/fuera<cr>",
        "'a",
    ] {
        h.state.notice = None;
        h.keys(keys);
        assert_refused(&h, keys);
        if h.dir() != shown {
            h.keys(":cd<space>~/ana/d<cr>");
        }
        let (dir, other) = (h.dir(), h.state.current_tab().active);
        assert_eq!(dir, shown, "{keys}");
        let other = h.state.current_tab().panes[1 - other].dir().to_path_buf();
        assert!(other.starts_with(h.home.join("ana")), "{keys}: {other:?}");
    }
    for (name, keys) in [("salida", "<a-o>"), ("salida", "l")] {
        on(&mut h, name);
        h.state.notice = None;
        h.keys(keys);
        assert_refused(&h, keys);
        assert_eq!(h.dir(), shown, "{keys}");
    }
    // The mark is still there for when there is no limit.
    h.configure(FREE);
    h.keys("'a");
    assert_eq!(h.dir(), "~/fuera");
}

#[test]
fn t03_a_pane_does_not_follow_another_one_out() {
    let mut h = harness();
    printed(&mut h, &["sub/hondo".into()]);
    // Another program changes the directory for a link that leads out.
    let there = h.home.join("ana/d/sub");
    fs::remove_dir_all(&there).unwrap();
    symlink("../../fuera", &there).unwrap();
    h.keys("gf");
    assert_refused(&h, "gf");
    assert!(h.state.pane().is_list(), "{}", h.dir());
    h.keys("gh<a-i>");
    assert_eq!(h.dir(), "~/ana/d");
    let tab = h.state.current_tab();
    assert_eq!(tab.panes[1].dir(), h.home.join("ana/d"));
    let h2 = &mut h;
    on(h2, "salida");
    h2.state.notice = None;
    h2.keys("<a-o>");
    assert_refused(h2, "<a-o>");
}

#[test]
fn t03_the_rest_of_the_line_does_not_run() {
    let mut h = harness();
    let before = all_in(&h.home);
    for line in [
        "cd<space>/<space>|<space>delete",
        "cd<space>~/fuera<space>|<space>delete",
        "cd<space>salida<space>|<space>delete",
        "tabnew<space>~/fuera<space>|<space>delete",
        "copy<space>~/fuera<space>|<space>delete",
    ] {
        h.state.notice = None;
        h.keys(&format!("gg:{line}<cr>"));
        assert_refused(&h, line);
        assert_eq!(all_in(&h.home), before, "{line}");
    }
}

#[test]
fn t04_the_history_skips_what_is_outside() {
    let mut h = with(FREE, "ana/d");
    for dir in ["ana/otra", "fuera", "ana2", "ana/d/sub"] {
        h.keys(&format!(":cd<space>~/{dir}<cr>"));
    }
    h.configure(CONFINED);
    let mut seen = Vec::new();
    for keys in ["<c-o>", "<c-o>", "<c-i>", "<c-i>", "2<c-o>"] {
        h.keys(keys);
        seen.push(h.dir());
    }
    let d = "~/ana/d";
    assert_eq!(seen, ["~/ana/otra", d, "~/ana/otra", "~/ana/d/sub", d]);
}

#[test]
fn t04_a_place_that_turned_out_to_be_outside_is_skipped() {
    let mut h = harness();
    h.keys(":cd<space>~/ana/otra<cr>:cd<space>~/ana/d/sub<cr>:cd<space>~/ana<cr>");
    // Another program changes a directory for a link that leads out.
    fs::remove_dir_all(h.home.join("ana/d/sub")).unwrap();
    symlink("../../fuera", h.home.join("ana/d/sub")).unwrap();
    h.keys("<c-o>");
    assert_eq!(h.dir(), "~/ana/otra");
}

#[test]
fn t05_a_link_that_leads_out_is_a_file_like_any_other() {
    let mut h = harness();
    let before = outside(&h);
    for name in ["salida", "secreto"] {
        let path = h.home.join("ana/d").join(name);
        let target = fs::read_link(&path).unwrap();
        on(&mut h, name);
        h.keys("yy:cd<space>~/ana/otra<cr>p");
        let copy = h.home.join("ana/otra").join(name);
        assert_eq!(fs::read_link(&copy).unwrap(), target, "{}", h.notice());
        h.keys(":cd<space>~/ana/d<cr>");
        on(&mut h, name);
        h.keys("dd");
        assert!(path.symlink_metadata().is_err(), "{}", h.notice());
        h.keys("u");
        assert_eq!(fs::read_link(&path).unwrap(), target);
        on(&mut h, name);
        h.keys("cw2<cr>");
        assert!(path.symlink_metadata().is_err(), "{}", h.notice());
        assert!(!h.notice().contains("confine"), "{}", h.notice());
        h.keys("u");
        assert_eq!(fs::read_link(&path).unwrap(), target);
    }
    assert_eq!(outside(&h), before);
}

#[test]
fn t05_what_a_link_leads_to_is_not_opened_nor_changed() {
    let mut h = harness();
    let before = all_in(&h.home);
    for name in ["salida", "secreto"] {
        for keys in ["l", "<cr>", ":chmod<space>777<cr>", ":touch<cr>"] {
            // `:touch` needs the name.
            let keys = keys.replace(":touch", &format!(":touch<space>{name}"));
            on(&mut h, name);
            h.state.notice = None;
            h.others.clear();
            h.keys(&keys);
            assert_refused(&h, &format!("{name} {keys}"));
            assert!(h.others.is_empty(), "{name} {keys}: {:?}", h.others);
            assert_eq!(h.dir(), "~/ana/d");
        }
    }
    for keys in ["<f3>", "<f4>", "gb", ":file<cr>", ":edit<space>secreto<cr>"] {
        on(&mut h, "secreto");
        h.state.notice = None;
        h.others.clear();
        h.keys(keys);
        assert_refused(&h, keys);
        assert!(h.others.is_empty(), "{keys}: {:?}", h.others);
    }
    assert_eq!(all_in(&h.home), before);
    // One that stays inside, and a file.
    on(&mut h, "f1");
    h.keys("<f4>");
    assert!(matches!(h.others.pop(), Some(Effect::Edit(_))));
    on(&mut h, "dentro");
    h.keys("l");
    assert_eq!(h.dir(), "~/ana/d/dentro");
    // The configuration is not one of the files of the user.
    h.keys(",c");
    assert!(matches!(h.others.pop(), Some(Effect::EditConfig)));
}

#[test]
fn t06_a_limit_that_is_a_link_is_like_the_directory() {
    for (written, start) in [
        ("alias", "alias/d"),
        ("alias", "ana/d"),
        ("ana", "alias/d"),
        ("via/ana", "via/ana/d"),
        ("via/ana", "ana/d"),
    ] {
        let config = format!("[behavior]\nconfine = \"@home@/{written}\"\n");
        let mut h = Harness::new((200, 45), &config, |home| {
            fill(home);
            symlink("ana", home.join("alias")).unwrap();
            symlink(".", home.join("via")).unwrap();
            home.join(start)
        });
        let what = format!("{written} from {start}");
        assert_eq!(h.notice(), "", "{what}");
        assert_eq!(h.dir(), format!("~/{start}"), "{what}");
        on(&mut h, "f1");
        h.keys("dd");
        assert_eq!(h.names("ana/d").len(), 8, "{what}: {}", h.notice());
        h.keys("u");
        on(&mut h, "f1");
        h.keys("yy:cd<space>../otra<cr>p");
        assert_eq!(h.names("ana/otra"), ["f1", "x"], "{what}: {}", h.notice());
        h.keys("9h");
        assert!(h.names_shown().contains(&"otra".into()), "{what}");
        h.state.notice = None;
        h.keys("h");
        assert!(h.names_shown().contains(&"otra".into()), "{what}");
        assert!(h.notice().contains("confine"), "{what}: {}", h.notice());
        // By the other name it is the same place.
        h.keys(":cd<space>~/ana/d<cr>");
        assert_eq!(h.dir(), "~/ana/d", "{what}: {}", h.notice());
        h.state.notice = None;
        h.keys(":cd<space>~/ana2<cr>");
        assert_eq!(h.dir(), "~/ana/d", "{what}");
        assert!(h.notice().contains("confine"), "{what}: {}", h.notice());
    }
}

#[test]
fn t07_an_operation_with_something_outside_touches_nothing() {
    let mut h = with(FREE, "ana/d");
    // Five files in the register, and one of them outside.
    let lines: Vec<String> = ["f1", "f2", "f3", "f4", "../../fuera/secreto"]
        .map(String::from)
        .to_vec();
    printed(&mut h, &lines);
    h.keys("5yy:cd<space>~/fuera<cr>\"ayy:cd<space>~/ana/otra<cr>");
    assert_eq!((h.register('"').len(), h.register('a').len()), (1, 1));
    printed(
        &mut h,
        &lines
            .iter()
            .map(|l| format!("../d/{l}"))
            .collect::<Vec<_>>(),
    );
    h.keys("5yy:cd<space>~/ana/otra<cr>");
    assert_eq!(h.register('"').len(), 5);
    h.configure(CONFINED);
    let before = all_in(&h.home);
    for keys in ["p", "P", "al", "rl", "\"ap", "\"aP"] {
        h.state.notice = None;
        h.keys(keys);
        assert_refused(&h, keys);
        assert_eq!(all_in(&h.home), before, "{keys}");
        assert_eq!(h.register('"').len(), 5, "{keys}");
        assert_eq!(h.register('a').len(), 1, "{keys}");
    }
    h.keys(":cd<space>~/ana/d<cr>");
    for line in [
        "copy<space>~/fuera",
        "copy<space>../../fuera",
        "copy<space>salida",
        "copy<space>salida/nuevo",
        "move<space>~/fuera",
        "move<space>salida",
        "rename<space>../../fuera/f",
        "mkdir<space>~/fuera/nuevo",
        "mkdir<space>../../nuevo",
        "mkdir<space>salida/nuevo",
        "mkdir<space>dentro-y-fuera<space>salida/nuevo",
        "touch<space>~/fuera/nuevo",
        "touch<space>salida/nuevo",
        "touch<space>nuevo<space>secreto",
    ] {
        on(&mut h, "f1");
        h.state.notice = None;
        h.keys(&format!(":{line}<cr>"));
        assert_eq!(all_in(&h.home), before, "{line}");
        if line.starts_with("rename") {
            // A name has no slashes: it is refused before.
            assert!(!h.notice().is_empty(), "{line}");
        } else {
            assert_refused(&h, line);
        }
        h.keys("<esc>");
    }
}

#[test]
fn t07_the_other_pane_shows_what_became_a_way_out() {
    for keys in ["<f5>", "<f6>"] {
        let mut h = harness();
        h.keys("<tab>:cd<space>~/ana/otra<cr><tab>");
        fs::remove_dir_all(h.home.join("ana/otra")).unwrap();
        symlink("../fuera", h.home.join("ana/otra")).unwrap();
        let before = all_in(&h.home);
        on(&mut h, "f1");
        h.keys(&format!("3{keys}"));
        assert_refused(&h, keys);
        assert_eq!(all_in(&h.home), before, "{keys}");
    }
}

#[test]
fn t08_the_trash_works_even_if_it_is_outside() {
    let mut h = harness();
    assert!(!h.trash.starts_with(h.home.join("ana")));
    on(&mut h, "f1");
    let before = all_in(&h.home);
    h.keys("3dd");
    assert_eq!(h.names("ana/d").len(), 6, "{}", h.notice());
    h.keys("u");
    assert_eq!(all_in(&h.home).len(), before.len(), "{}", h.notice());
    h.keys("<c-r>");
    assert_eq!(h.names("ana/d").len(), 6, "{}", h.notice());
    h.keys(":cd<space>~/ana/otra<cr>p");
    assert_eq!(
        h.names("ana/otra"),
        ["f1", "f2", "f3", "x"],
        "{}",
        h.notice()
    );
    on(&mut h, "x");
    h.keys("dd");
    let trashed = all_in(&h.trash);
    assert!(!trashed.is_empty());
    h.state.notice = None;
    h.keys(":trash<cr>");
    assert_eq!(h.dir(), "~/ana/otra");
    assert_refused(&h, ":trash");
    h.state.notice = None;
    h.keys(":trash<space>empty<cr>s");
    assert_eq!(all_in(&h.trash), trashed);
    assert_refused(&h, ":trash empty");
    // What the register holds is still in the trash.
    h.keys("p");
    assert_eq!(
        h.names("ana/otra"),
        ["f1", "f2", "f3", "x"],
        "{}",
        h.notice()
    );
}

#[test]
fn t08_a_trash_inside_the_limit_is_emptied() {
    let mut h = with(FREE, "ana/d");
    h.configure("[behavior]\nconfine = \"@home@/..\"\n");
    assert!(h.notice().contains(".."), "{}", h.notice());
    let top = h.home.parent().unwrap().to_path_buf();
    h.configure(&format!("[behavior]\nconfine = \"{}\"\n", top.display()));
    on(&mut h, "f1");
    h.keys("dd");
    assert!(!all_in(&h.trash.join("files")).is_empty());
    h.keys(":trash<space>empty<cr>s");
    assert!(all_in(&h.trash.join("files")).is_empty(), "{}", h.notice());
    assert_eq!(h.register('"').len(), 0);
}

#[test]
fn t08_only_a_real_trash_is_one() {
    let mut h = with(FREE, "ana/d");
    // A directory with the name of a trash, that is not at the top of a disk.
    let uid = fs::metadata(&h.home).unwrap().uid();
    let fake = h.home.join(format!("fuera/.Trash-{uid}/files/f"));
    write(&fake, "ajeno");
    h.keys(&format!(
        ":cd<space>~/fuera/.Trash-{uid}/files<cr>yy:cd<space>~/ana/otra<cr>"
    ));
    for held in h.state.registers.values_mut().flatten() {
        held.trashed = true;
    }
    h.configure(CONFINED);
    let before = all_in(&h.home);
    for keys in ["p", "P"] {
        h.state.notice = None;
        h.keys(keys);
        assert_refused(&h, keys);
        assert_eq!(all_in(&h.home), before);
    }
}

#[test]
fn t09_what_was_done_outside_is_undone_when_there_is_no_limit() {
    let mut h = with(FREE, "fuera");
    on(&mut h, "secreto");
    h.keys("cw2<cr>:cd<space>~/ana/d<cr>");
    assert_eq!(h.names("fuera"), ["dir", "secreto2"], "{}", h.notice());
    h.configure(CONFINED);
    let before = all_in(&h.home);
    for _ in 0..2 {
        h.state.notice = None;
        h.keys("u");
        assert_refused(&h, "u");
        assert_eq!(all_in(&h.home), before);
    }
    h.configure(FREE);
    h.keys("u");
    assert_eq!(h.names("fuera"), ["dir", "secreto"], "{}", h.notice());
    h.configure(CONFINED);
    h.state.notice = None;
    h.keys("<c-r>");
    assert_refused(&h, "<c-r>");
    assert_eq!(h.names("fuera"), ["dir", "secreto"]);
    h.configure(FREE);
    h.keys("<c-r>");
    assert_eq!(h.names("fuera"), ["dir", "secreto2"], "{}", h.notice());
}

#[test]
fn t10_a_pane_outside_goes_to_the_limit() {
    // As an argument, and also through a link.
    for start in ["fuera", "ana/d/salida", "ana2", "fuera/dir"] {
        let h = with(CONFINED, start);
        assert_eq!(h.dir(), "~/ana", "{start}");
        assert_refused(&h, start);
    }
    // When it is set, on the screen or not.
    let mut h = with(FREE, "fuera");
    h.keys(":tabnew<cr>:tabnew<space>~/ana/d<cr>");
    h.configure(CONFINED);
    assert_refused(&h, "setting it");
    assert_eq!(h.dir(), "~/ana/d");
    for _ in 0..3 {
        h.keys("L");
        assert!(
            ["~/ana", "~/ana/d"].contains(&h.dir().as_str()),
            "{}",
            h.dir()
        );
    }
    for pane in h.state.tabs.iter().flat_map(|t| &t.panes) {
        assert!(
            pane.dir().starts_with(h.home.join("ana")),
            "{:?}",
            pane.dir()
        );
    }
}

#[test]
fn t10_a_directory_that_goes_away_leads_at_most_to_the_limit() {
    let mut h = harness();
    on(&mut h, "sub");
    h.keys("l");
    fs::remove_dir_all(h.home.join("ana/d")).unwrap();
    h.changed(&h.home.join("ana/d/sub"));
    assert_eq!(h.dir(), "~/ana");
    fs::remove_dir_all(h.home.join("ana")).unwrap();
    h.changed(&h.home.join("ana"));
    assert_eq!(h.dir(), "~/ana");
    assert!(h.state.pane().is_empty(), "{}", h.screen());
    let _ = h.terminal(Depth::True);
    // And it comes back when the directory does.
    write(&h.home.join("ana/nuevo"), "");
    h.changed(&h.home.join("ana"));
    assert_eq!(h.names_shown(), ["nuevo"]);
}

#[test]
fn t11_only_an_existing_absolute_path_is_a_limit() {
    let mut h = harness();
    let home = h.home.to_str().unwrap().to_string();
    let limit = format!("{home}/ana");
    for value in [
        "\"~\"".to_string(),
        "\"~/\"".into(),
        "\"~/ana\"".into(),
        "\"$HOME\"".into(),
        "\"x\"".into(),
        "\"./x\"".into(),
        "\"\"".into(),
        "7".into(),
        "true".into(),
        "[\"/\"]".into(),
        format!("\"{home}/ana/..\""),
        format!("\"{home}/../nom05/ana\""),
        format!("\"{home}/ana/d/f1\""),
        format!("\"{home}/ana/nada\""),
    ] {
        h.configure(&format!(
            "[ui]\nicons = \"none\"\n\n[behavior]\nconfine = {value}\n"
        ));
        let kept = h.state.config.confine.as_ref().map(|l| l.shown());
        assert_eq!(kept, Some(limit.clone()), "{value}");
        let notice = h.notice();
        for part in ["config.toml", "5", "readlink -f", limit.as_str()] {
            assert!(notice.contains(part), "{value}: {part}: {notice}");
        }
        h.state.notice = None;
        h.keys(":cd<space>~/fuera<cr>");
        assert_eq!(h.dir(), "~/ana/d", "{value}");
    }
    h.configure(FREE);
    assert!(h.state.config.confine.is_none());
    h.keys(":cd<space>~/fuera<cr>");
    assert_eq!(h.dir(), "~/fuera");
    h.configure("[behavior]\nconfine = \"x\"\n");
    assert!(h.state.config.confine.is_none());
    assert!(h.notice().contains("sin haber límite"), "{}", h.notice());
}

#[test]
fn t11_an_error_around_it_does_not_take_the_limit_away() {
    for text in [
        "[behavior\nconfine = \"@home@/ana\"\n",
        "[behavior]\nconfine = \"@home@/ana\n",
        "[behavior]\nconfine = @home@/ana\n",
        "[behavior]\nconfine\n",
        "confine = \"@home@/ana\"\n",
        "[ui]\nconfine = \"@home@/ana\"\n",
        "behavior.confine = \"@home@/ana\n",
    ] {
        let mut h = harness();
        h.configure(text);
        assert!(h.state.config.confine.is_some(), "{text}: {}", h.notice());
        assert!(h.notice().contains("confine"), "{text}: {}", h.notice());
        assert!(h.notice().contains("Sigue el límite"), "{text}");
    }
    // With the word only in a comment there is nothing to keep.
    let mut h = harness();
    h.configure("# confine = \"x\"\n[ui]\nzz = 1\n");
    assert!(h.state.config.confine.is_none(), "{}", h.notice());
}

#[test]
fn t11_there_is_no_set_confine() {
    let mut h = harness();
    for line in [
        "set<space>confine",
        "set<space>noconfine",
        "set<space>confine=/",
    ] {
        h.state.notice = None;
        h.keys(&format!(":{line}<cr>"));
        assert!(
            h.notice().contains("no se conoce"),
            "{line}: {}",
            h.notice()
        );
        assert!(h.state.config.confine.is_some());
    }
}

#[test]
fn t12_a_list_leaves_out_what_is_outside() {
    let mut h = harness();
    let lines = [
        "f1",
        "../../fuera/secreto",
        "salida/dir/y",
        "sub/hondo",
        "salida",
        "../../ana2/z",
        "no es un fichero",
    ];
    printed(&mut h, &lines.map(String::from));
    assert_eq!(h.state.pane().sort.key, SortKey::Original);
    assert_eq!(h.state.pane().len(), 3, "{}", h.screen());
    let notice = h.notice();
    assert!(notice.contains("3 ficheros descartados"), "{notice}");
    assert!(notice.contains("1 línea"), "{notice}");
    assert_refused(&h, "%u");
    // With none left there is no list.
    h.keys("h");
    h.state.notice = None;
    printed(&mut h, &["../../ana2/z".into()]);
    assert!(!h.state.pane().is_list());
    assert!(
        h.notice().contains("1 fichero descartado"),
        "{}",
        h.notice()
    );
    assert_refused(&h, "%u");
}

#[test]
fn t12_a_list_from_before_loses_what_is_outside() {
    let mut h = with(FREE, "ana/d");
    printed(
        &mut h,
        &["f1".into(), "../../fuera/secreto".into(), "f2".into()],
    );
    assert_eq!(h.state.pane().len(), 3);
    h.configure(CONFINED);
    assert_eq!(h.state.pane().len(), 2, "{}", h.notice());
    assert!(
        h.notice().contains("1 fichero descartado"),
        "{}",
        h.notice()
    );
    let before = outside(&h);
    h.keys("gg9dd");
    assert_eq!(outside(&h), before);
}

#[test]
fn t12_paths_outside_are_not_offered() {
    let mut h = harness();
    h.keys(":cd<space>s<tab>");
    let offered = |h: &Harness| match &h.state.mode {
        Mode::Command(command) => command.line.text().to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(offered(&h), "cd sub/", "`salida` leads out");
    for start in ["../../fu", "~/fu", "salida/d", "~/"] {
        h.keys(&format!("<esc>:cd<space>{start}<tab>"));
        assert_eq!(offered(&h), format!("cd {start}"), "{start}");
    }
}

/// The error of a link that leads to itself.
const LOOP: i32 = rustix::io::Errno::LOOP.raw_os_error();

#[derive(Debug, Clone)]
struct Move {
    at: u8,
    keys: &'static str,
}

fn moves() -> impl Strategy<Value = Vec<Move>> {
    let keys = prop::sample::select(vec![
        "l",
        "h",
        "3h",
        "gf",
        "<a-i>",
        "<a-o>",
        ",o",
        "<c-o>",
        "<c-i>",
        "<tab>",
        "H",
        "L",
        "T",
        "'a",
        "'b",
        "ma",
        "yy",
        "3yy",
        "dd",
        "2dd",
        "p",
        "P",
        "al",
        "rl",
        "u",
        "<c-r>",
        "<f5>",
        "2<f6>",
        "cwz<cr>",
        "\"bp",
        "\"bP",
        "\"byy",
        ":cd<space>~/fuera<cr>",
        ":cd<space>..<cr>",
        ":cd<space>~/ana/d/dentro<cr>",
        ":cd<space>salida<space>|<space>delete<cr>",
        ":copy<space>salida<cr>",
        ":move<space>~/fuera<cr>",
        ":move<space>../..<cr>",
        ":mkdir<space>salida/n<cr>",
        ":mkdir<space>n/m<cr>",
        ":touch<space>salida/dir/y<cr>",
        ":touch<cr>",
        ":chmod<space>700<cr>",
        ":tabnew<space>~/ana2<cr>",
        ":sync<space>~<cr>",
        ":trash<cr>",
        ":trash<space>empty<cr>s",
        "DDs",
        ":cd<space>~/ana/d<cr>",
        ":cd<space>~/ana<cr>",
    ]);
    prop::collection::vec(
        (0..9_u8, keys).prop_map(|(at, keys)| Move { at, keys }),
        1..30,
    )
}

/// Where a pane of the screen really is, if it is beyond the limit. One that
/// is hidden may have a path that leads now to somewhere else.
fn astray(h: &Harness, limit: &Path) -> Option<PathBuf> {
    let tab = h.state.current_tab();
    let shown = h.state.layout().panes.into_iter();
    let places = shown.map(|(side, _)| ferruxe::confine::real(tab.panes[side].dir()));
    let mut real = places.filter_map(|place| match place {
        // A link that was moved to where it points leads nowhere.
        Err(e) if e.raw_os_error() == Some(LOOP) => None,
        // One that was renamed from the other pane is not there.
        place => Some(place.unwrap()),
    });
    real.find(|real| !real.starts_with(limit))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 60, ..ProptestConfig::default() })]

    #[test]
    fn t13_nothing_outside_changes(moves in moves()) {
        // With things from before in the marks, registers and history.
        let mut h = with(FREE, "fuera");
        h.keys("ma\"byy:cd<space>~/ana2<cr>mbcw1<cr>:cd<space>~/ana/d<cr>");
        h.configure(CONFINED);
        let before = outside(&h);
        let around: HashSet<String> = h.names("").into_iter().collect();
        let limit = fs::canonicalize(h.home.join("ana")).unwrap();
        for step in &moves {
            h.keys(&format!("{}G{}", step.at + 1, step.keys));
            while matches!(h.state.mode, Mode::Conflict { .. }) {
                h.keys("t");
            }
            h.keys("<esc><esc>");
            let astray = astray(&h, &limit);
            prop_assert!(astray.is_none(), "{astray:?} after {step:?}");
            prop_assert_eq!(&outside(&h), &before, "after {:?}", step);
        }
        // Those that were not on the screen are read again to be shown.
        for _ in 0..h.state.tabs.len() {
            for keys in ["<tab>", "<tab>", "L"] {
                h.keys(keys);
                let astray = astray(&h, &limit);
                prop_assert!(astray.is_none(), "{astray:?} at the end");
            }
        }
        prop_assert_eq!(&outside(&h), &before);
        let now: HashSet<String> = h.names("").into_iter().collect();
        prop_assert_eq!(now, around);
    }
}
