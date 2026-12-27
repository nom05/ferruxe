//! Section 12: languages.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use common::{Harness, write};
use ferruxe::claude::open::Start;
use ferruxe::config;
use ferruxe::core::{CHOICES, COMPARE, Effect, JobOrder, Message, Mode, Question};
use ferruxe::i18n::{Lang, Text};
use ferruxe::ops::{Choice, Conflict, JobState, JobView, Progress, Request, Stat};
use fluent_bundle::FluentResource;

/// Each message with its attributes and the variables that it uses.
fn outline(lang: Lang) -> BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> {
    let resource = FluentResource::try_new(lang.source().into())
        .unwrap_or_else(|(_, e)| panic!("{}: {e:?}", lang.code()));
    assert!(resource.entries().count() > 0);
    let mut out = BTreeMap::new();
    let mut id = String::new();
    for line in lang.source().lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with([' ', '}', '\t']) {
            id = line.split_once('=').expect(line).0.trim().to_string();
            let twice = out.insert(id.clone(), (BTreeSet::new(), BTreeSet::new()));
            assert!(twice.is_none(), "{}: {id} twice", lang.code());
        }
        let entry = out.get_mut(&id).unwrap();
        if let Some(name) = line.trim().strip_prefix('.') {
            entry
                .0
                .insert(name.split_once('=').unwrap().0.trim().into());
        }
        for part in line.split('$').skip(1) {
            let end = part
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
                .unwrap_or(part.len());
            entry.1.insert(part[..end].into());
        }
    }
    out
}

#[test]
fn l01_every_catalog_has_the_same_messages_and_gaps() {
    let model = outline(Lang::Es);
    for lang in Lang::ALL {
        let other = outline(lang);
        let names = |o: &BTreeMap<String, _>| o.keys().cloned().collect::<BTreeSet<_>>();
        let (a, b) = (names(&model), names(&other));
        let apart: Vec<_> = a.symmetric_difference(&b).collect();
        assert!(apart.is_empty(), "{}: {apart:?}", lang.code());
        for (id, gaps) in &model {
            assert_eq!(gaps, &other[id], "{}: {id}", lang.code());
        }
    }
}

#[test]
fn l01_every_message_can_be_formatted() {
    for lang in Lang::ALL {
        for (id, (_, gaps)) in outline(lang) {
            for n in [0_u64, 1, 2, 5] {
                let mut text = Text::new(String::leak(id.clone()));
                for gap in &gaps {
                    text = text.with(String::leak(gap.clone()), n);
                }
                let words = lang.catalog().format(&text);
                assert!(words.is_ok_and(|w| !w.is_empty()), "{}: {id}", lang.code());
            }
        }
    }
}

#[test]
fn l02_the_language_comes_from_the_environment() {
    let of = |vars: &[(&str, &str)]| {
        Lang::from_env(|name| {
            let found = vars.iter().find(|(n, _)| *n == name);
            found.map(|(_, v)| v.to_string())
        })
    };
    assert_eq!(of(&[("LANG", "es_ES.UTF-8")]), Lang::Es);
    assert_eq!(of(&[("LANG", "gl")]), Lang::Gl);
    assert_eq!(of(&[("LANG", "fr_CA@euro")]), Lang::Fr);
    for other in ["C", "C.UTF-8", "POSIX", "de_DE.UTF-8", "", "esperanto"] {
        assert_eq!(of(&[("LANG", other)]), Lang::En, "{other}");
    }
    assert_eq!(of(&[]), Lang::En);
    // The first that is not empty decides, even if it is unknown.
    assert_eq!(
        of(&[("LC_ALL", ""), ("LC_MESSAGES", "gl_ES"), ("LANG", "es_ES")]),
        Lang::Gl
    );
    assert_eq!(of(&[("LC_ALL", "C"), ("LANG", "es_ES")]), Lang::En);
}

#[test]
fn l05_plurals_follow_each_language() {
    let say = |lang: Lang, n: u64| {
        lang.catalog()
            .text(&Text::new("ops-lost-date").with("n", n))
    };
    for (lang, one, many) in [
        (Lang::Es, "fichero", "ficheros"),
        (Lang::En, "file", "files"),
        (Lang::Fr, "fichier", "fichiers"),
        (Lang::Gl, "ficheiro", "ficheiros"),
    ] {
        let zero = if lang == Lang::Fr { one } else { many };
        for (n, word) in [(0, zero), (1, one), (2, many)] {
            let words = say(lang, n);
            assert!(words.ends_with(&format!(" {n} {word}")), "{words}");
        }
    }
}

#[test]
fn what_fills_a_gap_is_made_safe_and_adds_no_marks() {
    let text = Text::new("ops-gone").with("path", "a\x1b[31m\u{202e}b");
    let words = Lang::Es.catalog().text(&text);
    assert!(
        !words.contains(['\x1b', '\u{202e}', '\u{2068}', '\u{2069}']),
        "{words:?}"
    );
    assert!(words.ends_with(" ya no está"));
}

