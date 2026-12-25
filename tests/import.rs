//! `import-vifmrc` against the reference vifmrc.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use ferruxe::config::{self, Config, Number, View};
use ferruxe::i18n::{Lang, Text};
use ferruxe::import::{Import, Kind, translate};
use ferruxe::input::{BindingKind, keys_to_string};

const REFERENCE: &str = include_str!("../docs/reference/vifmrc");

/// A Wayland session with `wl-copy`, and a few programs of the references.
fn import(text: &str) -> Import {
    translate(
        text,
        &|name| match name {
            "WAYLAND_DISPLAY" => Some("wayland-1".into()),
            "DISPLAY" => Some(":1".into()),
            "TERMINAL" => Some("ghostty".into()),
            _ => None,
        },
        &|program| ["wl-copy", "zathura", "lvim", "xterm"].contains(&program),
    )
}

fn loaded(import: &Import) -> Config {
    let (config, diagnostics) = config::parse(
        &import.toml,
        Path::new("config.toml"),
        Path::new("/home/nom05"),
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}\n{}", import.toml);
    config
}

fn noted(import: &Import, kind: Kind, text: &str) -> Vec<String> {
    import
        .notes
        .iter()
        .filter(|n| n.kind == kind && n.text.contains(text))
        .map(|n| Lang::Es.catalog().text(&n.reason))
        .collect()
}

/// The line of the reference that begins so.
fn line_of(start: &str) -> usize {
    1 + REFERENCE
        .lines()
        .position(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("{start}"))
}

#[test]
fn i01_every_mark_is_imported() {
    let config = loaded(&import(REFERENCE));
    let names: String = config.marks.keys().collect();
    assert_eq!(names, "DRbdhmprtw");
    assert_eq!(config.marks[&'b'], Path::new("/home/nom05/bin/"));
    assert_eq!(config.marks[&'m'], Path::new("/run/media/nom05/"));
}

#[test]
fn i02_each_user_command_is_imported_or_reported() {
    let import = import(REFERENCE);
    let config = loaded(&import);
    let command = |name: &str| config.commands.get(name).map(String::as_str);
    assert_eq!(command("df"), Some("dysk -a -c label+ %m 2> /dev/null"));
    assert_eq!(command("diff"), Some("vim -d %f %F"));
    assert_eq!(command("zip"), Some("zip -r %c.zip %f"));
    assert_eq!(command("run"), Some("!! ./%f"));
    assert_eq!(command("make"), Some("!!make %a"));
    assert_eq!(command("mkcd"), Some(":mkdir %a | cd %a"));
    assert_eq!(command("vgrep"), Some("vim \"+grep %a\""));
    assert_eq!(command("link"), Some("ln -s %d/%f %D"));
    assert!(command("reload").is_none() && command("FZFfind").is_none());
    assert!(!noted(&import, Kind::Missing, "reload").is_empty());
    assert!(!noted(&import, Kind::Factory, "FZFfind").is_empty());
    // Of two definitions the last one stays, and the other is reported.
    let twice = self::import("command a ls\ncommand! a df\n");
    assert_eq!(loaded(&twice).commands["a"], "df");
    assert!(!noted(&twice, Kind::Missing, "command a ls").is_empty());
}

#[test]
fn i03_fzffind_and_the_slash_are_the_finder_of_ferruxe() {
    let import = import(REFERENCE);
    let config = loaded(&import);
    assert!(noted(&import, Kind::Factory, "FZFfind :")[0].contains("buscador"));
    assert!(!noted(&import, Kind::Factory, "nnoremap / :FZFfind").is_empty());
    let slash = config
        .normal
        .iter()
        .find(|(keys, _)| keys_to_string(keys) == "/")
        .unwrap();
    assert_eq!(slash.1.description, Text::new("key-fuzzy"));
}

#[test]
fn i04_bindings_like_the_factory_ones_are_not_repeated() {
    let import = import(REFERENCE);
    loaded(&import);
    for start in [
        "nnoremap T ",
        "nnoremap H ",
        "nnoremap L ",
        "nnoremap Q ",
        "nnoremap M ",
        "nnoremap ,M ",
        "nnoremap ,o ",
        "nnoremap - ",
        "nnoremap _ ",
        "nnoremap I ",
        "nnoremap A ",
        "nnoremap cc ",
        "nnoremap s ",
        "nnoremap S ",
        "nnoremap w ",
        "vnoremap w ",
        "nnoremap gb ",
        "nnoremap <c-u> ",
    ] {
        let line = line_of(start);
        let found = import.notes.iter().find(|n| n.line == line);
        assert_eq!(
            found.map(|n| n.kind),
            Some(Kind::Factory),
            "{start}: {found:?}"
        );
    }
    assert!(!import.toml.contains("[keys."), "{}", import.toml);
}

