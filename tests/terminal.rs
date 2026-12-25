//! The real program in a pseudoterminal, with its own home.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, Winsize, tcgetattr, tcsetwinsize};
use tempfile::TempDir;

const LEAVE_SCREEN: &str = "\x1b[?1049l";

struct Session {
    child: Child,
    master: File,
    /// Kept open so that its modes can be read after the child ends.
    slave: OwnedFd,
    output: Arc<Mutex<Vec<u8>>>,
    home: PathBuf,
    _tmp: TempDir,
}

impl Session {
    fn start(program: &Path, args: &[&str], fill: impl FnOnce(&Path)) -> Self {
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

    fn ferruxe(args: &[&str], fill: impl FnOnce(&Path)) -> Self {
        Self::start(Path::new(env!("CARGO_BIN_EXE_ferruxe")), args, fill)
    }

    fn output(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    fn wait_for(&self, what: &str, ready: impl Fn(&Self) -> bool) {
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

    fn shows(&self, text: &str) {
        self.wait_for(text, |s| s.output().contains(text));
    }

    fn keys(&mut self, keys: &str) {
        self.master.write_all(keys.as_bytes()).unwrap();
    }

    fn signal(&self, signal: Signal) {
        kill_process(Pid::from_child(&self.child), signal).unwrap();
    }

    fn is_raw(&self) -> bool {
        !tcgetattr(&self.slave)
            .unwrap()
            .local_modes
            .contains(LocalModes::ICANON)
    }

    fn end(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "still running");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn assert_restored(&self) {
        self.wait_for("the end of the screen", |s| {
            s.output().contains(LEAVE_SCREEN)
        });
        assert!(!self.is_raw(), "the terminal is still raw");
        assert!(self.output().contains("\x1b[?25h"), "the cursor is hidden");
    }

    fn state(&self) -> String {
        fs::read_to_string(self.home.join(".local/state/ferruxe/state.toml")).unwrap_or_default()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn two_files(dir: &Path) {
    fs::create_dir(dir.join("sub")).unwrap();
    fs::write(dir.join("sub/primero"), "hola\n").unwrap();
    fs::write(dir.join("segundo"), "").unwrap();
}

#[test]
fn leaving_restores_the_terminal_and_tells_the_directory() {
    let mut s = Session::ferruxe(&["--cwd-file", "../cwd"], two_files);
    s.shows("segundo");
    assert!(s.is_raw());
    // The last keys do not wait to see the directory.
    s.keys("lmaZZ");
    assert!(s.end().success());
    s.assert_restored();
    let cwd = fs::read(s.home.join("cwd")).unwrap();
    assert_eq!(OsStr::from_bytes(&cwd), s.home.join("d/sub").as_os_str());
    assert!(s.state().contains("[marks.a]"), "{}", s.state());
}

#[test]
fn leaving_without_saving_saves_nothing() {
    let mut s = Session::ferruxe(&[], two_files);
    s.shows("segundo");
    s.keys("ZQ");
    assert!(s.end().success());
    s.assert_restored();
    assert_eq!(s.state(), "");
}

#[test]
fn sigterm_restores_the_terminal() {
    let mut s = Session::ferruxe(&[], two_files);
    s.shows("segundo");
    s.signal(Signal::TERM);
    assert_eq!(s.end().code(), Some(143));
    s.assert_restored();
}

#[test]
fn a_panic_restores_the_terminal_before_its_message() {
    let program = Path::new(env!("CARGO_BIN_EXE_ferruxe")).with_file_name("examples/panic");
    let mut s = Session::start(&program, &[], |_| {});
    assert_eq!(s.end().code(), Some(101));
    s.assert_restored();
    s.shows("a propósito");
    let output = s.output();
    assert!(output.find(LEAVE_SCREEN) < output.find("a propósito"));
}

#[test]
fn suspending_gives_the_terminal_back_until_it_continues() {
    let mut s = Session::ferruxe(&[], two_files);
    s.shows("segundo");
    s.keys("\x1a");
    let stat = format!("/proc/{}/stat", s.child.id());
    s.wait_for("stopped", |_| {
        fs::read_to_string(&stat).unwrap().contains(") T ")
    });
    s.assert_restored();
    s.output.lock().unwrap().clear();
    s.signal(Signal::CONT);
    s.shows("segundo");
    assert!(s.is_raw());
}

#[test]
fn the_editor_gets_the_terminal_and_the_exact_name() {
    let name = OsStr::from_bytes(b"-rf; $(touch roto) %c \xff'\"");
    let mut s = Session::ferruxe(&[], |dir| fs::write(dir.join(name), "x\n").unwrap());
    s.shows("touch roto");
    s.keys("l");
    s.shows("EDITANDO");
    assert!(!s.is_raw());
    s.output.lock().unwrap().clear();
    s.keys("\n");
    s.shows("touch roto");
    assert!(s.is_raw());
    let edited = fs::read(s.home.join("edited")).unwrap();
    assert_eq!(OsStr::from_bytes(&edited), s.home.join("d").join(name));
    assert!(!s.home.join("d/roto").exists());
}

#[test]
fn changes_from_outside_appear_on_their_own() {
    let s = Session::ferruxe(&[], two_files);
    s.shows("segundo");
    // The watch is set from another thread, just after the first listing.
    std::thread::sleep(Duration::from_millis(200));
    fs::write(s.home.join("d/tercero"), "").unwrap();
    s.shows("tercero");
}

#[test]
fn the_configuration_is_applied_when_saved() {
    let s = Session::ferruxe(&["--config", "../conf/config.toml"], |dir| {
        two_files(dir);
        fs::create_dir(dir.join("../conf")).unwrap();
        fs::write(dir.join("../conf/config.toml"), "").unwrap();
    });
    s.shows("segundo");
    std::thread::sleep(Duration::from_millis(200));
    fs::write(s.home.join("conf/config.toml"), "\n[ui]\nview = 5\n").unwrap();
    s.shows("config.toml:3:");
}

#[test]
fn choosing_a_file_writes_it_and_leaves() {
    let mut s = Session::ferruxe(&["--choose-file", "../chosen"], two_files);
    s.shows("segundo");
    s.keys("Gl");
    assert!(s.end().success());
    let chosen = fs::read(s.home.join("chosen")).unwrap();
    assert_eq!(OsStr::from_bytes(&chosen), s.home.join("d/segundo"));
}

#[test]
fn files_go_to_the_trash_and_back() {
    let mut s = Session::ferruxe(&[], two_files);
    s.shows("segundo");
    s.keys("jdd");
    let trashed = s.home.join(".local/share/Trash/files/segundo");
    s.wait_for("the cut", |_| trashed.exists());
    s.shows("a la papelera");
    s.keys("u");
    let file = s.home.join("d/segundo");
    s.wait_for("the undo", |_| file.exists() && !trashed.exists());
    // Typed at once: each key waits for the one before.
    s.keys("ggjddkpZZ");
    assert!(s.end().success());
    assert!(file.exists(), "cut and put in the same place");
    assert!(s.state().contains("registers"), "{}", s.state());
}

#[test]
fn the_path_travels_in_osc_52() {
    let mut s = Session::ferruxe(&[], two_files);
    s.shows("segundo");
    s.keys("yd");
    s.shows("\x1b]52;c;L");
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn leaving_with_work_under_way_asks_first() {
    let mut s = Session::ferruxe(&[], |dir| {
        two_files(dir);
        fs::write(dir.join("sub/segundo"), "otro").unwrap();
    });
    s.shows("segundo");
    s.keys("jyyklp");
    s.shows("Ya existe");
    s.keys("\x1b");
    s.shows("sin resolver");
    s.keys("ZZ");
    s.shows("Cancelar y salir");
    s.keys("s");
    assert!(s.end().success());
    s.assert_restored();
    let there = fs::read_to_string(s.home.join("d/sub/segundo")).unwrap();
    assert_eq!(there, "otro");
}

/// Writes the configuration that lets `:!` through, in the home of `dir`.
fn shell_on(dir: &Path) {
    let config = dir.join("../.config/ferruxe");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), "[behavior]\nshell = true\n").unwrap();
}

#[test]
fn s03_the_shell_is_turned_on_and_off_by_saving_the_file() {
    let mut s = Session::ferruxe(&["--config", "../conf/config.toml"], |dir| {
        two_files(dir);
        fs::create_dir(dir.join("../conf")).unwrap();
        fs::write(dir.join("../conf/config.toml"), "").unwrap();
    });
    s.shows("segundo");
    s.keys(":!touch antes\r");
    s.shows("shell = true");
    assert!(!s.home.join("d/antes").exists());
    let file = s.home.join("conf/config.toml");
    fs::write(&file, "[behavior]\nshell = true\n").unwrap();
    // Asked again until the file has been read.
    s.wait_for("the shell on", |s| {
        (&s.master).write_all(b":!touch con\r").unwrap();
        std::thread::sleep(Duration::from_millis(200));
        s.home.join("d/con").exists()
    });
    s.wait_for("back", |s| s.is_raw());
    std::thread::sleep(Duration::from_millis(200));
    s.output.lock().unwrap().clear();
    fs::write(&file, "").unwrap();
    s.shows("recargada");
    s.keys(":!touch despues\r");
    s.shows("desactivadas");
    assert!(!s.home.join("d/despues").exists());
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn a_command_runs_in_the_terminal_and_waits_when_asked() {
    let mut s = Session::ferruxe(&[], |dir| {
        shell_on(dir);
        fs::write(dir.join("; touch pwned"), "").unwrap();
    });
    s.shows("; touch pwned");
    s.keys(":!!printf 'SALE:%%s\\n' %c\r");
    s.shows("SALE:; touch pwned");
    s.shows("Pulsa una tecla");
    s.keys("x");
    // Keys typed before it has the screen again would reach a cooked terminal.
    s.wait_for("back", |s| {
        s.output().matches("\x1b[?1049h").count() == 2 && s.is_raw()
    });
    s.keys(":!touch hecho\r");
    s.wait_for("the file", |s| s.home.join("d/hecho").exists());
    assert!(!s.home.join("d/pwned").exists(), "a name is never run");
    s.wait_for("back again", |s| {
        s.output().matches("\x1b[?1049h").count() == 3 && s.is_raw()
    });
    s.keys("ZQ");
    assert!(s.end().success());
    s.assert_restored();
}

#[test]
fn output_in_a_menu_and_commands_in_the_background() {
    let mut s = Session::ferruxe(&[], |dir| {
        shell_on(dir);
        two_files(dir);
    });
    s.shows("segundo");
    s.keys(":!echo MENU$((6*7)) %m\r");
    s.shows("MENU42");
    s.keys("q:!touch aparte &\r");
    s.wait_for("the file", |s| s.home.join("d/aparte").exists());
    s.keys("ZZ");
    assert!(s.end().success());
    assert!(
        s.state().contains("aparte"),
        "the history is kept: {}",
        s.state()
    );
}

#[test]
fn the_fuzzy_finder_searches_in_the_background_and_goes_there() {
    let mut s = Session::ferruxe(&["--cwd-file", "../cwd"], |dir| {
        two_files(dir);
        fs::create_dir(dir.join(".oculto")).unwrap();
        fs::write(dir.join(".oculto/aguja"), "").unwrap();
    });
    s.shows("segundo");
    s.keys("/");
    s.shows("BUSCAR");
    // `<c-h>` shows the hidden files; Enter waits for the answer.
    s.keys("\x08aguja\r");
    s.shows("NORMAL");
    s.keys("ZZ");
    assert!(s.end().success());
    s.assert_restored();
    let cwd = fs::read(s.home.join("cwd")).unwrap();
    assert_eq!(
        OsStr::from_bytes(&cwd),
        s.home.join("d/.oculto").as_os_str()
    );
}

#[test]
fn a_rule_opens_the_file_and_another_previews_it() {
    let mut s = Session::ferruxe(&[], |dir| {
        fs::write(dir.join("nota.x"), "contenido\n").unwrap();
        let config = dir.parent().unwrap().join(".config/ferruxe");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("config.toml"),
            "[[preview]]\nmatch = [\"*.x\"]\nrun = \"echo VISTA$((6*7))\"\n\
             [[open]]\nmatch = [\"*.x\"]\nrun = \"!!echo ABIERTO %c\"\n",
        )
        .unwrap();
    });
    s.shows("VISTA42");
    s.keys("\r");
    s.shows("ABIERTO nota.x");
    s.shows("Pulsa una tecla");
    s.keys("x");
    s.wait_for("back", |s| {
        s.output().matches("\x1b[?1049h").count() == 2 && s.is_raw()
    });
    s.keys("ZQ");
    assert!(s.end().success());
    s.assert_restored();
}

#[test]
fn an_image_reaches_the_terminal_as_graphics() {
    let mut s = Session::ferruxe(&[], |dir| {
        image::RgbImage::from_pixel(64, 64, image::Rgb([200, 0, 0]))
            .save(dir.join("foto.png"))
            .unwrap();
        let config = dir.parent().unwrap().join(".config/ferruxe");
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("config.toml"), "[ui]\nimages = \"kitty\"\n").unwrap();
    });
    // The start of a graphics command of kitty.
    s.shows("\x1b_G");
    s.keys("ZQ");
    assert!(s.end().success());
    s.assert_restored();
}

/// Writes the configuration of the session, whose directory is above `dir`.
fn configure(dir: &Path, text: &str) {
    let config = dir.parent().unwrap().join(".config/ferruxe");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), text).unwrap();
}

/// What the program leaves in the temporary directory.
fn scratch_of(child: u32) -> Vec<PathBuf> {
    let prefix = format!("ferruxe-{child}-");
    fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
        .map(|e| e.path())
        .collect()
}

#[test]
fn many_files_are_renamed_with_the_editor() {
    let mut s = Session::ferruxe(&[], |dir| {
        // Swaps the two names.
        configure(dir, "[behavior]\neditor = \"sed -i y/ab/ba/\"\n");
        fs::write(dir.join("a"), "era a").unwrap();
        fs::write(dir.join("b"), "era b").unwrap();
    });
    s.shows("NORMAL");
    s.shows("2/2");
    s.keys("Vjcw");
    let read = |name: &str| fs::read_to_string(s.home.join("d").join(name)).unwrap_or_default();
    s.wait_for("the swap", |_| read("a") == "era b" && read("b") == "era a");
    // Until it says so the work is under way, and leaving would ask first.
    s.shows("renombrados");
    let pid = s.child.id();
    s.keys("ZQ");
    assert!(s.end().success());
    assert!(scratch_of(pid).is_empty(), "temporary files left");
}

#[test]
fn a_file_of_an_archive_is_opened_in_a_copy_that_goes_away() {
    let mut s = Session::ferruxe(&[], |dir| {
        let file = File::create(dir.join("x.tar")).unwrap();
        let mut tar = tar::Builder::new(file);
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_mode(0o644);
        tar.append_data(&mut header, "dentro", &b"hola\n"[..])
            .unwrap();
        tar.into_inner().unwrap();
    });
    s.shows("x.tar");
    s.keys("l");
    s.shows("lectura]");
    s.keys("l");
    s.shows("EDITANDO");
    let copy = PathBuf::from(fs::read_to_string(s.home.join("edited")).unwrap());
    assert_eq!(copy.file_name().unwrap(), "dentro");
    assert!(copy.starts_with(std::env::temp_dir()), "{copy:?}");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "hola\n");
    let mode = fs::metadata(&copy).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o400);
    let pid = s.child.id();
    s.keys("\n");
    s.wait_for("the screen again", Session::is_raw);
    s.keys("ZQ");
    assert!(s.end().success());
    assert!(!copy.exists() && scratch_of(pid).is_empty());
}

