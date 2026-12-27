//! Shell commands are off by default: what is typed never reaches a shell as
//! code, and what the configuration says still works (section 8).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::{Harness, write};
use ferruxe::config::{self, Loaded};
use ferruxe::core::{Effect, Message, Mode, Purpose, Run};
use ferruxe::i18n::Lang;
use ferruxe::input::Key;
use ferruxe::multiplexer::Spot;
use ferruxe::open::Launch;

const ON: &str = "[behavior]\nshell = true\n";

/// `d/f1.txt`, `d/sub/` and a `d/f2.pdf`, with the cursor on `sub`.
fn harness(config: &str) -> Harness {
    Harness::new((160, 45), config, |home| {
        write(&home.join("d/f1.txt"), "uno\n");
        write(&home.join("d/f2.pdf"), "%PDF\n");
        write(&home.join("d/sub/dentro"), "");
        home.join("d")
    })
}

/// Types the characters one by one, as a person would, and no Enter.
fn write_down(h: &mut Harness, text: &str) {
    for c in text.chars() {
        h.state.push_key(Key::char(c));
        while let Some(effects) = h.state.step(true) {
            h.carry_out(effects);
        }
    }
}

/// Types a command line, with its colon and Enter.
fn typed(h: &mut Harness, line: &str) {
    write_down(h, &format!(":{line}"));
    h.keys("<cr>");
}

/// What the line asked a shell to do, if anything.
fn runs(h: &mut Harness) -> Vec<Run> {
    let mut found = Vec::new();
    h.others.retain(|e| match e {
        Effect::Run(run) => {
            found.push(run.clone());
            false
        }
        _ => true,
    });
    found
}

fn run(h: &mut Harness) -> Run {
    match runs(h).pop() {
        Some(run) => run,
        None => panic!("nothing runs: {}", h.notice()),
    }
}

/// Nothing was asked of a shell, and the notice says how to allow it.
fn assert_refused(h: &mut Harness, what: &str) {
    let asked: Vec<&Effect> = h
        .others
        .iter()
        .filter(|e| {
            matches!(
                e,
                Effect::Run(_) | Effect::Shell(_) | Effect::Terminal { .. }
            )
        })
        .collect();
    assert!(asked.is_empty(), "{what}: {asked:?}");
    assert!(
        h.notice().contains("shell = true"),
        "{what}: {}",
        h.notice()
    );
}

