//! The command line, typed key by key.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use common::{Harness, write};
use ferruxe::core::{Effect, Mode, Run};
use ferruxe::input::macros::Output;

/// Types a command, with its colon and Enter.
fn run(h: &mut Harness, line: &str) {
    let line = line.replace('<', "<lt>").replace(' ', "<space>");
    h.keys(&format!(":{line}<cr>"));
}

fn numbered(range: std::ops::RangeInclusive<u32>) -> Vec<String> {
    range.map(|i| format!("f{i:02}")).collect()
}

fn script(h: &mut Harness) -> Run {
    match h.others.pop() {
        Some(Effect::Run(run)) => run,
        other => panic!("{other:?} / {}", h.notice()),
    }
}

#[test]
fn ranges_delete_copy_and_move() {
    let mut h = Harness::twenty();
    run(&mut h, "3,7d");
    let mut left = numbered(1..=2);
    left.extend(numbered(8..=20));
    assert_eq!(h.names("d"), left);
    assert_eq!(h.register('"'), numbered(3..=7));
    h.keys("u");
    run(&mut h, "%d");
    assert!(h.names("d").is_empty());
    h.keys("u");
    h.keys("18G");
    run(&mut h, ".,$d");
    assert_eq!(h.names("d"), numbered(1..=17));
    h.keys("uggVj");
    run(&mut h, "d");
    assert_eq!(h.names("d"), numbered(3..=20), "from the selection");
    h.keys("u");
    fs::create_dir(h.home.join("otro")).unwrap();
    run(&mut h, "1,2copy ~/otro");
    assert_eq!(h.names("otro"), numbered(1..=2));
    h.keys("gg");
    run(&mut h, "copy g01");
    assert!(h.names("d").contains(&"g01".to_string()), "{}", h.notice());
    run(&mut h, "5");
    assert_eq!(h.cursor(), "f05");
}

#[test]
fn moving_around_and_making_things() {
    let mut h = Harness::twenty();
    run(&mut h, "mkdir -p a/b/c");
    assert!(h.home.join("d/a/b/c").is_dir());
    run(&mut h, "cd a/b");
    assert_eq!(h.dir(), "~/d/a/b");
    run(&mut h, "touch x 'y z'");
    assert_eq!(h.names("d/a/b"), ["c", "x", "y z"]);
    run(&mut h, "cd ../..");
    assert_eq!(h.dir(), "~/d");
    run(&mut h, "cd -");
    assert_eq!(h.dir(), "~/d/a/b");
    run(&mut h, "cd");
    assert_eq!(h.dir(), "~");
    run(&mut h, "pwd");
    assert!(h.notice().contains(h.home.to_str().unwrap()) || h.notice() == "~");
    run(&mut h, "back");
    assert_eq!(h.dir(), "~/d/a/b");
    h.keys("u");
    assert!(h.names("d/a/b").iter().all(|n| n == "c"), "{}", h.notice());
}

#[test]
fn rename_chmod_and_select() {
    let mut h = Harness::twenty();
    run(&mut h, "rename nuevo");
    assert_eq!(h.cursor(), "nuevo");
    let mode = |h: &Harness, n: &str| {
        fs::metadata(h.home.join("d").join(n))
            .unwrap()
            .permissions()
            .mode()
            & 0o7777
    };
    run(&mut h, "chmod 750");
    assert_eq!(mode(&h, "nuevo"), 0o750);
    run(&mut h, "chmod u-w,go+w");
    assert_eq!(mode(&h, "nuevo"), 0o572);
    run(&mut h, "chmod abc");
    assert!(h.notice().contains("abc"));
    run(&mut h, "select f0[23]");
    assert_eq!(h.state.pane().marked.len(), 2);
    run(&mut h, "unselect f02");
    assert_eq!(h.state.pane().marked.len(), 1);
    run(&mut h, "d");
    assert_eq!(h.register('"'), ["f03"], "what is marked");
}

#[test]
fn sort_filter_search_and_marks() {
    let mut h = Harness::twenty();
    run(&mut h, "sort -name");
    h.keys("gg");
    assert_eq!(h.cursor(), "f20");
    run(&mut h, "sort name");
    run(&mut h, "filter f0");
    assert_eq!(h.state.pane().len(), 11, "vifm hides what matches");
    run(&mut h, "filter! f0");
    assert_eq!(h.state.pane().len(), 9);
    run(&mut h, "filter");
    assert_eq!(h.state.pane().len(), 20);
    h.keys("gg");
    run(&mut h, "search 1");
    assert_eq!(h.cursor(), "f10");
    h.keys("n");
    assert_eq!(h.cursor(), "f11");
    h.keys("N");
    assert_eq!(h.cursor(), "f10");
    run(&mut h, "mark z");
    h.keys("gg'z");
    assert_eq!(h.cursor(), "f10");
    run(&mut h, "marks");
    let Mode::List { lines, .. } = &h.state.mode else {
        panic!("no list");
    };
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with('z') && l.contains("f10"))
    );
    h.keys("q");
    assert!(matches!(h.state.mode, Mode::Normal));
}