#[test]
fn v26_a_file_renamed_by_a_command_keeps_the_cursor() {
    let mut s = with_a_list();
    std::thread::sleep(Duration::from_millis(300));
    // The list is read on the way back, before the watcher says anything.
    s.keys("2G:muda\r");
    s.shows("zeta");
    std::thread::sleep(Duration::from_millis(500));
    s.keys("dd");
    s.wait_for("the cut", |s| !s.home.join("d/a/zeta").exists());
    assert!(s.home.join("d/b/dos").exists() && s.home.join("d/c/tres").exists());
    s.keys("ZQ");
    assert!(s.end().success());
}

/// `~/d` with three files in three directories, and a command that lists them.
fn with_a_list() -> Session {
    let mut s = Session::ferruxe(&["."], |dir| {
        for name in ["a/uno", "b/dos", "c/tres"] {
            fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            fs::write(dir.join(name), name).unwrap();
        }
        let config = dir.parent().unwrap().join(".config/ferruxe");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("config.toml"),
            "[commands]\nlista = \"!printf '%%s\\n' c/tres nada a/uno b/dos %u\"\n\
             muda = \"!mv a/uno a/zeta\"\n",
        )
        .unwrap();
    });
    s.shows("a");
    s.keys(":lista\r");
    s.shows("3 ficheros");
    s.shows("tres");
    s
}