/// A pane with a file, in a language.
fn speaking(lang: Lang, size: (u16, u16)) -> Harness {
    let config = format!("[ui]\nlanguage = \"{}\"\n", lang.code());
    Harness::new(size, &config, |home| {
        write(&home.join("d/uno"), "1");
        write(&home.join("d/dos"), "2");
        home.join("d")
    })
}

#[test]
fn l02_the_configuration_decides_and_is_read_again() {
    let mut h = speaking(Lang::Gl, (120, 40));
    h.keys("u");
    assert_eq!(h.notice(), "non hai nada que desfacer");
    h.keys("j");
    let loaded = config::Loaded {
        lang: Lang::Fr,
        ..config::Loaded::default()
    };
    h.state.message(Message::Config(Box::new(loaded)));
    assert_eq!(h.notice(), "configuration rechargée");
    let home = Path::new("/home/u");
    let read = |text: &str| config::parse(text, Path::new("c"), home);
    assert_eq!(read("[ui]\nlanguage = \"auto\"").0.language, None);
    assert_eq!(read("[ui]\nlanguage = \"en\"").0.language, Some(Lang::En));
    assert_eq!(read("[ui]\nlanguage = \"de\"").1.len(), 1);
}

/// A conflict between two files, or between two directories.
fn with_conflict(h: &mut Harness, dirs: bool) {
    let side = |name: &str| {
        let path = h.home.join(name);
        if dirs {
            fs::create_dir_all(&path).unwrap();
        } else {
            write(&path, name);
        }
        (Stat::of(&path).unwrap(), path)
    };
    let ((source, from), (target, to)) = if dirs {
        (side("x/dir"), side("y/dir"))
    } else {
        (side("x/algo"), side("y/algo"))
    };
    let conflict = Conflict {
        id: 7,
        from,
        to,
        source,
        target,
        origin: None,
    };
    h.state.mode = Mode::Conflict {
        job: 1,
        conflict: conflict.clone(),
    };
    let job = JobView {
        id: 1,
        title: Text::new("job-empty-trash"),
        state: JobState::Waiting,
        progress: Progress::default(),
        speed: 0,
        left: None,
        conflicts: vec![conflict],
        errors: Vec::new(),
        failed: 0,
    };
    h.state.jobs = vec![job];
}

#[test]
fn l03_the_keys_of_the_conflicts_do_what_the_screen_says() {
    for lang in Lang::ALL {
        let catalog = lang.catalog();
        let mut seen = BTreeSet::new();
        for id in CHOICES.map(|(_, id)| id).into_iter().chain([COMPARE]) {
            let key = catalog.key(id).unwrap();
            assert!(key.is_ascii_lowercase(), "{} {id}", lang.code());
            assert!(seen.insert(key), "{} {id}: {key} twice", lang.code());
        }
        for (choice, id) in CHOICES {
            let key = catalog.key(id).unwrap();
            let mut h = speaking(lang, (90, 30));
            with_conflict(&mut h, choice == Choice::Merge);
            let screen = h.screen();
            let label = format!("{key} {}", catalog.get(id));
            assert!(screen.contains(&label), "{label}\n{screen}");
            for (typed, all) in [(key, false), (key.to_ascii_uppercase(), true)] {
                with_conflict(&mut h, choice == Choice::Merge);
                h.others.clear();
                let effects = press(&mut h, typed);
                let answer = effects.iter().find_map(|e| match e {
                    Effect::Job(JobOrder::Answer(1, answer)) => Some(*answer),
                    _ => None,
                });
                let answer = answer.unwrap_or_else(|| panic!("{label}: {effects:?}"));
                assert_eq!((answer.choice, answer.all), (choice, all), "{label}");
            }
        }
        let mut h = speaking(lang, (90, 30));
        with_conflict(&mut h, false);
        let effects = press(&mut h, catalog.key(COMPARE).unwrap());
        assert!(effects.iter().any(|e| matches!(e, Effect::Compare(..))));
    }
}

/// One key, without carrying out what it asks for.
fn press(h: &mut Harness, key: char) -> Vec<Effect> {
    h.state.push_key(ferruxe::input::Key::char(key));
    h.state.step(true).unwrap_or_default()
}

#[test]
fn l03_only_the_yes_of_the_language_and_y_confirm() {
    for lang in Lang::ALL {
        let yes = lang.catalog().key("confirm-yes").unwrap();
        for key in ('a'..='z').chain(['1', ' ']) {
            let mut h = speaking(lang, (90, 30));
            h.keys("DD");
            assert!(matches!(h.state.mode, Mode::Confirm(_)));
            assert!(h.screen().contains(&format!("{yes} ")));
            h.keys(
                if key == ' ' {
                    "<space>".into()
                } else {
                    key.to_string()
                }
                .as_str(),
            );
            let gone = h.names("d").len() == 1;
            assert_eq!(gone, key == yes || key == 'y', "{} {key}", lang.code());
        }
    }
}

