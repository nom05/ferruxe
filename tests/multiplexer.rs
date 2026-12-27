//! Section 17: at the side and in a multiplexer, in the real program. The
//! multiplexers and nvim are scripts that leave what they get in a file.
//! The real ones are in `multiplexers_real.rs`.

mod common;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use common::session::Session;
use common::{Harness, write};
use ferruxe::core::{Effect, Message, Mode, Then};
use ferruxe::multiplexer::Spot;

/// Leaves its name and its words, and then does what the test wants: there may
/// be a script for each one.
const FAKE: &str = r#"#!/bin/sh
name=${0##*/}
{ printf '%s\0' "$name" "$@"; printf '\036\n'; } >> "$HOME/calls"
PATH=/usr/bin:/bin
[ ! -e "$HOME/$name.guion" ] || . "$HOME/$name.guion"
case "$name $1" in
    "tmux display-message") echo "$MY_TTY" ;;
esac
"#;

/// Says which terminal this is, as the multiplexers do.
const START: &str = r#"MY_TTY=$(/usr/bin/tty); export MY_TTY
[ "$TUIOS_PANE_TTY" != own ] || TUIOS_PANE_TTY=$MY_TTY
exec "$0" "$@""#;

const TUIOS: &[(&str, &str)] = &[("TUIOS_PANE_TTY", "own"), ("TUIOS_PANE_ID", "id-1")];
const ZELLIJ: &[(&str, &str)] = &[("ZELLIJ", "0"), ("ZELLIJ_PANE_ID", "3")];
const TMUX: &[(&str, &str)] = &[("TMUX", "/x,1,0"), ("TMUX_PANE", "%7")];
const NOBODY: &[(&str, &str)] = &[];
const SCREEN: &[(&str, &str)] = &[("STY", "12.x")];
const ALL: [&str; 3] = ["tuios", "zellij", "tmux"];

struct Program {
    s: Session,
}

impl Program {
    /// `programs` are those installed, besides what the system has.
    fn new(programs: &[&str], env: &[(&str, &str)], config: &str) -> Self {
        Self::with(programs, env, config, &[], |dir| {
            fs::write(dir.join("primero"), "").unwrap();
        })
    }

