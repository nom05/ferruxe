//! Security of the command line macros: a file name is only ever a name.
//! The traps would only create a file called `pwned` in a temporary directory.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use ferruxe::input::macros::{Context, Expanded, Output, shell, words};
use proptest::prelude::*;
use tempfile::TempDir;

fn traps() -> Vec<OsString> {
    [
        &b"; touch pwned"[..],
        b"$(touch pwned)",
        b"`touch pwned`",
        b"'; touch pwned; '",
        b"\"; touch pwned; \"",
        b"a\ntouch pwned\n",
        b"-rf",
        b"--help",
        b"a  b *",
        b"$HOME ${x} %f",
        b"a[$(touch pwned)]",
        b"\\'$(touch pwned)\\",
        b"\xff\xfe|touch pwned",
        b"#& touch pwned <(touch pwned) >x",
    ]
    .iter()
    .map(|n| OsStr::from_bytes(n).to_os_string())
    .collect()
}

/// Shells that do not read what a template pipes into them. A user who writes
/// `echo %f | $SHELL` asks for the names to be run; no quoting prevents it,
/// so it is outside what these tests can promise.
fn fixtures() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bin")
}

struct Place {
    tmp: TempDir,
    dir: PathBuf,
    context: Context,
}

fn place() -> Place {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("dir $(touch pwned)");
    fs::create_dir(&dir).unwrap();
    for name in traps() {
        fs::write(dir.join(&name), "x\n").unwrap();
    }
    let context = Context {
        dir: dir.clone(),
        other_dir: tmp.path().join("other"),
        current: Some(traps()[1].clone()),
        selection: traps(),
        other_current: Some("o ; touch pwned".into()),
        other_selection: vec!["o ; touch pwned".into()],
        args: String::new(),
        args_are_data: false,
    };
    Place { tmp, dir, context }
}

impl Place {
    fn run(&self, template: &str) -> Vec<u8> {
        let expanded = shell(template, &self.context).unwrap();
        let out = self.command(&expanded).output().unwrap();
        assert!(
            out.status.success(),
            "{template}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!self.has_pwned(self.tmp.path()), "{template} ran a name");
        out.stdout
    }

    fn command(&self, expanded: &Expanded) -> Command {
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(&expanded.script)
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", fixtures()))
            .env("SHELL", format!("{}/sh", fixtures()))
            .env("HOME", self.tmp.path())
            .envs(expanded.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&self.dir);
        command
    }

    fn has_pwned(&self, dir: &Path) -> bool {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name() == "pwned" || (e.path().is_dir() && self.has_pwned(&e.path())))
    }

    fn refused(&self, template: &str) {
        assert!(shell(template, &self.context).is_err(), "{template}");
    }
}

/// What `printf '%s\0'` must print for the whole selection.
fn listed(names: &[OsString]) -> Vec<u8> {
    let mut out = Vec::new();
    for name in names {
        if name.as_bytes().starts_with(b"-") {
            out.extend(b"./");
        }
        out.extend(name.as_bytes());
        out.push(0);
    }
    out
}

#[test]
fn every_name_stays_one_argument() {
    let p = place();
    let expected = listed(&traps());
    for template in [
        "printf '%%s\\0' %f",
        "printf '%%s\\0' %f | cat",
        "echo \"$(printf '%%s\\0' %f | wc -c)\" >/dev/null; printf '%%s\\0' %f",
        "sh -c 'printf \"%%s\\0\" %f'",
        "bash -c 'printf \"%%s\\0\" %f && true'",
        "sh -c \"printf '%%s\\0' %f\"",
    ] {
        assert_eq!(p.run(template), expected, "{template}");
    }
}

#[test]
fn quoted_macros_are_still_safe() {
    let p = place();
    let name = traps()[1].clone();
    for (template, around) in [
        ("printf %%s '%c'", ("", "")),
        ("printf %%s \"%c\"", ("", "")),
        ("printf %%s \"[%c]\"", ("[", "]")),
        ("printf %%s '<%c>'", ("<", ">")),
        ("printf %%s \"$(printf %%s %c)\"", ("", "")),
        ("x=%c; printf %%s \"$x\"", ("", "")),
    ] {
        let mut expected = around.0.as_bytes().to_vec();
        expected.extend(name.as_bytes());
        expected.extend(around.1.as_bytes());
        assert_eq!(p.run(template), expected, "{template}");
    }
}