/// The script as `ferruxe` would run it, but here and capturing what it says.
fn output(run: &Run, dir: &Path) -> String {
    let out = Command::new("/bin/sh")
        .arg("-c")
        .arg(&run.script)
        .current_dir(dir)
        .envs(run.env.iter().cloned())
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn reload(h: &mut Harness, text: &str) {
    let (config, diagnostics) = config::parse(text, Path::new("config.toml"), &h.home);
    let loaded = Loaded {
        lang: Lang::Es,
        config,
        diagnostics,
        ..Loaded::default()
    };
    let effects = h.state.message(Message::Config(Box::new(loaded)));
    h.carry_out(effects);
}

const TYPED: [&str; 8] = [
    "!touch x",
    "!!touch x",
    "!touch x &",
    "!ls %u",
    "!touch x %m",
    "%!touch x",
    "cd sub | !touch x",
    "cd sub|pwd|!touch x",
];

#[test]
fn s01_typed_shell_commands_are_refused_by_default() {
    let mut h = harness("");
    for line in TYPED {
        typed(&mut h, line);
        assert_refused(&mut h, line);
        assert!(matches!(h.state.mode, Mode::Normal), "{line}");
        assert_eq!(h.dir(), "~/d", "nothing of the line runs: {line}");
    }
}

#[test]
fn s02_nothing_opens_a_shell_by_default() {
    let config = "[commands]\nabre = \":shell\"\n\
                  [keys.normal]\n\"X\" = \":shell\"\n\",x\" = \"s\"\n";
    let mut h = harness(config);
    for keys in ["s", ",t", ",T", "X", ",x"] {
        h.keys(keys);
        assert_refused(&mut h, keys);
    }
    for line in ["shell", "sh", "abre", "cd sub | shell", "cd sub | abre"] {
        typed(&mut h, line);
        assert_refused(&mut h, line);
        assert_eq!(h.dir(), "~/d", "nothing of the line runs: {line}");
    }
}

#[test]
fn s02_completion_and_hints_do_not_offer_it() {
    let offered = |config: &str| {
        let mut h = harness(config);
        h.keys(":she<tab>");
        let completed = h.state.typed_line().unwrap().1.to_string();
        h.keys("<esc>,");
        let hints: Vec<String> = h.state.hints().into_iter().map(|(k, _)| k).collect();
        (completed, hints)
    };
    let (completed, hints) = offered("");
    assert_eq!(completed, "she");
    assert!(!hints.contains(&"t".into()), "{hints:?}");
    assert!(hints.contains(&"c".into()), "{hints:?}");
    let (completed, hints) = offered(ON);
    assert_eq!(completed, "shell");
    assert!(hints.contains(&"t".into()), "{hints:?}");
}

#[test]
fn s03_with_shell_true_everything_works_as_before() {
    let mut h = harness(&format!("{ON}[commands]\neco = \"!echo %a\"\n"));
    for line in TYPED {
        h.keys(":cd<space>~/d<cr>");
        typed(&mut h, line);
        run(&mut h);
    }
    h.keys("s");
    assert!(matches!(h.others.pop(), Some(Effect::Shell(_))));
    h.keys(",t");
    let spot = |h: &mut Harness| match h.others.pop() {
        Some(Effect::Terminal { spot, .. }) => spot,
        other => panic!("{other:?}"),
    };
    assert_eq!(spot(&mut h), Spot::Beside);
    h.keys(",T");
    assert_eq!(spot(&mut h), Spot::Tab);
    typed(&mut h, "shell");
    assert!(matches!(h.others.pop(), Some(Effect::Shell(_))));
    // What is typed after an own command is code again.
    typed(&mut h, "eco a; echo b");
    let run = run(&mut h);
    assert_eq!(output(&run, &h.home), "a\nb\n");
}

#[test]
fn s03_a_saved_configuration_applies_at_once_both_ways() {
    let mut h = harness("");
    typed(&mut h, "!true");
    assert_refused(&mut h, "off");
    reload(&mut h, ON);
    typed(&mut h, "!true");
    run(&mut h);
    reload(&mut h, "");
    typed(&mut h, "!true");
    assert_refused(&mut h, "off again");
    h.keys("s");
    assert_refused(&mut h, "off again");
}

#[test]
fn s04_what_the_configuration_says_still_works() {
    let config = concat!(
        "[commands]\n",
        "zip = \"!zip %c.zip %f\"\n",
        "eco = \"echo %a\"\n",
        "dentro = \":cd sub | !true\"\n",
        "[keys.normal]\n",
        "\"X\" = \":!du %c\"\n",
        "\",l\" = \":!ls<space>-l<cr>\"\n",
        "\",e\" = \":eco<space>a;<space>b<cr>\"\n",
        "\",f\" = \":eco a; b\"\n",
        "[[open]]\n",
        "match = [\"*.txt\"]\n",
        "run = \"cat %c\"\n",
        "[[preview]]\n",
        "match = [\"*.pdf\"]\n",
        "run = \"echo VISTO\"\n",
    );
    let mut h = harness(config);
    typed(&mut h, "zip");
    assert_eq!(run(&mut h).env.len(), 2);
    h.keys("X");
    assert!(run(&mut h).script.to_string_lossy().starts_with("du "));
    h.keys(",l");
    assert_eq!(run(&mut h).script, "ls -l");
    // Arguments that the configuration wrote are the user's code.
    for keys in [",e", ",f"] {
        h.keys(keys);
        assert_eq!(run(&mut h).script, "echo a; b", "{keys}");
    }
    typed(&mut h, "dentro");
    assert_eq!(run(&mut h).script, "true");
    assert_eq!(h.dir(), "~/d/sub");
    typed(&mut h, "cd ~/d");

    // A rule of `[[preview]]` and one of `[[open]]`.
    h.keys("G");
    assert_eq!(h.cursor(), "f2.pdf");
    assert!(h.screen().contains("VISTO"), "{}", h.screen());
    h.keys("k");
    h.keys("gb");
    let Some(Effect::Programs { path, .. }) = h.others.pop() else {
        panic!("{}", h.notice());
    };
    let rule = h.state.config.open[0].clone();
    let effects = h.state.message(Message::Resolved {
        path,
        purpose: Purpose::Open,
        choices: vec![Launch::Rule(rule)],
    });
    h.carry_out(effects);
    assert!(run(&mut h).script.to_string_lossy().starts_with("cat "));

    // The editor, the configuration and the renaming in bulk.
    h.keys("<f4>");
    assert!(matches!(h.others.pop(), Some(Effect::Edit(_))));
    typed(&mut h, "edit");
    assert!(matches!(h.others.pop(), Some(Effect::EditAll(_))));
    h.keys(",c");
    assert!(matches!(h.others.pop(), Some(Effect::EditConfig)));
    typed(&mut h, "%rename");
    assert!(matches!(h.others.pop(), Some(Effect::EditNames { .. })));
}

#[test]
fn s05_what_is_typed_after_an_own_command_is_only_words() {
    let config = "[commands]\neco = \"!printf '%%s|' %a\"\n";
    let mut h = harness(config);
    let typed_args = "a;touch p1 && $(touch p2) `touch p3` |touch p4 >p5 uno\ntouch_p6";
    typed(&mut h, &format!("eco {typed_args}"));
    let run = run(&mut h);
    assert!(!run.script.to_string_lossy().contains("touch"), "{run:?}");
    let place = tempfile::tempdir().unwrap();
    let expected: String = typed_args.split(' ').map(|w| format!("{w}|")).collect();
    assert_eq!(output(&run, place.path()), expected);
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}

#[test]
fn s05_quotes_join_words_and_dashes_are_not_options() {
    let config = "[commands]\neco = \"!printf '%%s|' %a\"\ncorre = \"!sh %a\"\n";
    let mut h = harness(config);
    typed(&mut h, "eco 'a b' c\\ d %c -x");
    let echoed = run(&mut h);
    assert_eq!(output(&echoed, &h.home), "a b|c d|%c|./-x|");
    typed(&mut h, "eco");
    assert!(run(&mut h).env.is_empty());
    // As with `%f`, a shell cannot be handed `-c` and a program.
    typed(&mut h, "corre -c 'touch p'");
    let shelled = run(&mut h);
    let place = tempfile::tempdir().unwrap();
    output(&shelled, place.path());
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}

#[test]
fn s05_typed_words_are_never_the_program() {
    for definition in [
        "!%a",
        "!./%a",
        "!env %a",
        "!x=1 %a",
        "!true; %a",
        "!true && %a",
        "!echo $(%a)",
        "!sh -c %a",
        "!sh -c '%a'",
        "!sh -c \\\"%a\\\"",
        "!eval %a",
        "!echo %a | sh",
        "!perl -e '%a'",
        "!ssh host %a",
        // After `-` or `+`, the word says which flag or command it is.
        "!sh -%a",
        "!vim \\\"+grep %a\\\"",
        "!nvim +%a",
        // These run what follows.
        "!sudo %a",
        "!nice %a",
        "!ls | xargs %a",
    ] {
        let mut h = harness(&format!("[commands]\nx = \"{definition}\"\n"));
        typed(&mut h, "x touch p");
        assert!(runs(&mut h).is_empty(), "{definition}");
        // It would work with the shell on, and the notice says so.
        assert_refused(&mut h, definition);
    }
}

#[test]
fn s05_other_refusals_keep_their_reason() {
    let mut h = harness("[commands]\nx = \"!sh -c %f %a\"\ny = \"!tar -x%a.tar %f\"\n");
    typed(&mut h, "x");
    assert!(h.notice().contains("macro"), "{}", h.notice());
    assert!(!h.notice().contains("shell = true"), "{}", h.notice());
    // Glued to the option of a program that is no shell, it is only a value.
    typed(&mut h, "y f");
    run(&mut h);
}

#[test]
fn s06_typed_words_add_no_command_to_an_own_one() {
    let config = concat!(
        "[commands]\n",
        "ir = \":cd %a\"\n",
        "eco = \"!echo %a\"\n",
        "dos = \":pwd | !echo %a\"\n",
        "otro = \":eco %a\"\n",
        "mkcd = \"mkdir %a | cd %a\"\n",
    );
    let mut h = harness(config);
    for line in ["ir x|!touch y", "ir x | !touch y", "ir sub|shell"] {
        typed(&mut h, line);
        assert!(runs(&mut h).is_empty(), "{line}");
        assert!(
            !h.others.iter().any(|e| matches!(e, Effect::Shell(_))),
            "{line}"
        );
        assert!(!h.home.join("d/y").exists(), "{line}");
    }
    // Through a definition of our commands, the words are still only words.
    for line in ["dos a;b", "otro a;b"] {
        typed(&mut h, line);
        let run = run(&mut h);
        assert_eq!(run.env[0].1, "a;b", "{line}: {run:?}");
        assert!(!run.script.to_string_lossy().contains(';'), "{line}");
    }
    typed(&mut h, "mkcd nuevo");
    assert_eq!(h.dir(), "~/d/nuevo", "{}", h.notice());
}

#[test]
fn s07_a_line_left_open_or_recalled_is_typed() {
    let config = concat!(
        "[keys.normal]\n",
        "\",e\" = \":!<space>\"\n",
        "\",d\" = \":!touch<space>x<space>\"\n",
        "\",h\" = \":<up><cr>\"\n",
        "\",k\" = \":!cat<space><tab><cr>\"\n",
    );
    let mut h = harness(config);
    h.keys(",e");
    write_down(&mut h, "touch x");
    h.keys("<cr>");
    assert_refused(&mut h, "typed after a binding");
    h.keys(",d<cr>");
    assert_refused(&mut h, "accepted by hand");
    h.keys(":<up><cr>");
    assert_refused(&mut h, "from the history");
    h.keys(",h");
    assert_refused(&mut h, "from the history by a binding");
    h.keys(",k");
    assert_refused(&mut h, "with a completed name");
}

#[test]
fn s07_history_written_with_the_shell_on_is_refused_when_off() {
    let mut h = harness(ON);
    typed(&mut h, "!true");
    run(&mut h);
    reload(&mut h, "");
    h.keys(":<up><cr>");
    assert_refused(&mut h, "old history");
}

#[test]
fn s08_a_wrong_value_warns_and_stays_off() {
    let mut h = harness("[behavior]\nshell = \"sí\"\n");
    assert!(h.notice().contains("config.toml:2"), "{}", h.notice());
    typed(&mut h, "!true");
    assert_refused(&mut h, "wrong value");
    for option in ["set shell", "set shell=true", "set noshell"] {
        typed(&mut h, option);
        assert!(h.notice().contains("opción"), "{option}: {}", h.notice());
        assert!(!h.state.config.shell, "{option}");
    }
}