#[test]
fn s09_the_shell_is_never_enabled_and_the_report_says_how() {
    let reference = import(REFERENCE);
    assert!(!loaded(&reference).shell);
    assert!(!reference.toml.contains("shell ="), "{}", reference.toml);
    let line = line_of("nnoremap s ");
    let why: Vec<String> = reference
        .notes
        .iter()
        .filter(|n| n.line == line && n.kind == Kind::Changed)
        .map(|n| Lang::Es.catalog().text(&n.reason))
        .collect();
    assert!(why[0].contains("shell = true"), "{why:?}");
    // A terminal, or a key that opens one, is a shell too.
    for binding in [
        "nnoremap ,z :!$TERMINAL &<cr>",
        "nnoremap ,z s",
        "nnoremap ,z :shell<cr>",
        "vnoremap ,z :shell<cr>",
    ] {
        let found = import(&format!("{binding}\n"));
        let why = noted(&found, Kind::Changed, ",z");
        assert!(
            why.iter().any(|w| w.contains("shell = true")),
            "{binding}: {why:?}"
        );
    }
    // Nothing to say without one.
    let none = import("nnoremap ,z :sort<cr>\nnnoremap ,y :!ls<cr>\n");
    assert!(noted(&none, Kind::Changed, "nnoremap").is_empty());
}

#[test]
fn other_bindings_are_translated_and_impossible_ones_reported() {
    let import = import(
        "nnoremap ,x :tabnew<cr>:view!<cr>\n\
         nnoremap ,y :!echo -n %c:p | wl-copy %i<cr>\n\
         nnoremap ,z :sync %c | focus other<cr>\n\
         nnoremap ,k 3j\n\
         nnoremap ,q :histnext<cr>\n\
         nnoremap ,r :compare<cr>\n\
         nnoremap <left> <nop>\n\
         vnoremap ,d :delete<cr>\n",
    );
    let config = loaded(&import);
    let kind = |visual: bool, lhs: &str| {
        let map = if visual {
            &config.visual
        } else {
            &config.normal
        };
        map.iter()
            .find(|(keys, _)| keys_to_string(keys) == lhs)
            .map(|(_, b)| b.kind.clone())
    };
    assert_eq!(
        kind(false, ",x"),
        Some(BindingKind::Keys(ferruxe::input::parse_keys("T").unwrap()))
    );
    assert!(matches!(kind(false, ",y"), Some(BindingKind::Keys(k)) if keys_to_string(&k) == "yf"));
    assert_eq!(
        kind(false, ",z"),
        Some(BindingKind::Ex("sync %c | focus other".into()))
    );
    assert!(kind(false, ",k").is_some());
    assert!(kind(false, "<left>").is_none());
    assert_eq!(kind(true, ",d"), Some(BindingKind::Ex("delete".into())));
    assert!(!noted(&import, Kind::Missing, "histnext").is_empty());
    assert_eq!(kind(false, ",r"), Some(BindingKind::Ex("compare".into())));
}

#[test]
fn i05_associations_stay_whether_or_not_the_program_is_there() {
    let import = import(REFERENCE);
    let config = loaded(&import);
    let runs: Vec<&str> = config.open.iter().map(|r| r.run.as_str()).collect();
    for run in [
        "zathura %c %i",
        "apvlv %c",
        "xpdf %c",
        "gimp %f",
        "links %c",
    ] {
        assert!(runs.contains(&run), "{run}: {runs:?}");
    }
    let pdf = &config.open[0];
    assert_eq!(pdf.patterns, ["*.pdf", "application/pdf"]);
    let named = config.open.iter().find(|r| r.run == "gv %c %i").unwrap();
    assert_eq!(named.name.as_deref(), Some("View in gv"));
    let zen = config
        .open
        .iter()
        .find(|r| r.run == "zen-browser %f")
        .unwrap();
    assert!(zen.background);
    let viewers: Vec<&str> = config.preview.iter().map(|r| r.run.as_str()).collect();
    for run in [
        "pdftotext -nopgbrk %c -",
        "ffprobe -hide_banner -pretty %c 2>&1",
        "bash -c 'identify %f && img2txt %f'",
        "rpm -q --list %c 2> /dev/null",
        "eza --tree --icons=always --color=always --level=2 %c",
        "pygmentize -O style=monokai -f console256 -g %c",
    ] {
        assert!(viewers.contains(&run), "{run}: {viewers:?}");
    }
    assert!(!noted(&import, Kind::Missing, "FUSE_MOUNT|fuse-zip").is_empty());
    // What would hide the previews of ferruxe is pointed out.
    assert!(noted(&import, Kind::Changed, "fileviewer {*.bmp")[0].contains("imágenes"));
    assert!(noted(&import, Kind::Changed, "fileviewer *[^/]")[0].contains("tapa"));
}