#[test]
fn places_that_evaluate_text_are_refused() {
    let p = place();
    for template in [
        "eval echo %f",
        "echo $((%c))",
        "echo `echo %c`",
        "cat <<E\n%c\nE",
        "true # %c",
        "python3 -c 'print(\"%c\")'",
        "sh -c %c",
        "echo ${x:-%c}",
        "echo $'%c'",
        "sh -c x=%f",
        "sh -c $%c\"\"",
        "sh -c -x %f",
        "sh -o errexit -c %f",
        "bash -ec true%c",
        "$SHELL -c 'true' ; $SHELL -c %c",
        "ssh host ls %f",
        "watch ls %f",
        "trap 'echo %c' EXIT",
        "vim -c 'e %c'",
        "\\\nsh -c %c",
        "echo \"$\\\n(sh -c %c)\"",
        "${esac}sh -c %c",
    ] {
        p.refused(template);
    }
}

/// After `-c` the program is only known to be there when it is quoted: what
/// looks like it may expand to nothing, or be where a redirection goes.
#[test]
fn a_name_cannot_slide_into_the_place_of_the_program() {
    let p = place();
    for template in [
        "sh -c $x %c",
        "sh -c $case %c",
        "sh -c $()%c",
        "sh -c $(true) %c",
        "sh -c <$SHELL x=$%f",
        "sh -c </dev/null %c",
        "sh -c >&2 %c",
        "sh -c 2>&1 %c",
        "sh -c &>/dev/null %c",
        "sh -c -o 'errexit' %c",
        "sh -c '-x' %c",
        "sh -c $(echo %c)",
        "bash -c \"x\"$(echo %c)",
        "sh -c ls %f",
        "echo %f | sh 2>/dev/null",
    ] {
        p.refused(template);
    }
    for template in [
        "sh -c 'echo \"$1\"' sh %f",
        "bash -c -x 'echo \"$@\"' sh %f",
        "sh -c \"echo\" sh %c",
        "sh -c 'cat' <%c",
        "python3 -c 'pass' %f",
        "perl -e'1' %f",
        "find . -exec sh -c 'echo' sh {} + ; echo %c",
        "echo $(basename %c) 2>&1",
    ] {
        assert!(shell(template, &p.context).is_ok(), "{template}");
    }
}

#[test]
fn names_are_not_piped_into_a_shell() {
    let p = place();
    for template in [
        "echo %f | sh",
        "echo %f | $SHELL",
        "echo %f | \"$SHELL\" ; true",
        "ls %f | bash -s x",
        "printf %%s %c |\n python3",
        "echo %f | env X=1 /bin/sh -e",
        "(echo %f) | sh -",
        "sh -c 'echo %f | sh'",
    ] {
        p.refused(template);
    }
    for template in [
        "echo %f | sh -c 'cat'",
        "echo %f | python3 -c 'pass'",
        "echo %f | python3 script.py",
        "echo %f | grep sh",
        "echo %f | $PAGER",
        "echo %f || sh",
        "echo %f | cat; sh",
    ] {
        assert!(shell(template, &p.context).is_ok(), "{template}");
    }
}

#[test]
fn directories_the_other_pane_and_modifiers() {
    let mut p = place();
    p.context.current = Some("foto.tar.gz".into());
    fs::create_dir(&p.context.other_dir).unwrap();
    let dir = p.dir.as_os_str().as_bytes().to_vec();
    assert_eq!(p.run("printf %%s %d"), dir);
    let mut full = dir.clone();
    full.extend(b"/foto.tar.gz");
    assert_eq!(p.run("printf %%s %c:p"), full);
    assert_eq!(p.run("printf %%s %c:p:h"), dir);
    assert_eq!(p.run("printf %%s %c:r"), b"foto.tar");
    assert_eq!(p.run("printf %%s %c:r:r"), b"foto");
    assert_eq!(p.run("printf %%s %c:e"), b"gz");
    assert_eq!(p.run("printf %%s %c:t"), b"foto.tar.gz");
    assert_eq!(p.run("printf %%s %c.zip"), b"foto.tar.gz.zip");
    let other = p.context.other_dir.join("o ; touch pwned");
    assert_eq!(p.run("printf %%s %C"), other.as_os_str().as_bytes());
    assert_eq!(p.run("printf %%s %F"), other.as_os_str().as_bytes());
    assert_eq!(p.run("printf %%s 100%%"), b"100%");
}