    fn with(
        programs: &[&str],
        env: &[(&str, &str)],
        config: &str,
        options: &[&str],
        fill: impl FnOnce(&Path),
    ) -> Self {
        let mut all = vec![
            // Nothing else: this machine has the real ones.
            ("PATH", "@/bin"),
            ("XDG_RUNTIME_DIR", "@/run"),
            ("SHELL", "/bin/sh"),
        ];
        all.extend(env);
        let exe = env!("CARGO_BIN_EXE_ferruxe");
        let mut args = vec!["-c", START, exe, "--config", "../conf/config.toml"];
        args.extend(options);
        let s = Session::with(Path::new("/bin/sh"), &args, &all, |dir| {
            let home = dir.parent().unwrap();
            for made in ["bin", "run", "conf"] {
                fs::create_dir(home.join(made)).unwrap();
            }
            for name in programs {
                let path = home.join("bin").join(name);
                fs::write(&path, FAKE).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            let path = std::env::var_os("PATH").unwrap();
            let mut setsid = std::env::split_paths(&path).map(|dir| dir.join("setsid"));
            let setsid = setsid.find(|file| file.exists()).unwrap();
            symlink(setsid, home.join("bin/setsid")).unwrap();
            let limit = home.to_str().unwrap();
            let config = config.replace("[behavior]\n", "");
            let config = format!("[behavior]\nconfine = \"{limit}\"\n{config}");
            fs::write(home.join("conf/config.toml"), config).unwrap();
            fill(dir);
        });
        // `fill` leaves a file with this name.
        s.shows("primero");
        Self { s }
    }

    fn home(&self, name: &str) -> PathBuf {
        self.s.home.join(name)
    }

    /// What a fake does besides telling.
    fn guion(&self, name: &str, script: &str) {
        fs::write(self.home(&format!("{name}.guion")), script).unwrap();
    }

    /// Every call, with the name first. Not the questions about the terminal.
    fn calls(&self) -> Vec<Vec<OsString>> {
        let all = fs::read(self.home("calls")).unwrap_or_default();
        let calls = all.split_inclusive(|b| *b == 0x1e);
        calls
            .filter_map(|call| {
                let words = call.strip_suffix(b"\0\x1e")?;
                let words = words.strip_prefix(b"\n").unwrap_or(words);
                let words = words.split(|b| *b == 0);
                Some(words.map(|w| OsString::from_vec(w.to_vec())).collect())
            })
            .filter(|call: &Vec<OsString>| call.get(1).is_none_or(|w| w != "display-message"))
            .collect()
    }

    fn wait_calls(&self, n: usize) -> Vec<Vec<OsString>> {
        self.s.wait_for("the calls", |_| self.calls().len() >= n);
        self.calls()
    }

    /// Sends keys and waits for what they show.
    fn says(&mut self, keys: &str, text: &str) {
        self.s.output.lock().unwrap().clear();
        self.s.keys(keys);
        self.s.shows(text);
    }

    /// Time for something that should not happen.
    fn calm(&self) {
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn text(words: &[OsString]) -> Vec<String> {
    let text = |w: &OsString| w.to_string_lossy().into_owned();
    words.iter().map(text).collect()
}

const SHELL_ON: &str = "[behavior]\nshell = true\n";

#[test]
fn x03_a_shell_at_the_side_or_in_a_tab() {
    for (env, beside, tab) in [
        (
            TUIOS,
            "tuios split-window right --cwd @ -- ",
            "tuios new-window sh --workspace new --cwd @ -- ",
        ),
        (
            ZELLIJ,
            "zellij run --direction right --close-on-exit --cwd @ -- ",
            "zellij action new-tab --name sh --close-on-exit --cwd @ -- ",
        ),
        (
            TMUX,
            "tmux split-window -h -t %7 -c @ ",
            "tmux new-window -n sh -c @ ",
        ),
    ] {
        let mut p = Program::new(&ALL, env, SHELL_ON);
        p.s.keys(",t");
        p.wait_calls(1);
        p.s.keys(",T");
        let calls = p.wait_calls(2);
        let dir = p.home("d");
        let path = p.home("bin");
        for (call, wanted) in calls.iter().zip([beside, tab]) {
            let wanted = wanted.replace('@', dir.to_str().unwrap());
            let run = format!("/usr/bin/env PATH={} /bin/sh", path.display());
            assert_eq!(text(call).join(" "), wanted + &run);
        }
        // ferruxe goes on.
        p.s.keys("ZQ");
        assert!(p.s.end().success());
    }
}

#[test]
fn x03_outside_and_in_screen_the_terminal_of_always() {
    // The variables of one that is further out are of no use.
    let far = [("TUIOS_PANE_TTY", "/dev/pts/none"), ("TUIOS_PANE_ID", "x")];
    for env in [NOBODY, SCREEN, &far] {
        let env = [env, &[("TERMINAL", "mio")]].concat();
        let mut p = Program::new(&["tuios", "zellij", "tmux", "mio"], &env, SHELL_ON);
        p.s.keys(",t");
        p.wait_calls(1);
        p.s.keys(",T");
        assert_eq!(p.wait_calls(2), [["mio"], ["mio"]]);
    }
    // One that is not the terminal of this ferruxe.
    let env = [TMUX, &[("TERMINAL", "mio")]].concat();
    let mut p = Program::new(&["tmux", "mio"], &env, SHELL_ON);
    p.guion("tmux", "MY_TTY=/dev/pts/none");
    p.s.keys(",t");
    assert_eq!(p.wait_calls(1), [["mio"]]);
}

#[test]
fn x08_shells_at_the_side_are_shells() {
    for keys in [",t", ",T"] {
        let mut p = Program::new(&ALL, TUIOS, "");
        p.says(keys, "shell = true");
        p.calm();
        assert!(p.calls().is_empty());
    }
}

#[test]
fn x03_the_multiplexer_says_why_not() {
    let mut p = Program::new(&ALL, TUIOS, SHELL_ON);
    p.guion(
        "tuios",
        "echo; printf 'no hay \\033[31msitio\\n' >&2; echo otra >&2; exit 3",
    );
    p.says(",t", "tuios no lo ha abierto: no hay");
    assert!(!p.s.output().contains("\x1b[31msitio"));
    p.guion("tuios", "exit 3");
    p.says(",T", "tuios no lo ha abierto: código 3");
}

#[test]
fn x20_nobody_is_asked_until_it_is_needed() {
    for env in [TUIOS, ZELLIJ, TMUX] {
        let mut p = Program::new(&ALL, env, SHELL_ON);
        p.s.keys("jkyy:pwd\r");
        p.calm();
        assert!(!p.home("calls").exists());
        p.s.keys("ZQ");
        assert!(p.s.end().success());
        assert!(!p.home("calls").exists());
    }
}

// --- `o` and `O` --------------------------------------------------------

/// What the editor was asked to open, and where.
fn beside(h: &mut Harness) -> Option<(Vec<String>, Spot)> {
    let found = h
        .others
        .iter()
        .position(|e| matches!(e, Effect::Beside { .. }))?;
    let Effect::Beside { paths, spot, .. } = h.others.remove(found) else {
        unreachable!()
    };
    let name = |p: &PathBuf| {
        p.strip_prefix(&h.home)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    Some((paths.iter().map(name).collect(), spot))
}

#[test]
fn x01_the_same_files_as_yy() {
    for keys in [
        "o",
        "3o",
        "50o",
        "5jo",
        "18G9o",
        "Vjo",
        "5jVkko",
        "tjjtggo",
        "tjjt4o",
        "2jt=f0<cr>o",
        ":sort<space>-name<cr>4o",
    ] {
        let mut h = Harness::twenty();
        h.keys(&(keys[..keys.len() - 1].to_owned() + if keys.contains('V') { "y" } else { "yy" }));
        let yanked = h.register('"');
        let mut h = Harness::twenty();
        h.keys(keys);
        let (names, spot) = beside(&mut h).unwrap();
        let yanked: Vec<_> = yanked.iter().map(|n| format!("d/{n}")).collect();
        assert_eq!((names, spot), (yanked, Spot::Beside), "{keys}");
        assert!(matches!(h.state.mode, Mode::Normal));
        assert!(h.register('"').is_empty(), "it is not a copy");
    }
    let mut h = Harness::twenty();
    h.keys("2O");
    let both = vec!["d/f01".to_string(), "d/f02".into()];
    assert_eq!(beside(&mut h), Some((both, Spot::Tab)));
}

fn mixed(config: &str) -> Harness {
    Harness::new((120, 40), config, |home| {
        let dir = home.join("d");
        write(&dir.join("a/dentro"), "");
        write(&dir.join("b/dentro"), "");
        write(&dir.join("x1"), "");
        write(&dir.join("x2"), "");
        symlink("a", dir.join("y-dir")).unwrap();
        symlink("x1", dir.join("y-file")).unwrap();
        symlink("nada", dir.join("y-roto")).unwrap();
        let fifo = Command::new("mkfifo").arg(dir.join("z")).status();
        assert!(fifo.unwrap().success());
        dir
    })
}

#[test]
fn x01_directories_are_left_out() {
    let mut h = mixed("");
    h.keys("20o");
    let (names, _) = beside(&mut h).unwrap();
    assert_eq!(
        names,
        ["d/x1", "d/x2", "d/y-file"],
        "nor what is not a file"
    );
    h.keys("gg2o");
    assert_eq!(beside(&mut h), None);
    assert!(h.notice().contains("directorios"), "{}", h.notice());
    h.keys("GO");
    assert_eq!(beside(&mut h), None);
    assert!(h.notice().contains("fichero normal"), "{}", h.notice());
    // In a list, the files that somebody chose are opened too.
    h.keys("gg/dentro<c-q>2o");
    let (names, _) = beside(&mut h).unwrap();
    assert_eq!(names, ["d/a/dentro", "d/b/dentro"]);
}

#[test]
fn x01_it_is_no_change_and_choosing_is_as_enter() {
    let mut h = Harness::twenty();
    h.keys("ddo");
    h.others.clear();
    h.keys(".");
    assert_eq!(h.names("d").len(), 18, "`.` repeats `dd`");
    assert_eq!(beside(&mut h), None);
    for keys in ["o", "3O"] {
        let mut h = Harness::twenty();
        h.state.choosing = true;
        h.keys(keys);
        let first = h.home.join("d/f01");
        assert_eq!(h.others, [Effect::Open(first)]);
    }
}

#[test]
fn x01_a_limit_is_a_limit() {
    let mut h = mixed("[behavior]\nconfine = \"@home@/d/a\"\n");
    symlink("../x1", h.home.join("d/a/fuera")).unwrap();
    h.changed(&h.home.join("d/a"));
    h.keys("Go");
    assert_eq!(beside(&mut h), None);
    assert!(h.notice().contains("confine"), "{}", h.notice());
}

#[test]
fn x01_inside_an_archive_a_copy_of_one() {
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("d/x1"), "");
        write(&home.join("d/x2"), "");
        let tar = Command::new("tar")
            .args(["-cf", "../a.tar", "x1", "x2"])
            .current_dir(home.join("d"))
            .status();
        assert!(tar.unwrap().success());
        fs::rename(home.join("a.tar"), home.join("d/a.tar")).unwrap();
        home.join("d")
    });
    h.keys("l2o");
    let inner = h.home.join("d/a.tar/x1");
    let then = Then::Beside(Spot::Beside);
    assert_eq!(h.others, [Effect::Extract { path: inner, then }]);
    h.others.clear();
    let copy = h.home.join("copia");
    let effects = h.state.message(Message::Extracted {
        copy: Ok(copy.clone()),
        then,
    });
    let wanted = Effect::Beside {
        paths: vec![copy],
        dir: h.home.join("d"),
        spot: Spot::Beside,
    };
    assert!(effects.contains(&wanted), "{effects:?}");
}

/// The words of what a pane runs, as whoever is in the pane gets them.
fn program_of(call: &[OsString]) -> Vec<OsString> {
    let start = call.iter().position(|w| w == "/usr/bin/env").unwrap();
    let words = call[start..].iter().map(|word| {
        let word = word.as_bytes();
        match word.strip_suffix(b"\\;").filter(|_| call[0] == "tmux") {
            Some(start) => OsString::from_vec([start, b";"].concat()),
            None => OsString::from_vec(word.to_vec()),
        }
    });
    words.collect()
}

/// What the editor gets, one argument after another.
fn edited(p: &Program, call: &[OsString]) -> Vec<Vec<u8>> {
    let words = program_of(call);
    let out = Command::new(&words[0])
        .args(&words[1..])
        .env("HOME", &p.s.home)
        .output()
        .unwrap();
    let out = out
        .stdout
        .strip_suffix(b"\0")
        .unwrap_or(&out.stdout)
        .to_vec();
    out.split(|b| *b == 0).map(<[u8]>::to_vec).collect()
}

/// An editor that is not nvim, with an option, that prints what it gets.
const OTHER: &str = "editor = \"'@/bin/mi editor' -x\"\n";

fn with_editor(env: &[(&str, &str)], config: &str, dir: &str, names: &'static [&[u8]]) -> Program {
    let options = [format!("../{dir}")];
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    Program::with(
        &["tuios", "zellij", "tmux", "nvim"],
        env,
        config,
        &options,
        |d| {
            let home = d.parent().unwrap();
            let place = home.join(dir);
            fs::create_dir_all(&place).unwrap();
            fs::write(place.join("!primero"), "").unwrap();
            for name in names {
                fs::write(place.join(OsStr::from_bytes(name)), "").unwrap();
            }
            let path = home.join("bin/mi editor");
            fs::write(&path, "#!/bin/sh\nprintf '%s\\0' \"$@\"\n").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            let config = home.join("conf/config.toml");
            let text = fs::read_to_string(&config).unwrap();
            fs::write(&config, text.replace('@', home.to_str().unwrap())).unwrap();
        },
    )
}

const HARD: &[&[u8]] = &[
    b"$x `y` %c",
    b"-rf",
    b"a b",
    b"b\xff\xfe",
    b"fin;",
    b"fin\\;",
    b"it's \"q\"",
    b"new\nline",
    b"#{x} #(y)",
];

#[test]
fn x02_names_arrive_whole() {
    for env in [TUIOS, ZELLIJ, TMUX] {
        for dir in ["d", "raro #{x} #(y);"] {
            let mut p = with_editor(env, OTHER, dir, HARD);
            p.s.keys("50o");
            p.wait_calls(1);
            p.s.keys("gg50O");
            let calls = p.wait_calls(2);
            assert_eq!(calls.len(), 2);
            for call in &calls {
                let got = edited(&p, call);
                assert_eq!(got[0], b"-x");
                let place = p.home(dir);
                let mut wanted: Vec<Vec<u8>> = fs::read_dir(&place)
                    .unwrap()
                    .map(|e| e.unwrap().path().into_os_string().into_vec())
                    .collect();
                let mut got = got[1..].to_vec();
                got.sort();
                wanted.sort();
                assert_eq!(got, wanted, "{env:?} {dir}");
            }
        }
    }
}

#[test]
fn x06_any_other_editor_has_a_pane_each_time() {
    let mut p = with_editor(TUIOS, OTHER, "d", &[]);
    for n in 1..=3 {
        p.s.keys("o");
        let calls = p.wait_calls(n);
        assert_eq!(calls.len(), n);
        assert_eq!(text(&calls[n - 1])[..3], ["tuios", "split-window", "right"]);
        let file = p.home("d/!primero");
        assert_eq!(
            edited(&p, &calls[n - 1]),
            [b"-x", file.as_os_str().as_bytes()]
        );
        p.calm();
    }
}

#[test]
fn x03_outside_the_editor_has_the_whole_screen() {
    for keys in ["o", "O"] {
        for env in [NOBODY, SCREEN] {
            let mut p = Program::new(&ALL, env, "");
            p.says(keys, "EDITANDO");
            let edited = fs::read_to_string(p.home("edited")).unwrap();
            assert_eq!(edited, p.home("d/primero").to_str().unwrap());
            p.says("\r", "primero");
            assert!(p.calls().is_empty());
        }
    }
}

#[test]
fn x08_files_open_with_shells_off() {
    let mut p = with_editor(TMUX, OTHER, "d", &[]);
    p.s.keys("oO");
    assert_eq!(p.wait_calls(2).len(), 2);
}

#[test]
fn x03_a_tuios_that_wants_the_number_of_the_workspace() {
    let mut p = with_editor(TUIOS, OTHER, "d", &[]);
    p.guion(
        "tuios",
        r#"case "$*" in
        *"--workspace new"*) echo 'invalid argument "new" for "--workspace" flag: x' >&2; exit 1 ;;
        list-workspaces*) echo '{"workspaces":[{"workspace":1,"window_count":2},{"workspace":2,"window_count":1},{"workspace":3,"window_count":0},{"workspace":4,"window_count":0}]}' ;;
        esac"#,
    );
    p.s.keys("O");
    let calls = p.wait_calls(3);
    assert_eq!(text(&calls[1]), ["tuios", "list-workspaces", "--json"]);
    assert_eq!(text(&calls[2])[3..5], ["--workspace", "3"]);
}

