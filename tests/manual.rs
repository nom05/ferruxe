//! The manual and the README: that they name everything, agree with each other
//! and give examples that work. And the licenses of what goes in the binary.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::Harness;
use ferruxe::config::{self, Diagnostic, Theme};
use ferruxe::i18n::Lang;
use ferruxe::input::ex::COMMANDS;
use ferruxe::input::macros::{Context, shell, words};
use ferruxe::input::{Keymap, keys_to_string};

const LANGS: [&str; 2] = ["es", "en"];
const READMES: [&str; 4] = ["README.md", "README.es.md", "README.fr.md", "README.gl.md"];

fn pages(lang: &str) -> BTreeMap<String, String> {
    fs::read_dir(Path::new("docs/manual").join(lang))
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            let name = p.file_name().unwrap().to_str().unwrap().to_string();
            (name, fs::read_to_string(&p).unwrap())
        })
        .collect()
}

/// What is between backquotes, out of the blocks of code.
fn code_spans(text: &str) -> BTreeSet<String> {
    let mut spans = BTreeSet::new();
    let mut block = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            block = !block;
        } else if !block {
            // A name with backquotes in it is not needed.
            let parts: Vec<&str> = line.split('`').collect();
            spans.extend(parts.iter().skip(1).step_by(2).map(ToString::to_string));
        }
    }
    spans
}

/// The names that the program says that it admits in the place of a wrong one.
fn admitted(found: Vec<Diagnostic>) -> Vec<String> {
    let texts = found.iter().map(|d| Lang::En.catalog().text(&d.message));
    let text = texts
        .into_iter()
        .find(|t| t.contains("zz"))
        .unwrap_or_else(|| panic!("{found:?}"));
    let (_, names) = text.rsplit_once(": ").unwrap();
    names.split(", ").map(String::from).collect()
}

fn keys_of(place: &str) -> Vec<String> {
    let text = format!("{place}\nzz = 1\n");
    admitted(config::parse(&text, Path::new("c"), Path::new("/h")).1)
}

#[test]
fn m01_the_manuals_name_everything() {
    let mut names: Vec<String> = Vec::new();
    names.extend(COMMANDS.iter().map(|(name, ..)| format!(":{name}")));
    for map in [Keymap::factory_normal(), Keymap::factory_visual()] {
        names.extend(map.iter().map(|(keys, _)| keys_to_string(keys)));
    }
    let ui = keys_of("[ui]");
    assert!(
        ui.contains(&"language".to_string()) && ui.len() == 11,
        "{ui:?}"
    );
    names.extend(ui);
    names.extend(keys_of("[behavior]"));
    names.extend(["[ui]", "[behavior]", "[marks]", "[commands]"].map(String::from));
    names.extend(["[keys.normal]", "[keys.visual]"].map(String::from));
    names.extend(["[[open]]", "[[preview]]", "[[icon]]"].map(String::from));
    names.push("[claude]".into());
    names.extend(keys_of("[claude]"));
    assert_eq!(keys_of("").len(), 9, "a new table: add it above");
    names.extend(keys_of("[[open]]"));
    names.extend(keys_of("[[icon]]"));
    names.extend(admitted(Theme::parse("zz = \"#000000\"", Path::new("t")).1));
    names.extend("cCfFdDamui%".chars().map(|c| format!("%{c}")));
    names.extend("phtre".chars().map(|c| format!(":{c}")));
    let usage = Lang::En.catalog().get("usage");
    let options = usage.split_whitespace().filter(|w| w.starts_with('-'));
    let options: Vec<String> = options.map(|w| w.trim_end_matches(',').into()).collect();
    assert!(options.contains(&"--cwd-file".to_string()));
    names.extend(options);
    names.push("--write".into());
    for sort in ["name", "iname", "ext", "size", "mtime", "original"] {
        assert!(ferruxe::fs::SortKey::from_id(sort).is_some());
        names.push(sort.into());
    }
    for lang in LANGS {
        let all: BTreeSet<String> = pages(lang).values().flat_map(|t| code_spans(t)).collect();
        let missing: Vec<_> = names.iter().filter(|n| !all.contains(*n)).collect();
        assert!(missing.is_empty(), "{lang}: {missing:?}");
    }
}

/// The levels of the titles, and how many tables, blocks and items follow each.
fn sections(text: &str) -> Vec<(usize, [usize; 3])> {
    let mut out: Vec<(usize, [usize; 3])> = Vec::new();
    let mut block = false;
    for line in text.lines() {
        if line.starts_with("```") {
            block = !block;
            if block {
                out.last_mut().unwrap().1[0] += 1;
            }
        } else if block {
        } else if line.starts_with('#') {
            out.push((line.bytes().take_while(|b| *b == b'#').count(), [0; 3]));
        } else if line.starts_with('|') {
            out.last_mut().unwrap().1[1] += 1;
        } else if line.starts_with("- ") {
            out.last_mut().unwrap().1[2] += 1;
        }
    }
    out
}

#[test]
fn m02_the_manuals_have_the_same_pages_and_sections() {
    let (es, en) = (pages("es"), pages("en"));
    assert_eq!(es.keys().collect::<Vec<_>>(), en.keys().collect::<Vec<_>>());
    for (name, text) in &es {
        assert_eq!(sections(text), sections(&en[name]), "{name}");
    }
}