#[test]
fn l06_the_dialogs_fit_in_a_small_terminal() {
    for lang in Lang::ALL {
        let catalog = lang.catalog();
        let mut h = speaking(lang, (60, 20));
        let words = |text: &str| {
            text.split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        for dirs in [false, true] {
            with_conflict(&mut h, dirs);
            let Mode::Conflict { conflict, .. } = h.state.mode.clone() else {
                unreachable!();
            };
            let screen = h.screen();
            let shown = CHOICES.iter().filter(|(c, _)| conflict.allows(*c));
            let mut parts: Vec<String> = shown
                .map(|(_, id)| format!("{} {}", catalog.key(id).unwrap(), catalog.get(id)))
                .collect();
            parts.push(format!(
                "{} {}",
                catalog.key(COMPARE).unwrap(),
                catalog.get(COMPARE)
            ));
            parts.extend(
                ["conflict-help", "conflict-newer"]
                    .map(|id| catalog.get(id))
                    .into_iter()
                    .take(1),
            );
            for part in parts {
                assert!(screen.contains(&part), "{} «{part}»\n{screen}", lang.code());
            }
        }
        let long = |n: usize| PathBuf::from(format!("/d/{}", "n".repeat(n)));
        for question in [
            Question::DeleteForever(vec![long(200)]),
            Question::DeleteForever(vec![long(3), long(4)]),
            Question::EmptyTrash { near: "/".into() },
            Question::Quit { save: true },
            Question::Claude(Start::Open),
            Question::SameNames {
                n: 1000,
                name: "n".repeat(200).into(),
                title: "".into(),
                done: "done-copy",
                request: Request::Trash(Vec::new()),
            },
        ] {
            let asked = h.state.question(&question, 28);
            let asked = catalog.text(&asked);
            h.state.mode = Mode::Confirm(question);
            let screen = h.screen();
            // The last words are what warns, and the answers come after.
            let last = words(&asked).pop().unwrap();
            assert!(screen.contains(&last), "{asked}\n{screen}");
            let yes = catalog.key("confirm-yes").unwrap();
            let keys = Text::new("confirm-yes").with("key", yes);
            assert!(screen.contains(&catalog.text(&keys)), "{screen}");
        }
    }
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The program without comments or tests, and its literals with what comes
/// before each.
fn literals(source: &str) -> Vec<(String, String)> {
    let source = source.split("#[cfg(test)]\nmod").next().unwrap();
    let token =
        regex::Regex::new(r#"(?s)//[^\n]*|'(?:\\.[^']*|[^\\'])'|"((?:[^"\\]|\\.)*)""#).unwrap();
    let mut out = Vec::new();
    let mut end = 0;
    for found in token.captures_iter(source) {
        let whole = found.get(0).unwrap();
        if let Some(text) = found.get(1) {
            let before: String = source[end..whole.start()].split_whitespace().collect();
            out.push((before, text.as_str().into()));
        }
        end = whole.end();
    }
    out
}

#[test]
fn l04_no_words_for_the_user_are_left_in_the_program() {
    let known = outline(Lang::Es);
    let words = regex::Regex::new(r"\p{L}{2,}[,:]? \p{L}{2,}|[áéíóúñ¿¡«»]").unwrap();
    // For the shell, a multiplexer or the trash of the desktop, or in the words of vifm.
    let not_words = [
        "exec ",
        "diff -ru",
        "tuios ",
        "zellij ",
        "tmux ",
        "layout {{",
        "options --",
        "-selection",
        "[Trash Info]",
        ":set ",
        ":write ",
    ];
    let takes_message =
        regex::Regex::new(r"(Text::new|failure|\.info|\.warn|\.fail|missing|Err|ok_or|cx\.get|catalog\.get|catalog\(\)\.get|catalog\.key|catalog\(\)\.key|r\.error|at|report)\((&?[\w.]+(\(\))?,)*$")
            .unwrap();
    let mut files = Vec::new();
    sources(Path::new("src"), &mut files);
    let mut wrong = Vec::new();
    let mut used = BTreeSet::new();
    // The words of an error go through `ops::explain`, that has its own.
    let spoken = regex::Regex::new(r"\b(e|err|error)\.to_string\(\)").unwrap();
    for file in &files {
        let source = fs::read_to_string(file).unwrap();
        let program = source.split("#[cfg(test)]\nmod").next().unwrap();
        if spoken.is_match(program) {
            wrong.push(format!("{}: the words of an error", file.display()));
        }
        // What is written for Claude and not for the user. There, an error is
        // not a message, but the rest is.
        let for_claude = file.starts_with("src/claude");
        // The words of the TOML library, to recognize them.
        let foreign = for_claude || file.ends_with("config/syntax.rs");
        for (before, text) in literals(&source) {
            used.insert(text.clone());
            let crash = before.ends_with(".expect(") || before.ends_with("panic!(");
            let skipped = foreign || crash || not_words.iter().any(|w| text.contains(w));
            if words.is_match(&text) && !skipped {
                wrong.push(format!("{}: {text}", file.display()));
            }
            let message = takes_message.is_match(&before)
                && (!for_claude || before.ends_with("Text::new(") || before.ends_with("failure("));
            if message && !known.contains_key(&text) {
                wrong.push(format!("{}: no message {text}", file.display()));
            }
        }
    }
    let unused: Vec<_> = known.keys().filter(|id| !used.contains(*id)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(unused.is_empty(), "{unused:#?}");
}