#[test]
fn flags_and_arguments() {
    let mut p = place();
    p.context.args = "-x 'a b'".into();
    assert_eq!(p.run("printf '%%s|' %a"), b"-x|a b|");
    for (template, output) in [
        ("ls", Output::Show),
        ("ls %m", Output::Menu),
        ("ls %u", Output::Files),
        ("ls %i", Output::Ignore),
    ] {
        assert_eq!(shell(template, &p.context).unwrap().output, output);
    }
    assert!(shell("ls %Z", &p.context).is_err());
}

#[test]
fn words_of_our_own_commands_need_no_quoting() {
    let p = place();
    let text = |s: &str| words(s, &p.context);
    assert_eq!(text("%f").unwrap().len(), traps().len());
    assert_eq!(text("%d").unwrap(), [p.dir.clone().into_os_string()]);
    let mut zip = traps()[1].clone().into_vec();
    zip.extend(b".zip");
    assert_eq!(text("%c.zip").unwrap(), [OsString::from_vec(zip)]);
    assert_eq!(text("plain%%").unwrap(), [OsString::from("plain%")]);
    assert!(text("x%f").is_err(), "several files in one word");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4000, failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever the quoting around a macro, if the command is accepted no name
    /// is run. The vocabulary cannot write anything dangerous by itself.
    #[test]
    fn no_template_runs_a_name(parts in proptest::collection::vec(fragment(), 1..12), empty in any::<bool>()) {
        let template = parts.concat();
        let mut place = place();
        if empty {
            place.context.other_selection.clear();
        }
        if let Ok(expanded) = shell(&template, &place.context) {
            let _ = place.command(&expanded).output().unwrap();
            prop_assert!(!place.has_pwned(place.tmp.path()), "{template:?}");
        }
    }
}

/// The traps as if typed after a command, each one quoted.
fn typed_traps() -> String {
    let quoted = |t: &OsString| Some(format!("'{}'", t.to_str()?.replace('\'', "'\\''")));
    let words: Vec<String> = traps().iter().filter_map(quoted).collect();
    words.join(" ")
}

#[test]
fn s05_typed_words_keep_the_guarantees_of_names() {
    let mut p = place();
    p.context.args = typed_traps();
    p.context.args_are_data = true;
    let expected: Vec<u8> = traps()
        .iter()
        .filter(|t| t.to_str().is_some())
        .flat_map(|t| {
            let dash: &[u8] = if t.as_bytes().starts_with(b"-") {
                b"./"
            } else {
                b""
            };
            [dash, t.as_bytes(), b"\0"].concat()
        })
        .collect();
    for template in [
        "printf '%%s\\0' %a",
        "printf '%%s\\0' \"%a\"",
        "printf '%%s\\0' '%a'",
        "sh -c 'printf \"%%s\\0\" %a'",
    ] {
        assert_eq!(p.run(template), expected, "{template}");
    }
}