/// As GitHub makes them.
fn anchor(title: &str) -> String {
    title
        .trim_start_matches('#')
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

#[test]
fn m02_links_lead_somewhere() {
    let mut files: Vec<PathBuf> = READMES.iter().map(PathBuf::from).collect();
    for lang in LANGS {
        let dir = Path::new("docs/manual").join(lang);
        files.extend(pages(lang).keys().map(|name| dir.join(name)));
    }
    let link = regex::Regex::new(r"\]\(([^)\s]+)\)").unwrap();
    let mut reached = BTreeSet::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        for found in link.captures_iter(&text) {
            let target = &found[1];
            if target.starts_with("https://") {
                continue;
            }
            let (path, part) = target.split_once('#').unwrap_or((target, ""));
            let path = match path {
                "" => file.clone(),
                _ => file.parent().unwrap().join(path),
            };
            let there = fs::canonicalize(&path);
            assert!(there.is_ok(), "{}: {target}", file.display());
            if !part.is_empty() {
                let text = fs::read_to_string(&path).unwrap();
                let mut titles = text.lines().filter(|l| l.starts_with('#'));
                assert!(
                    titles.any(|t| anchor(t) == part),
                    "{}: {target}",
                    file.display()
                );
            }
            if fs::canonicalize(file).ok() != there.as_ref().ok().cloned() {
                reached.insert(there.unwrap());
            }
        }
    }
    for file in files {
        let whole = fs::canonicalize(&file).unwrap();
        assert!(
            reached.contains(&whole),
            "nothing leads to {}",
            file.display()
        );
    }
}

#[test]
fn m03_the_examples_of_configuration_load() {
    let mut texts: Vec<(String, String)> = Vec::new();
    for lang in LANGS {
        texts.extend(
            pages(lang)
                .into_iter()
                .map(|(n, t)| (format!("{lang}/{n}"), t)),
        );
    }
    texts.extend(READMES.map(|f| (f.to_string(), fs::read_to_string(f).unwrap())));
    let block = regex::Regex::new(r"(?ms)^```toml\n(.*?)^```").unwrap();
    let mut seen = 0;
    for (name, text) in &texts {
        for found in block.captures_iter(text) {
            seen += 1;
            let example = &found[1];
            let wrong = if example.contains("# themes/") {
                Theme::parse(example, Path::new("t")).1
            } else {
                config::parse(example, Path::new("c"), Path::new("/h")).1
            };
            assert!(wrong.is_empty(), "{name}: {wrong:?}\n{example}");
        }
    }
    assert!(seen >= 20, "{seen}");
}

/// Licenses that let their code be part of a program under MIT.
const COMPATIBLE: [&str; 15] = [
    "MIT",
    "MIT-0",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "BSL-1.0",
    "bzip2-1.0.6",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "CC0-1.0",
    // Only asks for the source of its own files, which are not changed.
    "MPL-2.0",
    "WTFPL",
];

#[test]
fn m05_the_licenses_of_the_dependencies_are_compatible() {
    let license = |line: &str| {
        let line = line.replace(['(', ')'], "").replace('/', " OR ");
        let mut choices = line.split(" OR ");
        choices.any(|c| c.split(" AND ").all(|l| COMPATIBLE.contains(&l.trim())))
    };
    assert!(license("GPL-3.0 OR MIT") && !license("MIT AND GPL-3.0"));
    let out = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--locked", "-e", "normal,build"])
        .args(["--prefix", "none", "--format", "{p}|{l}"])
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let crates: BTreeSet<&str> = text.lines().map(|l| l.trim_end_matches(" (*)")).collect();
    assert!(crates.len() > 100, "{}", crates.len());
    let wrong: Vec<_> = crates
        .into_iter()
        .filter(|line| !license(line.rsplit_once('|').unwrap().1))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    // The syntaxes to color texts bring their own.
    let syntaxes = two_face::acknowledgement::listing();
    for one in syntaxes.for_syntaxes() {
        assert!(!one.text.contains("GNU GENERAL"), "{:?}", one.rel_path);
    }
}

/// What the manual says that some lines do.
#[test]
fn the_examples_of_the_command_line_do_what_the_manual_says() {
    let names = |h: &Harness| h.names("d").len();
    let mut h = Harness::twenty();
    h.keys(":3,7delete<cr>");
    assert_eq!((names(&h), h.register('"').len()), (15, 5));
    h.keys("u5G:.,+2delete<cr>");
    assert_eq!(h.register('"'), ["f05", "f06", "f07"]);
    h.keys("u3Gma6G:'a,.select<cr>dd");
    assert_eq!(h.register('"'), ["f03", "f04", "f05", "f06"]);
    h.keys("u:12<cr>");
    assert_eq!(h.cursor(), "f12");
    h.keys(":sort<space>-name<cr>gg");
    assert_eq!(h.cursor(), "f20");
    // Out of the trash, as the page about it explains.
    h.keys(":sort<space>name<cr>gg2dd:trash<cr>yy:cd<space>~/d<cr>P");
    assert_eq!(names(&h), 19, "{}", h.notice());
    h.keys("gg:select<space>1<cr><esc>dd");
    assert_eq!(h.register('"').len(), 1, "escape takes the marks away");

    let context = Context {
        dir: "/x".into(),
        current: Some("photos/a.tar.gz".into()),
        selection: vec!["a".into()],
        args: "p.tar.gz".into(),
        args_are_data: false,
        ..Context::default()
    };
    let is = |text: &str| words(text, &context).unwrap()[0].clone();
    assert_eq!(is("%c:p"), "/x/photos/a.tar.gz");
    assert_eq!(is("%c:h"), "photos");
    assert_eq!(is("%c:t"), "a.tar.gz");
    assert_eq!(is("%c:r"), "photos/a.tar");
    assert_eq!(is("%c:e"), "gz");
    for good in [
        "tar -cf %c:t.tar %f",
        "tar -caf %a %f",
        "sh \"$x\" %c",
        "glow -s dark %c",
    ] {
        assert!(shell(good, &context).is_ok(), "{good}");
    }
    assert!(shell("sh $x %c", &context).is_err());
}
