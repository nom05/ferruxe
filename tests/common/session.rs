//! The real program in a pseudoterminal, with its own home.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, Winsize, tcgetattr, tcsetwinsize};
use tempfile::TempDir;

pub const LEAVE_SCREEN: &str = "\x1b[?1049l";

pub struct Session {
    pub child: Child,
    pub master: File,
    /// Kept open so that its modes can be read after the child ends.
    slave: OwnedFd,
    pub output: Arc<Mutex<Vec<u8>>>,
    pub home: PathBuf,
    _tmp: TempDir,
}

impl Session {
    pub fn start(program: &Path, args: &[&str], fill: impl FnOnce(&Path)) -> Self {
        Self::with(program, args, &[], fill)
    }

    /// `env` is added to an environment with little more than the home, that
    /// takes the place of `@` in its values.
    pub fn with(
        program: &Path,
        args: &[&str],
        env: &[(&str, &str)],
        fill: impl FnOnce(&Path),
    ) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap();
        fs::create_dir(home.join("d")).unwrap();
        // Shows its argument and leaves it in a file.
        let editor = home.join("editor");
        fs::write(
            &editor,
            "#!/bin/sh\nprintf '%s' \"$1\" > \"$HOME/edited\"\necho EDITANDO\nread -r _\n",
        )
        .unwrap();
        fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();
        fill(&home.join("d"));

        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let name = ptsname(&master, Vec::new()).unwrap();
        let slave = rustix::fs::open(
            name.as_c_str(),
            rustix::fs::OFlags::RDWR | rustix::fs::OFlags::NOCTTY,
            rustix::fs::Mode::empty(),
        )
        .unwrap();
        tcsetwinsize(
            &slave,
            Winsize {
                ws_row: 30,
                ws_col: 90,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )
        .unwrap();
        let end = || slave.try_clone().unwrap();
        // With its own controlling terminal. With the one of whoever runs the
        // tests, the program would take its size from there.
        let child = Command::new("setsid")
            .arg("--ctty")
            .arg(program)
            .args(args)
            .current_dir(home.join("d"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &home)
            .env("TERM", "xterm-256color")
            .env("LANG", "es_ES.UTF-8")
            .env("EDITOR", &editor)
            .envs(
                env.iter()
                    .map(|(name, value)| (name, value.replace('@', home.to_str().unwrap()))),
            )
            .stdin(end())
            .stdout(end())
            .stderr(end())
            .spawn()
            .unwrap();
        let master = File::from(master);
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = output.clone();
        let mut reader = master.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut chunk = [0; 4096];
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                sink.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        Self {
            child,
            master,
            slave,
            output,
            home,
            _tmp: tmp,
        }
    }

    pub fn ferruxe(args: &[&str], fill: impl FnOnce(&Path)) -> Self {
        Self::start(Path::new(env!("CARGO_BIN_EXE_ferruxe")), args, fill)
    }

    /// Of the program: `setsid` becomes it.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn output(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    pub fn wait_for(&self, what: &str, ready: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !ready(self) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out: {what}\n{:?}",
                self.output()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn shows(&self, text: &str) {
        self.wait_for(text, |s| s.output().contains(text));
    }

    pub fn keys(&mut self, keys: &str) {
        self.master.write_all(keys.as_bytes()).unwrap();
    }

    pub fn signal(&self, signal: Signal) {
        kill_process(Pid::from_child(&self.child), signal).unwrap();
    }

    pub fn is_raw(&self) -> bool {
        !tcgetattr(&self.slave)
            .unwrap()
            .local_modes
            .contains(LocalModes::ICANON)
    }

    pub fn end(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "still running");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn assert_restored(&self) {
        self.wait_for("the end of the screen", |s| {
            s.output().contains(LEAVE_SCREEN)
        });
        assert!(!self.is_raw(), "the terminal is still raw");
        assert!(self.output().contains("\x1b[?25h"), "the cursor is hidden");
    }

    pub fn state(&self) -> String {
        fs::read_to_string(self.home.join(".local/state/ferruxe/state.toml")).unwrap_or_default()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