#[test]
fn i06_the_result_loads_and_carries_the_settings() {
    let config = loaded(&import(REFERENCE));
    assert_eq!(config.editor.as_deref(), Some("lvim"));
    assert_eq!(config.number, Number::Relative);
    assert_eq!(config.view, View::Miller);
    assert_eq!(config.miller, [2, 6, 4]);
    assert_eq!(config.scrolloff, 4);
    assert_eq!(config.undo_levels, 100);
    assert!(config.trash);
    assert_eq!(config.time_format, "%Y/%m/%d %H:%M");
    assert_eq!(config.theme, "papercolor-dark");
    assert_eq!(config.dotfiles, None);
    let asked = |line: &str| loaded(&self::import(line)).dotfiles;
    assert_eq!(asked("set dotfiles\n"), Some(true));
    assert_eq!(asked("set nodotfiles\n"), Some(false));
    assert!(!config.icon_rules.is_empty());
}

#[test]
fn conditions_are_judged_without_running_anything() {
    let import = import(
        "if executable('lvim') && !has('win')\n mark a /a\nendif\n\
         if $DISPLAY == ''\n mark b /b\nelseif $TERMINAL != ''\n mark c /c\nelse\n mark d /d\nendif\n\
         if system('touch x') != 0\n mark e /e\nelse\n mark f /f\nendif\n\
         if executable('nada') && system('x')\n mark g /g\nendif\n\
         if has('win') || 1\n mark h /h\nendif\n",
    );
    let config = loaded(&import);
    assert_eq!(config.marks.keys().collect::<String>(), "ac");
    // Nothing is left out in silence.
    for mark in ["/b", "/d", "/e", "/f", "/g", "/h"] {
        assert!(!noted(&import, Kind::Missing, mark).is_empty(), "{mark}");
    }
    assert!(noted(&import, Kind::Missing, "system('touch x')")[0].contains("condición"));
}

#[test]
fn icon_rules_from_classify() {
    let import = import(REFERENCE);
    let config = loaded(&import);
    let pdf = config
        .icon_rules
        .iter()
        .find(|r| r.patterns.contains(&"*.pdf".into()));
    assert_eq!(pdf.map(|r| r.icon.as_str()), Some("\u{f1c1}"));
    let dirs = config
        .icon_rules
        .iter()
        .find(|r| r.class.as_deref() == Some("dir"));
    assert_eq!(dirs.map(|r| r.icon.as_str()), Some("\u{f07c}"));
    assert!(
        config
            .icon_rules
            .iter()
            .any(|r| r.patterns.contains(&".git/".into()))
    );
    assert!(!noted(&import, Kind::Missing, "copying|license").is_empty());
}

#[test]
fn i07_no_process_is_started() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let ran = tmp.path().join("ran");
    for name in [
        "sh", "bash", "find", "vim", "lvim", "fzf", "zathura", "wl-copy", "touch",
    ] {
        let program = bin.join(name);
        fs::write(
            &program,
            format!("#!/bin/sh\necho {name} >> {}\n", ran.display()),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let vifmrc = tmp.path().join("vifmrc");
    fs::write(
        &vifmrc,
        format!(
            "{REFERENCE}\nlet $X = system('touch {0}')\nif term('touch {0}') == ''\nendif\n!touch {0}\ncommand! now :!touch {0}\nnow\n",
            tmp.path().join("pwned").display()
        ),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ferruxe"))
        .arg("import-vifmrc")
        .arg(&vifmrc)
        .env_clear()
        .env("HOME", tmp.path())
        .env("LANG", "es_ES.UTF-8")
        .env("PATH", &bin)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !ran.exists(),
        "{}",
        fs::read_to_string(&ran).unwrap_or_default()
    );
    assert!(!tmp.path().join("pwned").exists());
    assert!(String::from_utf8_lossy(&out.stdout).contains("[marks]"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("línea "));
    assert!(
        !tmp.path().join(".config").exists(),
        "nothing written without --write"
    );
}

#[test]
fn writing_never_replaces_a_configuration_without_asking() {
    let tmp = tempfile::tempdir().unwrap();
    let vifmrc = tmp.path().join(".config/vifm/vifmrc");
    fs::create_dir_all(vifmrc.parent().unwrap()).unwrap();
    fs::write(&vifmrc, "mark a /a\n").unwrap();
    let config = tmp.path().join(".config/ferruxe/config.toml");
    let run = |answer: &str| {
        use std::io::Write;
        let mut child = Command::new(env!("CARGO_BIN_EXE_ferruxe"))
            .args(["import-vifmrc", "--write"])
            .env_clear()
            .env("HOME", tmp.path())
            .env("LANG", "es_ES.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(answer.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    assert!(run("").status.success());
    let written = fs::read_to_string(&config).unwrap();
    assert!(written.contains("\"/a\""), "{written}");
    fs::write(&config, "# mío\n").unwrap();
    for answer in ["", "n\n", "\n"] {
        run(answer);
        assert_eq!(
            fs::read_to_string(&config).unwrap(),
            "# mío\n",
            "{answer:?}"
        );
    }
    run("s\n");
    assert_eq!(fs::read_to_string(&config).unwrap(), written);
}