#[test]
fn v02_a_real_command_fills_a_list() {
    let mut s = with_a_list();
    s.shows("1 línea");
    s.keys("dd");
    let gone = s.home.join("d/c/tres");
    let end = Instant::now() + Duration::from_secs(10);
    while gone.exists() {
        assert!(Instant::now() < end, "not cut");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(s.home.join("d/a/uno").exists() && s.home.join("d/b/dos").exists());
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn v18_a_file_deleted_by_another_program_leaves_the_list() {
    let mut s = with_a_list();
    // The watch is set from another thread.
    std::thread::sleep(Duration::from_millis(300));
    let before = s.output().len();
    fs::remove_file(s.home.join("d/a/uno")).unwrap();
    // The row below takes its place, and no key was typed.
    s.wait_for("the next row", |s| s.output()[before..].contains("dos"));
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn v26_a_file_renamed_by_another_program_stays_in_the_list() {
    let mut s = with_a_list();
    // The watch is set from another thread.
    std::thread::sleep(Duration::from_millis(300));
    let before = s.output().len();
    fs::rename(s.home.join("d/a/uno"), s.home.join("d/a/zeta")).unwrap();
    // No key was typed.
    s.wait_for("the new name", |s| s.output()[before..].contains("zeta"));
    assert!(!s.output()[before..].contains("2 ficheros"));
    // Still the second row.
    s.keys("2Gdd");
    s.wait_for("the cut", |s| !s.home.join("d/a/zeta").exists());
    assert!(s.home.join("d/b/dos").exists() && s.home.join("d/c/tres").exists());
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn comparing_runs_in_its_own_thread() {
    let mut s = Session::ferruxe(&[".", "../e"], |dir| {
        let other = dir.parent().unwrap().join("e");
        fs::create_dir(&other).unwrap();
        fs::write(dir.join("uno"), "1").unwrap();
        fs::write(other.join("dos"), "2").unwrap();
    });
    s.shows("uno");
    s.shows("dos");
    s.keys(":compare\r");
    s.shows("diferencias");
    s.keys("qZQ");
    assert!(s.end().success());
}

/// `d` and another directory, with the limit in `d` and whatever else.
fn confined(dir: &Path, more: &str) {
    two_files(dir);
    let top = dir.parent().unwrap();
    fs::create_dir(top.join("fuera")).unwrap();
    fs::write(top.join("fuera/ajeno"), "ajeno").unwrap();
    configure(dir, &format!("[behavior]\nconfine = {dir:?}\n{more}"));
}

#[test]
fn t10_the_program_opens_in_the_limit() {
    // As arguments.
    let mut s = Session::ferruxe(&["../fuera", "sub"], |dir| confined(dir, ""));
    s.shows("segundo");
    s.shows("El panel pasa al límite");
    s.keys(":cd ../fuera\r");
    s.shows("Fuera del límite");
    s.keys("ZQ");
    assert!(s.end().success());
    assert!(!s.output().contains("ajeno"));
    // The current directory, that is above, and then the session.
    let ferruxe = env!("CARGO_BIN_EXE_ferruxe");
    let mut s = Session::start(
        Path::new("/bin/sh"),
        &[
            "-c",
            &format!(
                "cd ../fuera && {ferruxe} && cat ../.local/state/ferruxe/state.toml && \
                 printf '[behavior]\\n' > ../.config/ferruxe/config.toml && {ferruxe} && \
                 echo confine = \\\"$HOME/d\\\" >> ../.config/ferruxe/config.toml && \
                 {ferruxe} --cwd-file ../cwd",
            ),
        ],
        |dir| confined(dir, ""),
    );
    s.shows("segundo");
    s.keys("ZZ");
    // Without the limit it can go out, and that is what is saved.
    s.wait_for("the second time", |s| {
        s.output().matches("\x1b[?1049h").count() == 2 && s.is_raw()
    });
    s.keys(":cd ../fuera\r");
    s.shows("ajeno");
    s.keys("ZZ");
    s.wait_for("the third time", |s| {
        s.output().matches("\x1b[?1049h").count() == 3 && s.is_raw()
    });
    s.wait_for("the limit", |s| {
        s.output().matches("El panel pasa al límite").count() >= 2
    });
    s.keys("ZZ");
    assert!(s.end().success());
    let cwd = fs::read(s.home.join("cwd")).unwrap();
    assert_eq!(OsStr::from_bytes(&cwd), s.home.join("d").as_os_str());
}

#[test]
fn t11_a_wrong_limit_does_not_open_the_program() {
    for value in [
        "\"~\"",
        "\"~/\"",
        "\"$HOME\"",
        "\"x\"",
        "\"./x\"",
        "\"/usr/..\"",
        "\"\"",
        "\"/etc/passwd\"",
        "\"/no/existe\"",
        "7",
        "\"/sin cerrar",
    ] {
        let mut s = Session::ferruxe(&[], |dir| {
            two_files(dir);
            configure(dir, &format!("\n[behavior]\nconfine = {value}\n"));
        });
        assert_eq!(s.end().code(), Some(1), "{value}: {}", s.output());
        s.shows("readlink -f");
        let output = s.output();
        assert!(!output.contains("\x1b[?1049h"), "{value}: {output}");
        let place = format!(
            "{}:3: ",
            s.home.join(".config/ferruxe/config.toml").display()
        );
        assert!(output.contains(&place), "{value}: {output}");
        assert!(!s.is_raw());
    }
}

#[test]
fn t11_the_limit_works_without_a_home() {
    let ferruxe = env!("CARGO_BIN_EXE_ferruxe");
    let command = format!("unset HOME; exec {ferruxe} --config ../.config/ferruxe/config.toml");
    let mut s = Session::start(Path::new("/bin/sh"), &["-c", &command], |dir| {
        confined(dir, "");
    });
    s.shows("segundo");
    s.keys("h");
    s.shows("Fuera del límite");
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn t11_the_limit_is_set_and_removed_by_saving_the_file() {
    let mut s = Session::ferruxe(&["../fuera"], |dir| {
        confined(dir, "");
        configure(dir, "");
    });
    s.shows("ajeno");
    // The watch is set from another thread.
    std::thread::sleep(Duration::from_millis(300));
    let file = s.home.join(".config/ferruxe/config.toml");
    let with = format!("[behavior]\nconfine = {:?}\n", s.home.join("d"));
    fs::write(&file, &with).unwrap();
    s.shows("El panel pasa al límite");
    s.shows("segundo");
    // A wrong one leaves the one that there was.
    fs::write(&file, "[behavior]\nconfine = \"~/fuera\"\n").unwrap();
    s.shows("Sigue el límite de antes");
    s.output.lock().unwrap().clear();
    s.keys(":cd ../fuera\r");
    s.shows("Fuera del límite");
    fs::write(&file, "").unwrap();
    s.shows("recargada");
    s.output.lock().unwrap().clear();
    s.keys(":cd ../fuera\r");
    s.shows("ajeno");
    s.keys("ZQ");
    assert!(s.end().success());
}

/// Its name, what writes the file and what comes after its path.
type Case = (&'static str, fn(&Path), &'static str);

/// Starts with a file of its own in `--config`, left there by `fill`.
fn asked(fill: impl FnOnce(&Path)) -> Session {
    Session::ferruxe(&["--config", "../propio.toml"], |dir| {
        two_files(dir);
        fill(&dir.join("../propio.toml"));
    })
}

#[test]
fn f01_a_file_of_config_that_cannot_be_used_does_not_open_the_program() {
    let unreadable = |file: &Path| {
        fs::write(file, "").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o0)).unwrap();
    };
    let cases: [Case; 7] = [
        ("missing", |_| (), ": no existe"),
        ("unreadable", unreadable, ": permiso denegado"),
        (
            "a directory",
            |file| fs::create_dir(file).unwrap(),
            ": es un directorio",
        ),
        (
            "not text",
            |file| fs::write(file, b"\xff\xfe[ui]").unwrap(),
            ": ",
        ),
        (
            "syntax",
            |file| fs::write(file, "[ui]\nview = \"dual\"\n= 3\n").unwrap(),
            ":3: ",
        ),
        (
            "a key twice",
            |file| fs::write(file, "[ui]\nscrolloff = 1\nscrolloff = 2\n").unwrap(),
            ":3: ",
        ),
        // There is a wrong value before, but it is not what stops it.
        (
            "no value",
            |file| fs::write(file, "[ui]\nzz = 1\nview = \n").unwrap(),
            ":3: ",
        ),
    ];
    for (name, fill, why) in cases {
        let mut s = asked(fill);
        assert_eq!(s.end().code(), Some(1), "{name}: {}", s.output());
        s.shows("No se puede usar el fichero de --config");
        let output = s.output();
        assert!(!output.contains("\x1b[?1049h"), "{name}: {output}");
        let place = format!("{}{why}", s.home.join("propio.toml").display());
        assert!(output.contains(&place), "{name}: {output}");
        assert!(!s.is_raw());
    }
}

#[test]
fn f02_a_wrong_value_in_the_file_of_config_only_warns() {
    let mut s = asked(|file| fs::write(file, "[ui]\nview = 5\n").unwrap());
    s.shows("segundo");
    s.shows("propio.toml:2:");
    s.keys("ZQ");
    assert!(s.end().success());
    // Its theme is another file.
    let mut s = asked(|file| {
        fs::write(file, "[ui]\ntheme = \"roto\"\n").unwrap();
        let themes = file.parent().unwrap().join("themes");
        fs::create_dir(&themes).unwrap();
        fs::write(themes.join("roto.toml"), "= 3\n").unwrap();
    });
    s.shows("segundo");
    s.shows("themes/roto.toml:1:");
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn f03_the_usual_file_warns_and_the_program_opens() {
    let usual = |fill: fn(&Path)| {
        Session::ferruxe(&[], |dir| {
            two_files(dir);
            configure(dir, "");
            fill(&dir.join("../.config/ferruxe/config.toml"));
        })
    };
    let unreadable = |file: &Path| {
        fs::set_permissions(file, fs::Permissions::from_mode(0o0)).unwrap();
    };
    let nowhere = |file: &Path| {
        fs::remove_file(file).unwrap();
        std::os::unix::fs::symlink("/no/existe", file).unwrap();
    };
    for (fill, why) in [
        (unreadable as fn(&Path), "permiso denegado"),
        (nowhere, "no existe"),
    ] {
        let mut s = usual(fill);
        s.shows("segundo");
        s.shows(&format!("config.toml: {why}. Se usan los valores"));
        s.keys("ZQ");
        assert!(s.end().success());
    }
    let mut s = usual(|file| fs::write(file, "[ui]\n= 3\n").unwrap());
    s.shows("segundo");
    s.shows("config.toml:2:");
    s.keys("ZQ");
    assert!(s.end().success());
    // Without a file there is nothing to say.
    let mut s = usual(|file| fs::remove_file(file).unwrap());
    s.shows("segundo");
    s.keys("ZQ");
    assert!(s.end().success());
    assert!(!s.output().contains("Se usan"), "{}", s.output());
}

#[test]
fn f04_once_open_the_file_of_config_can_break_or_go_away() {
    let mut s = Session::ferruxe(&["--config", "../propio.toml"], |dir| {
        confined(dir, "");
        let text = format!("[behavior]\nconfine = {dir:?}\n");
        fs::write(dir.join("../propio.toml"), text).unwrap();
    });
    s.shows("segundo");
    // The watch is set from another thread.
    std::thread::sleep(Duration::from_millis(300));
    let file = s.home.join("propio.toml");
    fs::remove_file(&file).unwrap();
    s.shows("propio.toml: no existe");
    // The limit was in it, and it stays.
    s.keys(":cd ../fuera\r");
    s.shows("Fuera del límite");
    fs::write(&file, "[ui]\n= 3\n").unwrap();
    s.shows("propio.toml:2:");
    s.keys("ZQ");
    assert!(s.end().success());
}

#[test]
fn f05_the_importer_writes_a_file_of_config_that_was_not_there() {
    let mut s = Session::ferruxe(
        &[
            "import-vifmrc",
            "../vifmrc",
            "--write",
            "--config",
            "../propio.toml",
        ],
        |dir| fs::write(dir.join("../vifmrc"), "set number\n").unwrap(),
    );
    assert!(s.end().success(), "{}", s.output());
    assert!(s.home.join("propio.toml").exists());
}

#[test]
fn f06_what_is_wrong_is_said_in_the_language_of_the_user() {
    let cases: [Case; 6] = [
        (
            "bytes",
            |file| fs::write(file, b"\xff\xfe[ui]").unwrap(),
            ": no es texto UTF-8",
        ),
        (
            "a loop",
            |file| std::os::unix::fs::symlink(file, file).unwrap(),
            ": enlaces simbólicos en círculo",
        ),
        (
            "an equals sign",
            |file| fs::write(file, "[ui]\nview = = 3\n").unwrap(),
            ":2: sobra un «=»",
        ),
        (
            "twice",
            |file| fs::write(file, "[ui]\n[ui]\n").unwrap(),
            ":2: ya está definida más arriba",
        ),
        (
            "without quotes",
            |file| fs::write(file, "[ui]\nview = dual\n").unwrap(),
            ":2: falta el valor, o es un texto sin comillas",
        ),
        (
            "without an end",
            |file| fs::write(file, "[ui]\nmiller = [1, 2\n").unwrap(),
            ": falta cerrar un corchete o una llave",
        ),
    ];
    for (name, fill, why) in cases {
        let mut s = asked(fill);
        assert_eq!(s.end().code(), Some(1), "{name}: {}", s.output());
        s.shows(why);
        assert!(
            s.output().trim_end().ends_with(why),
            "{name}: {}",
            s.output()
        );
    }
}
