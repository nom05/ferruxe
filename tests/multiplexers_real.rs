//! Section 17 with the real programs, for whoever has them:
//! `cargo test --test multiplexers_real -- --ignored`. Each test has servers of
//! its own, in a directory of its own.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use common::session::Session;

const FERRUXE: &str = env!("CARGO_BIN_EXE_ferruxe");

struct Real {
    s: Session,
    one: &'static str,
}

/// What a program of the system says there.
fn run_in(home: &Path, words: &[&str]) -> Output {
    Command::new(words[0])
        .args(&words[1..])
        .current_dir(home)
        .env_clear()
        .envs([("PATH", "/usr/bin:/bin"), ("TERM", "xterm-256color")])
        .envs([("LANG", "C.UTF-8"), ("SHELL", "/bin/sh")])
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home.join("run"))
        .env("TMUX_TMPDIR", home.join("run"))
        .output()
        .unwrap()
}

impl Real {
    /// ferruxe in a terminal without multiplexers, and `:multiplexer`.
    fn moved(one: &'static str, options: &[&str]) -> Self {
        Self::moved_after(one, options, |_| ())
    }

    /// With something done in its home before anything else.
    fn moved_after(one: &'static str, options: &[&str], before: impl FnOnce(&Path)) -> Self {
        let env = [
            ("PATH", "/usr/bin:/bin"),
            ("XDG_RUNTIME_DIR", "@/run"),
            ("TMUX_TMPDIR", "@/run"),
            ("SHELL", "/bin/sh"),
            ("EDITOR", "nvim -u NONE -i NONE"),
            ("MIO", "de antes"),
        ];
        let mut args = vec!["--config", "../conf.toml"];
        args.extend(options);
        let s = Session::with(Path::new(FERRUXE), &args, &env, |dir| {
            let home = dir.parent().unwrap();
            fs::create_dir(home.join("run")).unwrap();
            let config = format!(
                "[behavior]\nshell = true\nconfine = \"{}\"\n",
                home.display()
            );
            fs::write(home.join("conf.toml"), config).unwrap();
            for name in ["primero", "segundo", "ter cero"] {
                fs::write(dir.join(name), format!("esto es {name}\n")).unwrap();
            }
            before(home);
        });
        s.shows("primero");
        let mut real = Self { s, one };
        real.s.keys(&format!(":multiplexer {one}\r"));
        real.s.wait_for("the other", |_| real.inner().is_some());
        // What it says when it arrives.
        real.s
            .wait_for("the way back", |s| s.output().contains("Si se corta"));
        real
    }

    fn session(&self) -> String {
        format!("ferruxe-{}", self.s.pid())
    }

    fn run(&self, words: &str) -> Output {
        let words: Vec<&str> = words.split(' ').collect();
        run_in(&self.s.home, &words)
    }

    fn says(&self, words: &str) -> String {
        String::from_utf8_lossy(&self.run(words).stdout).into_owned()
    }

    /// The process of the ferruxe that is inside.
    fn inner(&self) -> Option<u32> {
        let file = format!("moving-{}.json", self.s.pid());
        let is_it = |pid: &u32| {
            let words = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let words = String::from_utf8_lossy(&words).into_owned();
            words.starts_with(FERRUXE) && words.contains("--arrived") && words.contains(&file)
        };
        let all = fs::read_dir("/proc").unwrap().flatten();
        let mut pids = all.filter_map(|e| e.file_name().to_str()?.parse().ok());
        pids.find(is_it)
    }

    fn sessions(&self) -> String {
        match self.one {
            "tuios" => self.says("tuios ls"),
            "zellij" => self.says("zellij ls -n"),
            _ => self.says("tmux ls"),
        }
    }

    fn has_session(&self) -> bool {
        self.sessions().contains(&self.session())
    }

