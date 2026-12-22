//! What a command line means, before anything runs.

use ferruxe::input::ex::{Address, Line, Range, Statement, arguments, parse};

fn one(text: &str) -> Statement {
    let mut all = parse(text, &["mkcd", "vgrep", "Zip"]).unwrap();
    assert_eq!(all.len(), 1, "{text}");
    all.remove(0)
}

fn builtin(text: &str) -> (Option<Range>, &'static str, bool, String) {
    match one(text) {
        Statement::Builtin(Line {
            range,
            name,
            bang,
            args,
        }) => (range, name, bang, args),
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn names_and_their_abbreviations() {
    for (typed, name) in [
        ("cd x", "cd"),
        ("mkdir x", "mkdir"),
        ("d", "delete"),
        ("co x", "copy"),
        ("m x", "move"),
        ("tabc", "tabclose"),
        ("q", "q"),
        ("qa", "qa"),
        ("wq", "wq"),
        ("reg", "registers"),
        ("se wrap", "set"),
        ("e", "edit"),
        ("mes", "messages"),
        ("undol", "undolist"),
    ] {
        assert_eq!(builtin(typed).1, name, "{typed}");
    }
    assert!(parse("nada", &[]).is_err());
    assert!(parse("t", &[]).is_err(), "ambiguous");
    assert!(builtin("q!").2);
}

#[test]
fn ranges() {
    use Address::{Current, Last, Mark, Number};
    let range = |from, to| Some(Range { from, to });
    for (text, expected) in [
        ("3,7d", range(Number(3, 0), Number(7, 0))),
        (".,$d", range(Current(0), Last(0))),
        ("%d", range(Number(1, 0), Last(0))),
        ("'<,'>d", range(Mark('<', 0), Mark('>', 0))),
        (".+2,$-1d", range(Current(2), Last(-1))),
        ("5d", range(Number(5, 0), Number(5, 0))),
        ("d", None),
    ] {
        assert_eq!(builtin(text).0, expected, "{text}");
    }
    assert_eq!(one("12"), Statement::Goto(Number(12, 0)));
    assert_eq!(one("$"), Statement::Goto(Last(0)));
    assert!(parse("3,x", &[]).is_err());
}

#[test]
fn shell_commands_take_the_whole_line() {
    let shell = |text, script: &str, pause, background| {
        assert_eq!(
            one(text),
            Statement::Shell {
                range: None,
                script: script.into(),
                pause,
                background
            },
            "{text}"
        );
    };
    shell("!ls | wc -l", "ls | wc -l", false, false);
    shell("!!make %a", "make %a", true, false);
    shell("!vlc %f &", "vlc %f", false, true);
    shell("!true && false", "true && false", false, false);
    assert!(parse("!", &[]).is_err());
}

#[test]
fn a_bar_separates_our_own_commands() {
    let all = parse("mkdir a | cd 'a|b' |pwd", &[]).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(
        arguments("'a|b' c\\ d \"e\\\"f\" ''").unwrap(),
        ["a|b", "c d", "e\"f", ""]
    );
    assert!(arguments("'abc").is_err());
}

#[test]
fn user_commands_are_found_by_name_or_prefix() {
    for (text, name, args) in [
        ("mkcd dir with space", "mkcd", "dir with space"),
        ("vg x | y", "vgrep", "x | y"),
        ("Zip", "Zip", ""),
    ] {
        assert_eq!(
            one(text),
            Statement::User {
                range: None,
                name: name.into(),
                args: args.into()
            }
        );
    }
}