fn fragment() -> impl Strategy<Value = &'static str> {
    proptest::sample::select(vec![
        "echo ",
        "printf ",
        "x=",
        " ",
        " ",
        "%f",
        "%f",
        "%c",
        "%c",
        "%d",
        "%F",
        "%c:t",
        "%c:e",
        "%a",
        "{-c,-x} ",
        "-c",
        "-O ",
        "-eo ",
        "${x}",
        "'",
        "'",
        "\"",
        "\"",
        "$(",
        ")",
        "(",
        "sh -c ",
        "bash -c ",
        "-c ",
        "-o ",
        "$SHELL ",
        "./",
        "-x ",
        " ; ",
        " | ",
        " && ",
        "\n",
        "#",
        "\\",
        "$",
        "{",
        "}",
        "[",
        "]",
        "`",
        "=",
        "case ",
        " in ",
        "esac",
        "<",
        "test -n ",
        "$x",
        // Never a bare `>`: it could overwrite the shells above.
        ">/dev/null ",
        "&",
        "2>&1 ",
        "/dev/null ",
        "''",
        "echo;",
    ])
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4000, failure_persistence: None, ..ProptestConfig::default() })]

    /// The same with what was typed, which may also end up where `%a` is.
    #[test]
    fn no_template_runs_a_typed_word(
        parts in proptest::collection::vec(prop_oneof![3 => fragment(), 1 => Just("%a")], 1..12),
    ) {
        let template = parts.concat();
        let mut place = place();
        place.context.args = typed_traps();
        place.context.args_are_data = true;
        if let Ok(expanded) = shell(&template, &place.context) {
            let _ = place.command(&expanded).output().unwrap();
            prop_assert!(!place.has_pwned(place.tmp.path()), "{template:?}");
        }
    }
}

/// What is empty when the shell runs leaves the rest of the word alone: a
/// flag or a program that the template only seems not to have.
#[test]
fn what_expands_to_nothing_hides_neither_flags_nor_programs() {
    let mut p = place();
    p.context.other_selection.clear();
    let templates = [
        "$SHELL $x-c %c",
        "sh ${x}-c %c",
        "sh \"$x\"-c %c",
        "sh $(true)-c %c",
        "sh %F-c %c",
        "sh '%F-c' %c",
        "sh \"%F\"-c %c",
        "sh %c:e-c %c",
        "sh '%c:e'-c %c",
        "sh %a-c %c",
        "sh -%c:e\"\"c %c",
        "sh -%c %f",
        "sh -$x\"\"c %c",
        "sh -c \"$x\"-x %c",
        "sh -c $x-o 'errexit' %c",
        "sh -c -eo 'errexit' %c",
        "bash -c -O 'extglob' %c",
        "${x}ssh host %c",
        "\"$x\"ssh host %c",
        "%F\"\"ssh host %c",
        "${x}perl -e %c",
        "sh {-c,-x} %c",
        "\\%Fsh -c %c",
        "$(echo sh -c) %c",
        "$(echo sh -c)\"\" %c",
        "$(echo ''sh -c )case %c",
        "nohup $(echo sh -c) %c",
        "$x $(echo sh -c) %c",
        "sh $(echo -c) %c",
        "sh $x %c",
        "sh $(echo -)c %c",
        "echo %f | s$(echo h)",
        "echo %f | sh $x",
        "echo %f | sh $x-s y",
        "echo %f | $x sh",
        "echo %f | ${x}sh",
    ];
    let open: Vec<_> = templates
        .into_iter()
        .filter(|t| shell(t, &p.context).is_ok())
        .collect();
    assert!(open.is_empty(), "accepted: {open:#?}");
    for template in [
        "$EDITOR %f",
        "$PAGER %c",
        "\"$HOME/bin/x\" %f",
        "cat $x %f",
        "tar -cf %c:r.tar %f",
        "tar -c$x %f",
        "find . -name x -exec cp {} %d \\;",
        "{ cat %f; }",
        "cat x | python3 %c",
        "echo %f | sh \"$x\"",
        "sh -c 'cat \"$@\"' sh $x %f",
        "sh script.sh $x %f",
        "sh \"$script\" %f",
        "$EDITOR $x %f",
        "\"$(command -v cat)\" %f",
        "cat $(echo a) %f",
        "cat \"$(echo a)/%c\"",
        "echo \\%c \"\\%c\"",
        "echo 100%% %f",
        "echo $? $1 $$ %f",
        "echo %a %f",
    ] {
        let done = shell(template, &p.context);
        assert!(done.is_ok(), "{template}: {done:?}");
    }
}

/// A backslash before a macro neither frees its name nor loses it.
#[test]
fn a_backslash_does_not_break_the_quotes() {
    let mut p = place();
    p.context.current = Some("a  b".into());
    let out = p.run("printf '%%s|' \\%c \"\\%c\" \\%%");
    assert_eq!(String::from_utf8(out).unwrap(), "a  b|\\a  b|%|");
}