    /// tuios closes its session just after its client has gone.
    fn is_closed(&self) -> bool {
        let start = std::time::Instant::now();
        while self.has_session() {
            if start.elapsed() > Duration::from_secs(2) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    fn socket(&self) -> Option<PathBuf> {
        let path = format!("run/ferruxe/nvim-{}.sock", self.inner()?);
        Some(self.s.home.join(path)).filter(|p| p.exists())
    }

    /// What the nvim at the side says of itself.
    fn nvim(&self, what: &str) -> String {
        let socket = self.socket().unwrap();
        let start = ["nvim", "--headless", "--server", socket.to_str().unwrap()];
        let out = run_in(
            &self.s.home,
            &[&start[..], &["--remote-expr", what]].concat(),
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn focus_ferruxe(&self) {
        let session = self.session();
        match self.one {
            "tuios" => {
                let list = self.says(&format!("tuios list-windows --json -s {session}"));
                let list: serde_json::Value = serde_json::from_str(&list).unwrap();
                let windows = list["windows"].as_array().unwrap();
                let pid = u64::from(self.inner().unwrap());
                let ours = windows
                    .iter()
                    .find(|w| w["pid"] == pid)
                    .unwrap_or(&windows[0]);
                let id = ours["window_id"].as_str().unwrap();
                self.run(&format!("tuios focus-window {id} -s {session}"));
            }
            "zellij" => drop(self.run(&format!("zellij -s {session} action move-focus left"))),
            _ => drop(self.run(&format!("tmux select-pane -t {session}:0.0"))),
        }
        std::thread::sleep(Duration::from_millis(300));
    }

    fn detach(&mut self) {
        let session = self.session();
        match self.one {
            "tuios" => drop(self.run(&format!("tuios detach-client -s {session}"))),
            // Its keys: it starts locked.
            "zellij" => {
                self.s.keys("\x07");
                std::thread::sleep(Duration::from_millis(200));
                self.s.keys("\x0f");
                std::thread::sleep(Duration::from_millis(200));
                self.s.keys("d");
            }
            _ => drop(self.run(&format!("tmux detach-client -s {session}"))),
        }
    }
}

impl Drop for Real {
    /// The servers are of this directory.
    fn drop(&mut self) {
        let session = self.session();
        match self.one {
            "tuios" => drop(self.run("tuios kill-server")),
            "zellij" => drop(self.run(&format!("zellij kill-session {session}"))),
            _ => drop(self.run("tmux kill-server")),
        }
        // Its client ends before the terminal does.
        for _ in 0..100 {
            if !matches!(self.s.child.try_wait(), Ok(None)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn environment(pid: u32) -> String {
    let env = fs::read(format!("/proc/{pid}/environ")).unwrap();
    String::from_utf8_lossy(&env).replace('\0', "\n")
}

fn goes_and_ends(one: &'static str) {
    let mut real = Real::moved(one, &["--cwd-file", "../cwd"]);
    fs::write(real.s.home.join("cwd"), "").unwrap();
    assert!(real.has_session(), "{}", real.sessions());
    assert!(environment(real.inner().unwrap()).contains("\nMIO=de antes\n"));
    real.s.keys(":multiplexer\r");
    real.s.shows(&format!("ya está en {one}"));
    real.s.keys("ZZ");
    assert!(real.s.end().success());
    real.s.assert_restored();
    assert!(real.is_closed(), "{}", real.sessions());
    let said = real.s.output();
    assert!(
        !said.contains("sigue abierto") && !said.contains("killed"),
        "{said}"
    );
    let dir = real.s.home.join("d");
    assert_eq!(
        fs::read_to_string(real.s.home.join("cwd")).unwrap(),
        dir.to_str().unwrap()
    );
}

fn detaches(one: &'static str) {
    let mut real = Real::moved(one, &[]);
    let inner = real.inner().unwrap();
    real.detach();
    assert!(real.s.end().success());
    real.s.assert_restored();
    real.s.shows(&format!(
        "ferruxe sigue abierto en {one}. Para volver: {one} attach"
    ));
    assert_eq!(real.inner(), Some(inner));
    assert!(real.has_session());
}

/// The connection is lost: both the terminal and the ferruxe below go.
fn outlives_the_connection(one: &'static str) {
    let mut real = Real::moved(one, &[]);
    let inner = real.inner().unwrap();
    real.s.signal(rustix::process::Signal::HUP);
    real.s.end();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(real.inner(), Some(inner));
    assert!(real.has_session());
}

fn edits_at_the_side(one: &'static str) {
    let mut real = Real::moved(one, &[]);
    real.s.keys("o");
    real.s.wait_for("nvim", |_| real.socket().is_some());
    real.s
        .wait_for("the file", |_| real.nvim("expand('%:t')") == "primero");
    // The focus is there.
    std::thread::sleep(Duration::from_millis(500));
    real.s.keys("ihola ");
    real.s
        .wait_for("the keys", |_| real.nvim("getline(1)").starts_with("hola"));
    real.s.keys("\x1b:w\r");
    real.s.wait_for("the change", |s| {
        fs::read_to_string(s.home.join("d/primero"))
            .unwrap()
            .starts_with("hola")
    });
    // The next ones, in the same one.
    real.focus_ferruxe();
    real.s.keys("j2o");
    real.s
        .wait_for("the others", |_| real.nvim("bufnr('$')") == "3");
    assert_eq!(real.nvim("expand('%:t')"), "segundo");
    std::thread::sleep(Duration::from_millis(500));
    real.s.keys("ihola ");
    real.s
        .wait_for("the keys", |_| real.nvim("getline(1)").starts_with("hola"));
    // ferruxe ends, and nvim is left with its changes.
    let socket = real.socket().unwrap();
    real.focus_ferruxe();
    real.s.keys("ZQ");
    real.s.wait_for("the end", |_| real.inner().is_none());
    std::thread::sleep(Duration::from_millis(300));
    assert!(socket.exists());
    assert!(real.has_session(), "{}", real.sessions());
    assert!(
        real.s.child.try_wait().unwrap().is_none(),
        "nvim is on the screen"
    );
}

/// As LunarVim: a script that becomes nvim.
fn knows_a_launcher(one: &'static str) {
    let mut real = Real::moved_after(one, &[], |home| {
        let launcher = home.join("mi lanzador");
        fs::write(&launcher, "#!/bin/sh\nexec nvim -u NONE \"$@\"\n").unwrap();
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
        let config = format!(
            "[behavior]\nconfine = \"{0}\"\nnvim = \"'{0}/mi lanzador' -n\"\neditor = \"false\"\n",
            home.display()
        );
        fs::write(home.join("conf.toml"), config).unwrap();
    });
    real.s.keys("o");
    real.s.wait_for("nvim", |_| real.socket().is_some());
    real.s
        .wait_for("the file", |_| real.nvim("expand('%:t')") == "primero");
    std::thread::sleep(Duration::from_millis(500));
    real.focus_ferruxe();
    real.s.keys("jo");
    real.s
        .wait_for("the other", |_| real.nvim("expand('%:t')") == "segundo");
    assert_eq!(real.nvim("bufnr('$')"), "2");
}

/// What a shell at the side is told to do gets done where ferruxe is.
fn opens_shells(one: &'static str) {
    for (n, keys) in [",t", ",T"].into_iter().enumerate() {
        let mut real = Real::moved(one, &[]);
        real.s.keys(keys);
        std::thread::sleep(Duration::from_millis(1500));
        (&real.s.master)
            .write_all(b"pwd > aqui; echo $MIO >> aqui\r")
            .unwrap();
        let file = real.s.home.join("d/aqui");
        real.s.wait_for("the shell", |_| {
            fs::read_to_string(&file).is_ok_and(|t| t.lines().count() == 2)
        });
        let said = fs::read_to_string(&file).unwrap();
        assert!(
            said.starts_with(real.s.home.join("d").to_str().unwrap()),
            "{n}: {said}"
        );
    }
}

/// The order that it gave leads to it, in another terminal.
fn comes_back(one: &'static str) {
    let mut real = Real::moved(one, &[]);
    real.detach();
    assert!(real.s.end().success());
    real.s.shows("Para volver: ");
    let said = real.s.output();
    let (_, way) = said.rsplit_once("Para volver: ").unwrap();
    let words: Vec<&str> = way.trim().split(' ').collect();
    let home = real.s.home.to_str().unwrap();
    let run = format!("{home}/run");
    let env = [
        ("HOME", home),
        ("XDG_RUNTIME_DIR", &run),
        ("TMUX_TMPDIR", &run),
    ];
    let program = PathBuf::from("/usr/bin").join(words[0]);
    let mut other = Session::with(&program, &words[1..], &env, |_| ());
    other.shows("segundo");
    std::thread::sleep(Duration::from_millis(500));
    other.keys(":touch desde-lejos\r");
    other.wait_for("the file", |_| real.s.home.join("d/desde-lejos").exists());
    other.keys("ZQ");
    assert!(other.end().success());
    assert!(real.is_closed(), "{}", real.sessions());
}

/// Its server is of another day, with another environment.
fn finds_an_old_server(one: &'static str) {
    let real = Real::moved_after(one, &[], |home| {
        let words = match one {
            "tuios" => vec!["tuios", "new", "vieja", "--detach"],
            _ => vec!["tmux", "new-session", "-d", "-s", "vieja"],
        };
        let words = [
            &[
                "/usr/bin/env",
                "VIEJO=1",
                "MIO=viejo",
                "PATH=/usr/bin:/bin:/vieja",
            ][..],
            &words,
        ]
        .concat();
        assert!(run_in(home, &words).status.success());
    });
    let env = environment(real.inner().unwrap());
    assert!(
        env.contains("\nMIO=de antes\n") && env.contains("\nPATH=/usr/bin:/bin\n"),
        "{env}"
    );
    assert!(!env.contains("VIEJO"), "{env}");
    let pane = if one == "tuios" {
        "TUIOS_PANE_ID="
    } else {
        "TMUX_PANE="
    };
    assert!(env.contains(pane) && env.contains("\nTERM="), "{env}");
    // The other session is not touched.
    assert!(real.sessions().contains("vieja"));
}

const HARD: [&[u8]; 10] = [
    b"$x `y` %c",
    b"-rf",
    b"a b",
    b"b\xff\xfe",
    b"fin;",
    b"fin\\;",
    b"it's \"q\"",
    b"new\nline",
    b"#{x} #(y)",
    b"~",
];

/// The editor gets the names as they are in the disk.
fn keeps_the_names(one: &'static str) {
    for dir in [&b"raro"[..], b"raro #{x} \xff;"] {
        let mut real = Real::moved_after(one, &[], |home| {
            let place = home.join("d").join(OsStr::from_bytes(dir));
            fs::create_dir(&place).unwrap();
            for name in HARD {
                fs::write(place.join(OsStr::from_bytes(name)), "").unwrap();
            }
            let editor = home.join("mio");
            fs::write(
                &editor,
                "#!/bin/sh\nprintf '%s\\0' \"$PWD\" \"$@\" > ~/tmp; mv ~/tmp ~/vistos\n",
            )
            .unwrap();
            fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();
            let config = format!(
                "[behavior]\nconfine = \"{0}\"\neditor = \"{0}/mio\"\n",
                home.display()
            );
            fs::write(home.join("conf.toml"), config).unwrap();
        });
        let place = real.s.home.join("d").join(OsStr::from_bytes(dir));
        let names = HARD.iter().map(|n| place.join(OsStr::from_bytes(n)));
        let mut wanted: Vec<Vec<u8>> = names.map(|n| n.into_os_string().into_vec()).collect();
        wanted.push(place.clone().into_os_string().into_vec());
        wanted.sort();
        let seen = real.s.home.join("vistos");
        // The directory is the first one, and its files are all of them.
        real.s.keys("ggl");
        std::thread::sleep(Duration::from_millis(400));
        for keys in ["gg50o", "gg50O"] {
            real.s.keys(keys);
            real.s.wait_for("the editor", |_| seen.exists());
            let got = fs::read(&seen).unwrap();
            fs::remove_file(&seen).unwrap();
            let got = got.strip_suffix(b"\0").unwrap().split(|b| *b == 0);
            let mut got: Vec<Vec<u8>> = got.map(<[u8]>::to_vec).collect();
            got.sort();
            assert_eq!(got, wanted, "{keys}");
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// One inside another: what counts is where ferruxe is.
#[test]
#[ignore = "with the real multiplexers"]
fn x07_the_inner_one_is_used() {
    const ZELLIJ: &str = "zellij options --default-shell /bin/sh --show-setup-screen false \
                          --show-startup-tips false --show-release-notes false";
    for (outer, inner, pane) in [
        (
            "tuios new fuera --detach && tuios attach fuera --terminal-mode",
            "tmux new-session -s dentro",
            "TMUX_PANE=%1\n",
        ),
        (
            "tmux new-session -s fuera",
            "tuios new dentro --detach && tuios attach dentro --terminal-mode",
            "TUIOS_PANE_ID=",
        ),
        ("tmux new-session -s fuera", ZELLIJ, "ZELLIJ_PANE_ID="),
    ] {
        let env = [
            ("PATH", "/usr/bin:/bin"),
            ("XDG_RUNTIME_DIR", "@/run"),
            ("TMUX_TMPDIR", "@/run"),
            ("SHELL", "/bin/sh"),
            ("PS1", "listo> "),
        ];
        let mut s = Session::with(Path::new("/bin/sh"), &["-c", outer], &env, |dir| {
            let home = dir.parent().unwrap();
            fs::create_dir(home.join("run")).unwrap();
            fs::write(dir.join("primero"), "").unwrap();
            let config = format!(
                "[behavior]\nshell = true\nconfine = \"{}\"\n",
                home.display()
            );
            fs::write(home.join("conf.toml"), config).unwrap();
        });
        let done = |s: &mut Session, line: &str, name: &str| {
            let file = s.home.join(name);
            for _ in 0..40 {
                // Until there is a shell that listens.
                s.keys(&format!("touch ../{name}\r"));
                std::thread::sleep(Duration::from_millis(150));
                if file.exists() {
                    break;
                }
            }
            assert!(file.exists(), "{outer} {inner}: {:?}", s.output());
            s.keys(&format!("\x15{line}\r"));
        };
        done(&mut s, inner, "uno");
        std::thread::sleep(Duration::from_millis(1000));
        done(&mut s, &format!("{FERRUXE} --config ../conf.toml ."), "dos");
        s.shows("primero");
        std::thread::sleep(Duration::from_millis(500));
        // The shell at the side is in the inner one: the outer has not got its
        // variable.
        s.keys(",t");
        std::thread::sleep(Duration::from_millis(1000));
        done(&mut s, "env > ../tres", "tercera");
        s.wait_for("the variables", |s| s.home.join("tres").exists());
        std::thread::sleep(Duration::from_millis(100));
        let env = fs::read_to_string(s.home.join("tres")).unwrap();
        assert!(env.contains(&format!("\n{pane}")), "{outer}: {env}");
        for words in [&["tuios", "kill-server"][..], &["tmux", "kill-server"]] {
            run_in(&s.home, words);
        }
        let sessions = run_in(&s.home, &["zellij", "ls", "-n", "-s"]);
        for name in String::from_utf8_lossy(&sessions.stdout).lines() {
            run_in(&s.home, &["zellij", "kill-session", name]);
        }
        for _ in 0..100 {
            if !matches!(s.child.try_wait(), Ok(None)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

macro_rules! real {
    ($($name:ident: $test:ident($one:expr);)*) => {
        $(#[test]
        #[ignore = "with the real multiplexers"]
        fn $name() {
            $test($one);
        })*
    };
}

real! {
    x09_tuios_goes_and_ends: goes_and_ends("tuios");
    x09_zellij_goes_and_ends: goes_and_ends("zellij");
    x09_tmux_goes_and_ends: goes_and_ends("tmux");
    x15_tuios_detaches: detaches("tuios");
    x15_zellij_detaches: detaches("zellij");
    x15_tmux_detaches: detaches("tmux");
    x15_tuios_outlives_the_connection: outlives_the_connection("tuios");
    x15_zellij_outlives_the_connection: outlives_the_connection("zellij");
    x15_tmux_outlives_the_connection: outlives_the_connection("tmux");
    x15_tuios_comes_back: comes_back("tuios");
    x15_zellij_comes_back: comes_back("zellij");
    x15_tmux_comes_back: comes_back("tmux");
    x11_tuios_finds_an_old_server: finds_an_old_server("tuios");
    x11_tmux_finds_an_old_server: finds_an_old_server("tmux");
    x02_tuios_keeps_the_names: keeps_the_names("tuios");
    x02_zellij_keeps_the_names: keeps_the_names("zellij");
    x02_tmux_keeps_the_names: keeps_the_names("tmux");
    x21_tuios_knows_a_launcher: knows_a_launcher("tuios");
    x21_zellij_knows_a_launcher: knows_a_launcher("zellij");
    x21_tmux_knows_a_launcher: knows_a_launcher("tmux");
    x04_tuios_edits_at_the_side: edits_at_the_side("tuios");
    x04_zellij_edits_at_the_side: edits_at_the_side("zellij");
    x04_tmux_edits_at_the_side: edits_at_the_side("tmux");
    x03_tuios_opens_shells: opens_shells("tuios");
    x03_zellij_opens_shells: opens_shells("zellij");
    x03_tmux_opens_shells: opens_shells("tmux");
}