#[test]
fn tabs_options_and_quitting() {
    let mut h = Harness::twenty();
    run(&mut h, "tabnew ~");
    assert_eq!((h.state.tabs.len(), h.dir()), (2, "~".into()));
    run(&mut h, "tabclose");
    assert_eq!(h.state.tabs.len(), 1);
    run(&mut h, "set wrap");
    assert!(h.state.wrap);
    run(&mut h, "set wrap!");
    assert!(!h.state.wrap);
    run(&mut h, "set scrolloff=2");
    assert_eq!(h.state.config.scrolloff, 2);
    run(&mut h, "set nada");
    assert!(h.notice().contains("nada"));
    run(&mut h, "nada");
    assert!(h.notice().contains("no es una orden"));
    run(&mut h, "messages");
    assert!(matches!(&h.state.mode, Mode::List { lines, .. } if !lines.is_empty()));
    h.keys("<esc>");
    run(&mut h, "q!");
    assert_eq!(h.others.pop(), Some(Effect::Quit { save: false }));
    run(&mut h, "wq");
    assert_eq!(h.others.pop(), Some(Effect::Quit { save: true }));
}

#[test]
fn shell_commands_get_their_macros_in_variables() {
    let config = "[behavior]\nshell = true\n";
    let mut h = Harness::new((120, 40), config, |home| {
        for i in 1..=20 {
            write(&home.join(format!("d/f{i:02}")), "");
        }
        home.join("d")
    });
    h.keys("jj");
    run(&mut h, "!echo %c %d");
    let r = script(&mut h);
    assert_eq!(r.script, "echo \"${FERRUXE_1}\" \"${FERRUXE_2}\"");
    assert_eq!(r.env[0].1, "f03");
    assert_eq!(r.dir, h.home.join("d"));
    assert!(!r.pause && !r.background);
    run(&mut h, "!!make");
    assert!(script(&mut h).pause);
    run(&mut h, "!sleep 1 &");
    assert!(script(&mut h).background);
    run(&mut h, "2,4!ls %f");
    let r = script(&mut h);
    assert_eq!(r.env.len(), 3);
    run(&mut h, "!ls %u");
    assert_eq!(script(&mut h).output, Output::Files);
    run(&mut h, "!eval %c");
    assert!(h.notice().contains("eval"));
}

#[test]
fn user_commands_and_keys_that_run_commands() {
    let config = "[commands]\nmkcd = \"mkdir %a | cd %a\"\nzip = \"!zip %c.zip %f\"\n\
                  loop = \":loop\"\n[keys.normal]\n\",o\" = \":sync %c | focus other\"\n\
                  \"X\" = \":!du %c\"\n";
    let mut h = Harness::new((120, 40), config, |home| {
        write(&home.join("d/s/a"), "");
        write(&home.join("d/z"), "");
        home.join("d")
    });
    run(&mut h, "mkcd nuevo");
    assert_eq!(h.dir(), "~/d/nuevo", "{}", h.notice());
    h.keys("h");
    h.keys("G");
    run(&mut h, "zip");
    assert_eq!(script(&mut h).env[1].1, "z");
    h.keys("X");
    assert_eq!(script(&mut h).env[0].1, "z");
    h.keys("gg");
    assert_eq!(h.cursor(), "nuevo");
    h.keys("j,o");
    assert_eq!((h.state.current_tab().active, h.dir()), (1, "~/d/s".into()));
    run(&mut h, "loop");
    assert!(h.notice().contains("loop"), "it stops: {}", h.notice());
}

#[test]
fn history_and_completion() {
    let mut h = Harness::twenty();
    run(&mut h, "pwd");
    run(&mut h, "set wrap");
    h.keys(":<up>");
    assert_eq!(h.state.typed_line().unwrap().1, "set wrap");
    h.keys("<up>");
    assert_eq!(h.state.typed_line().unwrap().1, "pwd");
    h.keys("<down><down><esc>:p<up>");
    assert_eq!(h.state.typed_line().unwrap().1, "pwd", "by prefix");
    h.keys("<esc>:ta<tab>");
    assert_eq!(h.state.typed_line().unwrap().1, "tabnew");
    h.keys("<tab>");
    assert_eq!(h.state.typed_line().unwrap().1, "tabclose");
    h.keys("<esc>");
    fs::create_dir_all(h.home.join("d/sub dir/otro")).unwrap();
    let dir = h.home.join("d");
    h.changed(&dir);
    h.keys(":cd<space>s<tab>");
    assert_eq!(h.state.typed_line().unwrap().1, "cd sub\\ dir/");
    h.keys("<tab><cr>");
    assert_eq!(h.dir(), "~/d/sub dir/otro", "completes inside");
    let saved = h.state.snapshot();
    assert_eq!(saved.commands.last().unwrap(), "cd sub\\ dir/otro/");
}