// --- The nvim at the side ----------------------------------------------

const NVIM: &str = "editor = \"nvim -u x\"\n";

/// A nvim that answers in its socket until it is told to go: Python is not
/// needed, the test itself listens.
fn listens(p: &Program) -> UnixListener {
    let socket = p.socket();
    let _ = fs::remove_file(&socket);
    UnixListener::bind(socket).unwrap()
}

impl Program {
    fn socket(&self) -> PathBuf {
        self.home(&format!("run/ferruxe/nvim-{}.sock", self.s.pid()))
    }

    fn of(&self, name: &str) -> Vec<Vec<String>> {
        let calls = self.calls().into_iter().filter(|c| c[0] == name);
        calls.map(|c| text(&c)).collect()
    }
}

#[test]
fn x04_the_second_goes_to_the_same_nvim() {
    for (env, variable, focus) in [
        (TUIOS, "$TUIOS_PANE_ID", vec!["focus-window id-9"]),
        (ZELLIJ, "$ZELLIJ_PANE_ID", vec!["action focus-pane-id id-9"]),
        (
            TMUX,
            "$TMUX_PANE",
            vec!["select-window -t id-9", "select-pane -t id-9"],
        ),
    ] {
        let mut p = with_editor(env, NVIM, "d", &[b"a b"]);
        let outer = ["tuios", "zellij", "tmux"]
            .into_iter()
            .find(|n| variable.to_lowercase().contains(n))
            .unwrap();
        p.guion(
            "nvim",
            "case \"$*\" in *--remote-expr*) printf id-9 ;; esac",
        );
        p.s.keys("o");
        p.wait_calls(1);
        // As soon as there is somebody there.
        let _nvim = listens(&p);
        let first = text(&program_of(&p.calls()[0]));
        let (script, args) = (&first[4], &first[6..]);
        assert_eq!(script, "exec nvim -u x \"$@\"");
        let file = p.home("d/!primero");
        let (socket, file) = (p.socket(), file.to_str().unwrap().to_owned());
        let socket = socket.to_str().unwrap().to_owned();
        assert_eq!(args, ["--listen", &socket, "--", &file]);
        let mode = fs::metadata(p.home("run/ferruxe"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);

        p.s.keys("2o");
        p.wait_calls(3 + focus.len());
        let other = p.home("d/a b");
        let start = ["nvim", "--headless", "--server", &socket];
        assert_eq!(
            p.of("nvim"),
            [
                [&start[..], &["--remote-expr", variable]].concat(),
                [&start[..], &["--remote", &file, other.to_str().unwrap()]].concat(),
            ]
        );
        let asked = p.of(outer);
        assert_eq!(asked.len(), 1 + focus.len());
        for (call, wanted) in asked[1..].iter().zip(focus) {
            assert_eq!(call[1..].join(" "), wanted);
        }
        // Another one in a tab is another one.
        p.s.keys("O");
        p.s.wait_for("the tab", |_| p.of(outer).len() > asked.len());
        assert!(
            !p.of(outer)
                .last()
                .unwrap()
                .contains(&"--listen".to_string())
        );
    }
}

#[test]
fn x04_if_it_has_been_closed_there_is_another() {
    let mut p = with_editor(TUIOS, NVIM, "d", &[]);
    p.s.keys("o");
    p.wait_calls(1);
    drop(listens(&p));
    assert!(p.socket().exists(), "as if it had been killed");
    p.s.wait_for("another", |p| {
        (&p.master).write_all(b"o").unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let calls = fs::read(p.home.join("calls")).unwrap();
        calls.windows(12).filter(|w| *w == b"split-window").count() >= 2
    });
    assert!(!p.socket().exists());
    assert!(p.of("nvim").is_empty());
}

#[test]
fn x04_two_in_a_row_are_for_one() {
    let mut p = with_editor(TUIOS, NVIM, "d", &[]);
    // It takes its time to start.
    p.s.keys("oo");
    p.wait_calls(1);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(p.calls().len(), 1, "the second waits for the first");
    let _nvim = listens(&p);
    p.s.wait_for("the second", |_| p.of("nvim").len() == 2);
    assert_eq!(p.of("tuios").len(), 1);
}

#[test]
fn x05_a_nvim_that_does_not_answer() {
    let mut p = with_editor(TUIOS, NVIM, "d", &[b"a b"]);
    p.guion("nvim", "exec sleep 30");
    fs::create_dir_all(p.home("run/ferruxe")).unwrap();
    let _nvim = listens(&p);
    let start = Instant::now();
    p.s.keys("o");
    p.s.wait_for("the question", |_| p.of("nvim").len() == 1);
    // The interface goes on.
    p.says("G", "a b");
    assert!(start.elapsed() < Duration::from_millis(1500));
    p.s.shows("nvim no contesta");
    let took = start.elapsed();
    assert!(
        took > Duration::from_millis(1900) && took < Duration::from_secs(4),
        "{took:?}"
    );
    assert!(p.socket().exists());
    assert!(p.of("tuios").is_empty(), "there is no other");
}

#[test]
fn x04_what_nvim_would_not_understand_goes_to_another() {
    let mut p = with_editor(TUIOS, NVIM, "d", &[b"a\nb"]);
    fs::create_dir_all(p.home("run/ferruxe")).unwrap();
    let _nvim = listens(&p);
    p.s.keys("Go");
    let calls = p.wait_calls(1);
    assert_eq!(calls[0][0], "tuios");
    assert!(!text(&calls[0]).contains(&"--listen".into()));
}

#[test]
fn x04_the_socket_goes_only_if_nobody_listens() {
    for alive in [true, false] {
        let mut p = with_editor(TUIOS, NVIM, "d", &[]);
        fs::create_dir_all(p.home("run/ferruxe")).unwrap();
        let nvim = listens(&p);
        let nvim = alive.then_some(nvim);
        p.s.keys("ZQ");
        assert!(p.s.end().success());
        assert_eq!(p.socket().exists(), alive);
        drop(nvim);
    }
}

// --- Moving -------------------------------------------------------------

/// What another ferruxe left, with nothing in it but an environment.
fn parcel(home: &Path, env: &[(&str, &str)], one: &str) -> PathBuf {
    let file = home.join("moving-1.json");
    let parcel = serde_json::json!({
        "multiplexer": one,
        "session": "ferruxe-1",
        "env": env,
        "cwd": home.join("d"),
        "luggage": {},
        "claude": null,
    });
    fs::write(&file, parcel.to_string()).unwrap();
    file
}

#[test]
fn x11_the_environment_is_that_of_before() {
    let travelled = [
        ("HOME", "@"),
        ("PATH", "@/bin:/usr/bin"),
        ("LANG", "gl_ES.UTF-8"),
        ("MIO", "a%25 %FF\n=b"),
        ("SSH_AUTH_SOCK", "/s"),
        // They are of the terminal that there was.
        ("TERM", "de-antes"),
        ("TMUX", "de-antes"),
        ("STY", "de-antes"),
        ("TERM_PROGRAM", "de-antes"),
        ("KITTY_WINDOW_ID", "9"),
    ];
    let here = [
        ("TMUX", "/x,1,0"),
        ("TMUX_PANE", "%7"),
        ("VIEJO", "1"),
        ("COLORTERM", "truecolor"),
    ];
    let exe = Path::new(env!("CARGO_BIN_EXE_ferruxe"));
    let mut s = Session::with(exe, &["--arrive", "../moving-1.json"], &here, |dir| {
        let home = dir.parent().unwrap();
        let at = home.to_str().unwrap();
        let env: Vec<_> = travelled
            .iter()
            .map(|(n, v)| (*n, v.replace('@', at)))
            .collect();
        let env: Vec<_> = env.iter().map(|(n, v)| (*n, v.as_str())).collect();
        parcel(home, &env, "tmux");
        fs::write(dir.join("primero"), "").unwrap();
    });
    s.shows("primero");
    // In the language that travelled.
    s.shows("Se se corta: tmux attach -t ferruxe-1");
    assert!(!s.home.join("moving-1.json").exists());
    let env = fs::read(format!("/proc/{}/environ", s.pid())).unwrap();
    let env: Vec<&[u8]> = env.split(|b| *b == 0).collect();
    let has = |entry: &[u8]| env.contains(&entry);
    assert!(has(b"MIO=a% \xff\n=b"));
    for entry in [
        "SSH_AUTH_SOCK=/s",
        "TERM=xterm-256color",
        "TMUX=/x,1,0",
        "TMUX_PANE=%7",
        "COLORTERM=truecolor",
    ] {
        assert!(has(entry.as_bytes()), "{entry}");
    }
    let gone = |name: &str| !env.iter().any(|e| e.starts_with(name.as_bytes()));
    assert!(gone("VIEJO=") && gone("STY=") && gone("TERM_PROGRAM=") && gone("KITTY"));
    // Nobody else sees it: only its name is in the words.
    let words = fs::read(format!("/proc/{}/cmdline", s.pid())).unwrap();
    assert!(!String::from_utf8_lossy(&words).contains("SSH"));
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn x12_the_directory_is_written_only_if_somebody_waits() {
    for waits in [true, false] {
        let exe = Path::new(env!("CARGO_BIN_EXE_ferruxe"));
        let args = ["--arrive", "../moving-1.json", "--cwd-file", "../cwd"];
        let mut s = Session::with(exe, &args, &[], |dir| {
            let home = dir.parent().unwrap();
            parcel(home, &[("HOME", home.to_str().unwrap())], "tmux");
            fs::write(dir.join("primero"), "").unwrap();
            if waits {
                fs::write(home.join("cwd"), "").unwrap();
            }
        });
        s.shows("primero");
        s.keys("ZZ");
        assert!(s.end().success());
        let written = fs::read_to_string(s.home.join("cwd")).ok();
        let dir = s.home.join("d").to_str().unwrap().to_owned();
        assert_eq!(written, waits.then_some(dir));
        assert!(s.state().contains("[[tabs]]"));
    }
}

#[test]
fn x11_a_parcel_that_is_not_one() {
    let exe = Path::new(env!("CARGO_BIN_EXE_ferruxe"));
    for (name, content) in [("nada", None), ("roto", Some("{"))] {
        let file = format!("../{name}");
        let mut s = Session::with(exe, &["--arrive", &file], &[], |dir| {
            if let Some(content) = content {
                fs::write(dir.parent().unwrap().join(name), content).unwrap();
            }
        });
        assert_eq!(s.end().code(), Some(1));
        s.shows(&format!("/{name}: "));
        assert_eq!(s.home.join(name).exists(), content.is_some());
    }
}