#[test]
fn emptying_the_trash_asks_and_says_what_goes() {
    let mut h = Harness::twenty();
    h.keys("3dd");
    run(&mut h, "trash empty");
    let Mode::Confirm(question) = &h.state.mode else {
        panic!("no question: {}", h.notice());
    };
    let text = h.asked(question);
    assert!(text.contains("No se puede deshacer"), "{text}");
    h.keys("n");
    assert_eq!(h.names("../Trash/files").len(), 3);
    run(&mut h, "trash empty");
    h.keys("s");
    assert!(h.names("../Trash/files").is_empty(), "{}", h.notice());
    assert!(h.names("../Trash/info").is_empty());
    assert_eq!(h.names("d"), numbered(4..=20));
    run(&mut h, "trash");
    assert!(h.state.pane().dir().ends_with("Trash/files"));
}

#[test]
fn empty_is_an_alias_that_asks_too() {
    let mut h = Harness::twenty();
    h.keys("2dd");
    run(&mut h, "empty");
    assert!(matches!(h.state.mode, Mode::Confirm(_)), "{}", h.notice());
    h.keys("s");
    assert!(h.names("../Trash/files").is_empty(), "{}", h.notice());
    // Only the whole word: nothing that destroys is reached by accident.
    run(&mut h, "emp");
    assert!(h.notice().contains("no es una orden"), "{}", h.notice());
}

#[test]
fn mkcd_with_parents_and_blanks() {
    let config = "[commands]\nmkcd = \"mkdir -p %a | cd %a\"\n";
    let mut h = Harness::new((120, 40), config, |home| {
        fs::create_dir(home.join("d")).unwrap();
        home.join("d")
    });
    run(&mut h, "mkcd 'mi carpeta/nueva'");
    assert_eq!(h.dir(), "~/d/mi carpeta/nueva", "{}", h.notice());
}

fn with_hidden(config: &str) -> Harness {
    Harness::new((100, 30), config, |home| {
        write(&home.join("d/.oculto"), "");
        write(&home.join("d/visible"), "");
        home.join("d")
    })
}

/// How many entries each pane of the tab shows.
fn shown(h: &Harness) -> [usize; 2] {
    let panes = &h.state.current_tab().panes;
    [panes[0].len(), panes[1].len()]
}

#[test]
fn set_dotfiles_shows_and_hides_in_the_active_pane() {
    let mut h = with_hidden("");
    assert_eq!(h.state.pane().len(), 1);
    for (option, count) in [
        ("dotfiles", 2),
        ("nodotfiles", 1),
        ("dotfiles!", 2),
        ("invdotfiles", 1),
    ] {
        run(&mut h, &format!("set {option}"));
        assert_eq!(h.state.pane().len(), count, "{option}: {}", h.notice());
    }
}

#[test]
fn dotfiles_in_the_configuration_rules_over_the_saved_session() {
    let h = with_hidden("[ui]\ndotfiles = true\n");
    assert_eq!(shown(&h)[h.state.current_tab().active], 2);
    // What a session saved with them hidden.
    let mut saved = h.state.snapshot();
    for tab in &mut saved.tabs {
        tab.panes.iter_mut().for_each(|p| p.hidden = false);
    }
    let restored = |config: &str, hidden: bool| {
        let mut saved = saved.clone();
        for tab in &mut saved.tabs {
            tab.panes.iter_mut().for_each(|p| p.hidden = hidden);
        }
        let (config, _) = ferruxe::config::parse(config, "c".as_ref(), &h.home);
        let loaded = ferruxe::config::Loaded {
            config,
            ..Default::default()
        };
        let mut state = ferruxe::core::State::new(loaded, h.home.clone(), (100, 30));
        state.start(&[], &saved, &h.home);
        state.pane().show_hidden
    };
    assert!(restored("[ui]\ndotfiles = true\n", false));
    assert!(!restored("[ui]\ndotfiles = false\n", true));
    // Without the key, what was saved.
    assert!(restored("", true));
    assert!(!restored("", false));
}

#[test]
fn a_reloaded_configuration_applies_a_new_dotfiles() {
    let mut h = with_hidden("");
    let reload = |h: &mut Harness, text: &str| {
        let (config, _) = ferruxe::config::parse(text, "c".as_ref(), &h.home);
        let loaded = ferruxe::config::Loaded {
            config,
            ..Default::default()
        };
        let effects = h
            .state
            .message(ferruxe::core::Message::Config(Box::new(loaded)));
        h.carry_out(effects);
    };
    reload(&mut h, "[ui]\ndotfiles = true\n");
    assert_eq!(h.state.pane().len(), 2);
    // Saving the file again for something else leaves `za` alone.
    h.keys("za");
    reload(&mut h, "[ui]\ndotfiles = true\nscrolloff = 2\n");
    assert_eq!(h.state.pane().len(), 1);
}
