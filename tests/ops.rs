//! The copy engine against real file systems: `/tmp` and `/dev/shm` are two.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, FileTimes};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use ferruxe::i18n::{Lang, Text};
use ferruxe::ops::{
    Answer, Choice, Control, Engine, Event, Item, JobState, Journal, Mode, Queue, Real, Report,
    Request, Stat, Step, Sys, Trash,
};
use rustix::fs::{CWD, FileType, XattrFlags, mknodat, setxattr};
use rustix::io::Errno;
use tempfile::TempDir;

struct Place {
    tmp: TempDir,
    /// Another file system.
    shm: TempDir,
    engine: Engine,
}

impl Drop for Place {
    /// Opens the read-only directories, or the temporary ones would stay.
    fn drop(&mut self) {
        let mut stack = vec![self.tmp.path().to_path_buf(), self.shm.path().to_path_buf()];
        while let Some(dir) = stack.pop() {
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push(entry.path());
                }
            }
        }
    }
}

impl Place {
    fn new() -> Self {
        Self::with(Real)
    }

    fn with(sys: impl Sys + 'static) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let shm = tempfile::tempdir_in("/dev/shm").unwrap();
        let trash = Trash::new(tmp.path().join("Trash")).with_ceiling(shm.path().into());
        assert_ne!(
            Stat::of(tmp.path()).unwrap().dev,
            Stat::of(shm.path()).unwrap().dev,
            "these tests need two file systems"
        );
        Self {
            engine: Engine {
                sys: Arc::new(sys),
                trash,
                threads: 4,
            },
            tmp,
            shm,
        }
    }

    fn dir(&self, name: &str) -> PathBuf {
        let dir = self.tmp.path().join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn far(&self, name: &str) -> PathBuf {
        let dir = self.shm.path().join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run(&self, request: Request) -> Report {
        self.engine.run(&request, &Control::default())
    }

    fn transfer(&self, mode: Mode, from: &[&Path], dir: &Path) -> Report {
        self.run(items(mode, from, dir))
    }

    /// Answers every conflict the same way.
    fn decide(&self, mode: Mode, from: &[&Path], dir: &Path, choice: Choice) -> Report {
        let control = Control::default();
        control.answer(Answer {
            conflict: 0,
            choice,
            all: true,
        });
        self.engine.run(&items(mode, from, dir), &control)
    }

    fn undo(&self, report: &Report) -> Report {
        self.run(Request::Invert(Journal {
            title: Text::raw(""),
            steps: report.steps.clone(),
        }))
    }
}

fn items(mode: Mode, from: &[&Path], dir: &Path) -> Request {
    Request::Transfer(
        from.iter()
            .map(|from| Item {
                from: from.to_path_buf(),
                to: dir.join(from.file_name().unwrap()),
                mode,
            })
            .collect(),
    )
}

fn es(text: &Text) -> String {
    Lang::Es.catalog().text(text)
}

fn no_errors(report: &Report) {
    assert_eq!(report.errors, []);
    assert_eq!(report.warnings, Vec::<Text>::new());
}

/// Everything that a copy must keep, by relative path.
fn describe(root: &Path) -> BTreeMap<PathBuf, String> {
    let mut out = BTreeMap::new();
    let mut links: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        let relative = path.strip_prefix(root).unwrap().to_path_buf();
        let m = fs::symlink_metadata(&path).unwrap();
        let mut text = format!(
            "{:o} {}:{} {}.{}",
            m.mode(),
            m.uid(),
            m.gid(),
            m.mtime(),
            m.mtime_nsec()
        );
        if m.is_dir() {
            stack.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else {
            text.push_str(&format!(" {} enlaces={}", m.len(), m.nlink()));
            if m.is_file() {
                text.push_str(&format!(" {:?}", hash(&fs::read(&path).unwrap())));
                if m.nlink() > 1 {
                    links.entry(m.ino()).or_default().push(relative.clone());
                }
            } else if m.is_symlink() {
                text.push_str(&format!(" -> {:?}", fs::read_link(&path).unwrap()));
            }
        }
        let mut list = vec![0; 4096];
        let n = rustix::fs::llistxattr(&path, &mut list).unwrap_or(0);
        for name in list[..n].split(|&b| b == 0).filter(|n| !n.is_empty()) {
            let mut value = vec![0; 4096];
            let n = rustix::fs::lgetxattr(&path, OsStr::from_bytes(name), &mut value).unwrap();
            let name = String::from_utf8_lossy(name);
            text.push_str(&format!(" {name}={:?}", &value[..n]));
        }
        out.insert(relative, text);
    }
    // Which names are the same file, whatever order the disk lists them in.
    for names in links.values() {
        let first = names.iter().min().unwrap().display().to_string();
        for name in names {
            out.get_mut(name).unwrap().push_str(&format!(" {first}"));
        }
    }
    out
}

fn hash(data: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

/// Temporaries that were left behind.
fn leftovers(dir: &Path) -> Vec<PathBuf> {
    describe(dir)
        .into_keys()
        .filter(|p| p.to_string_lossy().contains(".ferruxe-"))
        .collect()
}

fn date(path: &Path, seconds: u64, nanos: u32) {
    let time = SystemTime::UNIX_EPOCH + Duration::new(seconds, nanos);
    File::open(path)
        .unwrap()
        .set_times(FileTimes::new().set_accessed(time).set_modified(time))
        .unwrap();
}

/// A tree with one of everything.
fn everything(root: &Path) {
    fs::create_dir_all(root.join("sub/fondo")).unwrap();
    fs::write(root.join("texto"), "hola\n").unwrap();
    fs::write(root.join("vacio"), "").unwrap();
    fs::write(root.join("grande"), vec![7; 6 << 20]).unwrap();
    fs::write(root.join("sub/guion"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(root.join("sub/guion"), fs::Permissions::from_mode(0o4751)).unwrap();
    fs::hard_link(root.join("texto"), root.join("sub/duro")).unwrap();
    symlink("../texto", root.join("sub/simbolico")).unwrap();
    symlink("no existe", root.join("roto")).unwrap();
    mknodat(
        CWD,
        root.join("tuberia"),
        FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o640),
        0,
    )
    .unwrap();
    let sparse = File::create(root.join("disperso")).unwrap();
    sparse.write_all_at(b"en medio", 20 << 20).unwrap();
    sparse.set_len(50 << 20).unwrap();
    setxattr(
        root.join("texto"),
        "user.nota",
        b"\0valor\xff",
        XattrFlags::empty(),
    )
    .unwrap();
    setxattr(root.join("sub"), "user.dir", b"x", XattrFlags::empty()).unwrap();
    // u::rw- u:65534:r-- g::r-- m::r-- o::---
    let mut acl = 2u32.to_le_bytes().to_vec();
    for (tag, perm, id) in [
        (1u16, 6u16, u32::MAX),
        (2, 4, 65534),
        (4, 4, u32::MAX),
        (16, 4, u32::MAX),
        (32, 0, u32::MAX),
    ] {
        acl.extend(tag.to_le_bytes());
        acl.extend(perm.to_le_bytes());
        acl.extend(id.to_le_bytes());
    }
    setxattr(
        root.join("vacio"),
        "system.posix_acl_access",
        &acl,
        XattrFlags::empty(),
    )
    .unwrap();
    date(&root.join("texto"), 1_000_000_000, 123_456_789);
    // A read-only directory, dated last: what goes in changes its date.
    fs::write(root.join("sub/fondo/f"), "f").unwrap();
    fs::set_permissions(root.join("sub/fondo"), fs::Permissions::from_mode(0o555)).unwrap();
    for (i, dir) in ["sub/fondo", "sub", ""].iter().enumerate() {
        date(&root.join(dir), 1_100_000_000 + i as u64, 5);
    }
}

#[test]
fn c01_a_copy_is_identical() {
    /// Forces the plain copy.
    struct Plain;
    impl Sys for Plain {
        fn clone_file(&self, _: &File, _: &File) -> io::Result<()> {
            Err(Errno::OPNOTSUPP.into())
        }
        fn copy_range(&self, _: &File, _: &File, _: u64, _: usize) -> io::Result<usize> {
            // Some virtual file systems do this.
            Ok(0)
        }
    }
    for place in [Place::new(), Place::with(Plain)] {
        let from = place.dir("a").join("árbol");
        everything(&from);
        let expected = describe(&from);
        for to in [place.dir("b"), place.far("b")] {
            let report = place.transfer(Mode::Copy, &[&from], &to);
            no_errors(&report);
            assert_eq!(describe(&to.join("árbol")), expected);
            let sparse = fs::metadata(to.join("árbol/disperso")).unwrap();
            assert!(
                sparse.blocks() * 512 < 1 << 20,
                "{} blocks",
                sparse.blocks()
            );
            assert_eq!(leftovers(&to), Vec::<PathBuf>::new());
        }
        assert_eq!(describe(&from), expected, "the original is untouched");
    }
}

#[test]
fn c01_moving_between_file_systems_is_identical_and_comes_back() {
    let place = Place::new();
    let from = place.dir("a").join("árbol");
    everything(&from);
    let expected = describe(&from);
    let to = place.far("b");
    let report = place.transfer(Mode::Move, &[&from], &to);
    no_errors(&report);
    assert_eq!(describe(&to.join("árbol")), expected);
    assert!(!from.exists());
    let undone = place.undo(&report);
    no_errors(&undone);
    assert_eq!(describe(&from), expected);
    assert!(!to.join("árbol").exists());
}

#[test]
fn moving_opens_only_the_read_only_directories_of_the_user() {
    /// Everything belongs to somebody else.
    struct Stranger;
    impl Sys for Stranger {
        fn user(&self) -> u32 {
            rustix::process::geteuid().as_raw() + 1
        }
    }
    let place = Place::with(Stranger);
    let from = place.dir("a").join("t");
    everything(&from);
    let before = describe(&from);
    let to = place.far("b");
    let report = place.transfer(Mode::Move, &[&from], &to);
    assert_eq!(report.errors, []);
    assert_eq!(report.warnings.len(), 1);
    assert!(es(&report.warnings[0]).contains("sub/fondo: no tienes permiso"));
    assert_eq!(describe(&from), before, "whole, permissions included");
    assert_eq!(describe(&to.join("t")), before, "and so is the copy");
    // It was a copy after all, and is undone as one.
    assert!(matches!(report.steps[..], [Step::Create { .. }]));

    // The directory that holds the tree is not part of what is moved.
    let place = Place::new();
    let holder = place.dir("a");
    let from = holder.join("t");
    everything(&from);
    let before = describe(&from);
    fs::set_permissions(&holder, fs::Permissions::from_mode(0o555)).unwrap();
    let report = place.transfer(Mode::Move, &[&from], &place.far("b"));
    let after = describe(&from);
    fs::set_permissions(&holder, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(after, before);
}

#[test]
fn c02_killing_the_copy_leaves_nothing_under_the_final_name() {
    let place = Place::new();
    let from = place.dir("a").join("grande");
    fs::write(&from, vec![1; 20 << 20]).unwrap();
    let tree = place.dir("a/arbol");
    fs::write(tree.join("f"), vec![2; 20 << 20]).unwrap();
    let program = std::env::current_exe().unwrap();
    let program = program.ancestors().nth(2).unwrap().join("examples/copy");
    for (source, name) in [(&from, "grande"), (&tree, "arbol")] {
        for mode in ["--threads", "--move"] {
            let to = place.far(&format!("b{mode}{name}"));
            let mut command = Command::new(&program);
            // `--threads 4` is only there to have a harmless option.
            command.arg(mode);
            if mode == "--threads" {
                command.arg("4");
            }
            let mut child = command
                .args(["--slow", "50"])
                .args([source.as_os_str(), to.as_os_str()])
                .arg(place.dir("Trash"))
                .spawn()
                .unwrap();
            let start = Instant::now();
            // Something was written, under a name that is not the final one.
            while leftovers(&to).is_empty() {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(120));
            child.kill().unwrap();
            assert!(!child.wait().unwrap().success(), "it finished too soon");
            assert!(!to.join(name).exists());
        }
    }
    assert_eq!(fs::read(&from).unwrap(), vec![1; 20 << 20]);
    assert_eq!(fs::read(tree.join("f")).unwrap(), vec![2; 20 << 20]);
}

#[test]
fn c03_a_move_that_cannot_reach_the_disk_keeps_the_original() {
    struct NoSync;
    impl Sys for NoSync {
        fn sync(&self, _: &File) -> io::Result<()> {
            Err(Errno::IO.into())
        }
        fn sync_fs(&self, _: &File) -> io::Result<()> {
            Err(Errno::IO.into())
        }
    }
    let place = Place::with(NoSync);
    let from = place.dir("a");
    fs::write(from.join("f"), "datos").unwrap();
    fs::create_dir(from.join("d")).unwrap();
    fs::write(from.join("d/g"), "más").unwrap();
    let to = place.far("b");
    let report = place.transfer(Mode::Move, &[&from.join("f"), &from.join("d")], &to);
    assert!(report.failed > 0);
    assert_eq!(fs::read(from.join("f")).unwrap(), b"datos");
    assert_eq!(fs::read(from.join("d/g")).unwrap(), "más".as_bytes());
    assert_eq!(leftovers(&to), Vec::<PathBuf>::new());
}

#[test]
fn a_source_that_changes_while_it_moves_is_kept() {
    /// Writes to the source once its copy is done.
    struct Meddler(PathBuf);
    impl Sys for Meddler {
        fn sync(&self, file: &File) -> io::Result<()> {
            if file.metadata()?.is_file() {
                fs::write(&self.0, "versión nueva")?;
            }
            Ok(())
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let from = tmp.path().join("f");
    fs::write(&from, "vieja").unwrap();
    let place = Place::with(Meddler(from.clone()));
    let report = place.transfer(Mode::Move, &[&from], &place.far("b"));
    assert!(es(&report.warnings[0]).contains("se conserva el original"));
    assert_eq!(fs::read_to_string(&from).unwrap(), "versión nueva");
}

#[test]
fn c04_a_full_disk_stops_that_file_and_not_the_rest() {
    /// No room for anything larger than 1 MB.
    struct Full;
    impl Sys for Full {
        fn write(&self, to: &File, data: &[u8], offset: u64) -> io::Result<()> {
            if offset + data.len() as u64 > 1 << 20 {
                return Err(Errno::NOSPC.into());
            }
            to.write_all_at(data, offset)
        }
    }
    let place = Place::with(Full);
    let from = place.dir("a");
    fs::write(from.join("grande"), vec![1; 3 << 20]).unwrap();
    fs::create_dir(from.join("d")).unwrap();
    fs::write(from.join("d/grande"), vec![1; 3 << 20]).unwrap();
    fs::write(from.join("d/chico"), "x").unwrap();
    fs::write(from.join("ultimo"), "cabe").unwrap();
    let to = place.far("b");
    let sources = ["grande", "d", "ultimo"].map(|n| from.join(n));
    let sources: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    let report = place.transfer(Mode::Copy, &sources, &to);
    assert_eq!(report.failed, 2);
    assert!(
        report
            .errors
            .iter()
            .all(|(_, e)| *e == Text::new("error-no-space"))
    );
    let names: Vec<OsString> = fs::read_dir(&to)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["ultimo"], "no temporaries and no halves");
}

/// Room taken for a moment by another file of the same batch is no reason to
/// give up on one that fits.
#[test]
fn c04_a_file_that_fits_is_tried_again_alone() {
    /// The first write finds the disk full.
    struct Once(AtomicBool);
    impl Sys for Once {
        fn write(&self, to: &File, data: &[u8], offset: u64) -> io::Result<()> {
            if !self.0.swap(true, Ordering::Relaxed) {
                return Err(Errno::NOSPC.into());
            }
            to.write_all_at(data, offset)
        }
        fn clone_file(&self, _: &File, _: &File) -> io::Result<()> {
            Err(Errno::OPNOTSUPP.into())
        }
        fn copy_range(&self, _: &File, _: &File, _: u64, _: usize) -> io::Result<usize> {
            Err(Errno::OPNOTSUPP.into())
        }
    }
    let place = Place::with(Once(AtomicBool::new(false)));
    let from = place.dir("a");
    fs::write(from.join("chico"), "cabe").unwrap();
    let to = place.far("b");
    let report = place.transfer(Mode::Move, &[&from.join("chico")], &to);
    no_errors(&report);
    assert_eq!(report.done, 1);
    assert_eq!(fs::read(to.join("chico")).unwrap(), b"cabe");
    assert!(!from.join("chico").exists());
    assert_eq!(fs::read_dir(&to).unwrap().count(), 1, "no temporaries");
}

/// `cargo test --test ops -- --ignored`: needs user namespaces.
#[test]
#[ignore = "monta un tmpfs en un espacio de nombres propio"]
fn c04_c10_with_a_real_small_disk() {
    let place = Place::new();
    let from = place.dir("a");
    fs::write(from.join("grande"), vec![1; 5 << 20]).unwrap();
    fs::write(from.join("ultimo"), "cabe").unwrap();
    let program = std::env::current_exe().unwrap();
    let program = program.ancestors().nth(2).unwrap().join("examples/copy");
    let script = r#"
        set -e
        mkdir disco && mount -t tmpfs -o size=2m tmpfs disco
        "$0" a/grande a/ultimo "$PWD/disco" "$PWD/Trash" && exit 1
        ls -A disco
        echo otro > a/ultimo2 && mv a/ultimo2 a/x && cp a/x disco/ultimo
        rm -r a/x
    "#;
    let output = Command::new("unshare")
        .args(["-Urm", "sh", "-c", script])
        .arg(program)
        .current_dir(place.tmp.path())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}{errors}");
    assert!(errors.contains("no queda espacio"), "{errors}");
    assert_eq!(text, "1 hechos, 1 fallos\nultimo\n");
}

#[test]
fn c05_a_directory_does_not_go_into_itself() {
    let place = Place::new();
    let a = place.dir("a");
    fs::create_dir(a.join("b")).unwrap();
    symlink(a.join("b"), place.tmp.path().join("atajo")).unwrap();
    let before = describe(place.tmp.path());
    for mode in [Mode::Copy, Mode::Move] {
        for to in [a.clone(), a.join("b"), place.tmp.path().join("atajo")] {
            let report = place.transfer(mode, &[&a], &to);
            assert_eq!(report.failed, 1, "{to:?}");
            assert_eq!(report.steps, []);
        }
    }
    assert_eq!(describe(place.tmp.path()), before);
}

#[test]
fn a_file_is_never_copied_over_itself() {
    let place = Place::new();
    let dir = place.dir("a");
    let file = dir.join("foto.tar.gz");
    fs::write(&file, "x").unwrap();
    let control = Arc::new(Control::default());
    let request = items(Mode::Copy, &[&file], &dir);
    let (engine, other) = (place.engine.clone(), control.clone());
    let job = std::thread::spawn(move || engine.run(&request, &other));
    while !control.is_waiting() {
        std::thread::sleep(Duration::from_millis(2));
    }
    let conflict = control.conflicts()[0].clone();
    assert!(conflict.same_file() && !conflict.allows(Choice::Overwrite));
    for choice in [Choice::Overwrite, Choice::Rename] {
        control.answer(Answer {
            conflict: conflict.id,
            choice,
            all: false,
        });
    }
    let report = job.join().unwrap();
    no_errors(&report);
    assert_eq!(fs::read(&file).unwrap(), b"x");
    assert_eq!(fs::read(dir.join("foto (2).tar.gz")).unwrap(), b"x");
}

#[test]
fn c06_one_unreadable_file_does_not_stop_the_other_999() {
    let place = Place::new();
    let from = place.dir("a/mil");
    for i in 0..1000 {
        fs::write(from.join(format!("f{i}")), i.to_string()).unwrap();
    }
    fs::set_permissions(from.join("f500"), fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(from.join("f500")).is_ok() {
        eprintln!("root reads everything: nothing to test");
        return;
    }
    // As a directory, and as a thousand files of their own.
    let report = place.transfer(Mode::Copy, &[&from], &place.dir("b"));
    let files: Vec<PathBuf> = (0..1000).map(|i| from.join(format!("f{i}"))).collect();
    let files: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let each = place.transfer(Mode::Copy, &files, &place.far("c"));
    for (report, dir) in [(report, "b/mil"), (each, "")] {
        assert_eq!(report.failed, 1);
        assert_eq!(report.errors[0], (from.join("f500"), "error-access".into()));
        let dir = if dir.is_empty() {
            place.far("c")
        } else {
            place.dir(dir)
        };
        assert_eq!(fs::read_dir(dir).unwrap().count(), 999);
    }
    // Moving it keeps the original whole.
    let report = place.transfer(Mode::Move, &[&from], &place.far("d"));
    assert_eq!(report.failed, 1);
    assert_eq!(fs::read_dir(&from).unwrap().count(), 1000);
}

#[test]
fn c07_undoing_an_overwrite_brings_back_what_was_there() {
    let place = Place::new();
    for mode in [Mode::Copy, Mode::Move] {
        for to in [place.dir("b"), place.far("b")] {
            let from = place.dir("a").join("f");
            fs::write(&from, "nuevo").unwrap();
            fs::write(to.join("f"), "viejo").unwrap();
            let report = place.decide(mode, &[&from], &to, Choice::Overwrite);
            no_errors(&report);
            assert_eq!(fs::read(to.join("f")).unwrap(), b"nuevo");
            let undone = place.undo(&report);
            no_errors(&undone);
            assert_eq!(fs::read(to.join("f")).unwrap(), b"viejo");
            assert_eq!(fs::read(&from).unwrap(), b"nuevo");
            // And redoing is undoing that.
            let redone = place.undo(&undone);
            no_errors(&redone);
            assert_eq!(fs::read(to.join("f")).unwrap(), b"nuevo");
            assert_eq!(from.exists(), mode == Mode::Copy);
            fs::remove_file(to.join("f")).unwrap();
        }
    }
}

#[test]
fn conflicts_wait_while_the_rest_goes_on() {
    let place = Place::new();
    let (from, to) = (place.dir("a"), place.dir("b"));
    for name in ["f1", "f2", "f3", "f4"] {
        fs::write(from.join(name), "nuevo").unwrap();
    }
    for name in ["f1", "f3"] {
        fs::write(to.join(name), "viejo").unwrap();
    }
    let control = Arc::new(Control::default());
    let sources: Vec<PathBuf> = (1..=4).map(|i| from.join(format!("f{i}"))).collect();
    let sources: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    let request = items(Mode::Copy, &sources, &to);
    let (engine, other) = (place.engine.clone(), control.clone());
    let job = std::thread::spawn(move || engine.run(&request, &other));
    while !control.is_waiting() {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(to.join("f2").exists() && to.join("f4").exists());
    let conflicts = control.conflicts();
    assert_eq!(conflicts.len(), 2);
    control.answer(Answer {
        conflict: conflicts[0].id,
        choice: Choice::Rename,
        all: false,
    });
    control.answer(Answer {
        conflict: conflicts[1].id,
        choice: Choice::Skip,
        all: true,
    });
    let report = job.join().unwrap();
    no_errors(&report);
    assert_eq!((report.done, report.skipped), (3, 1));
    assert_eq!(fs::read(to.join("f1")).unwrap(), b"viejo");
    assert_eq!(fs::read(to.join("f1 (2)")).unwrap(), b"nuevo");
    assert_eq!(fs::read(to.join("f3")).unwrap(), b"viejo");
}

#[test]
fn directories_merge_and_unmerge() {
    let place = Place::new();
    for (mode, to) in [
        (Mode::Copy, place.dir("b")),
        (Mode::Move, place.dir("c")),
        (Mode::Move, place.far("c")),
    ] {
        let from = place.dir("a/d");
        fs::create_dir_all(from.join("sub")).unwrap();
        fs::write(from.join("sub/uno"), "1").unwrap();
        fs::write(from.join("dos"), "2").unwrap();
        fs::create_dir_all(to.join("d/sub")).unwrap();
        fs::write(to.join("d/sub/tres"), "3").unwrap();
        let before = describe(&from);
        let report = place.decide(mode, &[&from], &to, Choice::Merge);
        no_errors(&report);
        let names: Vec<PathBuf> = describe(&to.join("d")).into_keys().collect();
        let expected = ["", "dos", "sub", "sub/tres", "sub/uno"];
        assert_eq!(names, expected.map(PathBuf::from));
        assert_eq!(from.exists(), mode == Mode::Copy);
        no_errors(&place.undo(&report));
        let names: Vec<PathBuf> = describe(&to.join("d")).into_keys().collect();
        assert_eq!(names, ["", "sub", "sub/tres"].map(PathBuf::from));
        let after: Vec<PathBuf> = describe(&from).into_keys().collect();
        assert_eq!(after, before.into_keys().collect::<Vec<_>>());
    }
}

#[test]
fn the_newest_wins_when_asked() {
    let place = Place::new();
    let (from, to) = (place.dir("a"), place.dir("b"));
    for (name, ours, theirs) in [("x", 10, 20), ("y", 20, 10)] {
        fs::write(from.join(name), "de a").unwrap();
        fs::write(to.join(name), "de b").unwrap();
        date(&from.join(name), ours, 0);
        date(&to.join(name), theirs, 0);
    }
    let sources = [from.join("x"), from.join("y")];
    let report = place.decide(Mode::Copy, &[&sources[0], &sources[1]], &to, Choice::Newest);
    assert_eq!((report.done, report.skipped), (1, 1));
    assert_eq!(fs::read(to.join("x")).unwrap(), b"de b");
    assert_eq!(fs::read(to.join("y")).unwrap(), b"de a");
}

#[test]
fn a_directory_that_holds_the_source_is_not_overwritten() {
    let place = Place::new();
    let source = place.dir("a/b/a");
    fs::write(source.join("f"), "x").unwrap();
    let report = place.decide(Mode::Move, &[&source], place.tmp.path(), Choice::Overwrite);
    assert_eq!(report.failed, 1);
    assert!(source.join("f").exists());
}

#[test]
fn c08_pause_resume_and_cancel_answer_quickly() {
    struct Plain;
    impl Sys for Plain {
        fn write(&self, to: &File, data: &[u8], offset: u64) -> io::Result<()> {
            // A disk of some 200 MB/s.
            std::thread::sleep(Duration::from_millis(5));
            to.write_all_at(data, offset)
        }
    }
    let place = Place::with(Plain);
    let from = place.dir("a").join("f");
    File::create(&from).unwrap().set_len(0).unwrap();
    fs::write(&from, vec![3; 200 << 20]).unwrap();
    let to = place.far("b");
    let control = Arc::new(Control::default());
    let request = items(Mode::Copy, &[&from], &to);
    let (engine, other) = (place.engine.clone(), control.clone());
    let job = std::thread::spawn(move || engine.run(&request, &other));
    let limit = Duration::from_millis(200);
    let start = Instant::now();
    while control.progress().bytes == 0 {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }

    control.set_paused(true);
    std::thread::sleep(limit);
    let stopped = control.progress().bytes;
    std::thread::sleep(limit);
    assert_eq!(control.progress().bytes, stopped, "it goes on while paused");
    assert!(stopped < 200 << 20, "it had finished already");

    control.set_paused(false);
    std::thread::sleep(limit);
    assert!(control.progress().bytes > stopped, "it does not resume");

    control.set_paused(true);
    let start = Instant::now();
    control.cancel();
    let report = job.join().unwrap();
    assert!(start.elapsed() < limit, "{:?}", start.elapsed());
    assert!(report.cancelled);
    assert_eq!(fs::read_dir(&to).unwrap().count(), 0);
}

fn odd_names() -> Vec<OsString> {
    [
        &b"salto\nde l\xc3\xadnea"[..],
        b" espacios  ",
        b"100%s %c",
        b"-rf",
        b"\xff\xfe\x80",
        b"; rm -rf ~",
        b"\x1b[31m",
        b"*",
    ]
    .iter()
    .map(|n| OsStr::from_bytes(n).to_os_string())
    .collect()
}

#[test]
fn c09_any_name_can_be_copied_renamed_and_deleted() {
    let place = Place::new();
    let from = place.dir("a");
    let paths: Vec<PathBuf> = odd_names().iter().map(|n| from.join(n)).collect();
    for path in &paths {
        fs::write(path, path.as_os_str().as_bytes()).unwrap();
    }
    let sources: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    for to in [place.dir("b"), place.far("b")] {
        no_errors(&place.transfer(Mode::Copy, &sources, &to));
        for (i, name) in odd_names().iter().enumerate() {
            let copy = to.join(name);
            assert_eq!(fs::read(&copy).unwrap(), paths[i].as_os_str().as_bytes());
            let mut other = name.clone();
            other.push("\n-x");
            let renamed = place.run(Request::Rename {
                from: copy.clone(),
                to: to.join(&other),
            });
            no_errors(&renamed);
            assert!(!copy.exists());
            no_errors(&place.undo(&renamed));
            let trashed = place.run(Request::Trash(vec![copy.clone()]));
            no_errors(&trashed);
            assert!(!copy.exists());
            no_errors(&place.undo(&trashed));
            no_errors(&place.run(Request::Delete(vec![copy.clone()])));
            assert!(!copy.exists());
        }
    }
}

#[test]
fn c10_the_trash_of_another_mount_is_in_that_mount() {
    /// Fails if any data is copied.
    struct OnlyRename;
    impl Sys for OnlyRename {
        fn clone_file(&self, _: &File, _: &File) -> io::Result<()> {
            panic!("data copied");
        }
        fn write(&self, _: &File, _: &[u8], _: u64) -> io::Result<()> {
            panic!("data copied");
        }
    }
    let place = Place::with(OnlyRename);
    let file = place.far("sub").join("f");
    fs::write(&file, "x").unwrap();
    let inode = fs::metadata(&file).unwrap().ino();
    let report = place.run(Request::Trash(vec![file.clone()]));
    no_errors(&report);
    let moved = report.moved().next().unwrap();
    let uid = rustix::process::getuid().as_raw();
    let trash = place.shm.path().join(format!(".Trash-{uid}"));
    assert!(moved.trashed && moved.to.starts_with(&trash), "{moved:?}");
    assert_eq!(fs::metadata(&moved.to).unwrap().ino(), inode);
    let mode = fs::metadata(&trash).unwrap().mode();
    assert_eq!(mode & 0o777, 0o700, "only for its owner");
    let note = fs::read_to_string(trash.join("info/f.trashinfo")).unwrap();
    assert!(note.contains("\nPath=sub/f\n"), "{note}");
    no_errors(&place.undo(&report));
    assert_eq!(fs::read(&file).unwrap(), b"x");
    assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);

    // The shared directory is used only when nobody can cheat with it.
    let shared = place.shm.path().join(".Trash");
    fs::create_dir(&shared).unwrap();
    let place_of = |r: Report| r.moved().next().unwrap().to;
    let to = place_of(place.run(Request::Trash(vec![file.clone()])));
    assert!(
        to.starts_with(&trash),
        "without the sticky bit it is ignored"
    );
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).unwrap();
    fs::write(&file, "y").unwrap();
    let to = place_of(place.run(Request::Trash(vec![file])));
    assert!(to.starts_with(shared.join(uid.to_string())), "{to:?}");
}

#[test]
fn without_a_trash_nothing_is_deleted() {
    let place = Place::new();
    let dir = place.far("");
    fs::write(dir.join("f"), "x").unwrap();
    // A file where the trash should go.
    let uid = rustix::process::getuid().as_raw();
    fs::write(dir.join(format!(".Trash-{uid}")), "").unwrap();
    let report = place.run(Request::Trash(vec![dir.join("f")]));
    assert_eq!(report.no_trash, [dir.join("f")]);
    assert!(dir.join("f").exists());
    // Neither when overwriting.
    let from = place.dir("a").join("f");
    fs::write(&from, "nuevo").unwrap();
    let report = place.decide(Mode::Copy, &[&from], &dir, Choice::Overwrite);
    assert_eq!(report.failed, 1);
    assert_eq!(fs::read(dir.join("f")).unwrap(), b"x");
    assert_eq!(leftovers(&dir), Vec::<PathBuf>::new());
}

#[test]
fn undo_touches_nothing_if_anything_changed() {
    let place = Place::new();
    let from = place.dir("a/d");
    fs::create_dir(from.join("s")).unwrap();
    fs::write(from.join("s/f"), "x").unwrap();
    fs::write(from.join("g"), "x").unwrap();

    let copied = place.transfer(Mode::Copy, &[&from], &place.dir("b"));
    std::thread::sleep(Duration::from_millis(20));
    fs::write(place.dir("b/d").join("s/f"), "trabajo nuevo").unwrap();
    let undone = place.undo(&copied);
    assert!(
        es(&undone.errors[0].1).contains("ha cambiado"),
        "{undone:?}"
    );
    assert!(place.dir("b/d").join("s/f").exists());

    let trashed = place.run(Request::Trash(vec![from.join("g"), from.join("s")]));
    fs::write(from.join("g"), "otro").unwrap();
    let undone = place.undo(&trashed);
    assert!(
        es(&undone.errors[0].1).contains("vuelve a existir"),
        "{undone:?}"
    );
    assert!(!from.join("s").exists(), "all or nothing");
    fs::remove_file(from.join("g")).unwrap();
    no_errors(&place.undo(&trashed));
    assert!(from.join("s/f").exists());
}

#[test]
fn a_chain_of_operations_comes_undone_and_done_again() {
    let place = Place::new();
    let (a, b) = (place.dir("a"), place.far("b"));
    everything(&a.join("t"));
    let start = describe(&a);
    let trashed = place.run(Request::Trash(vec![a.join("t")]));
    let there = trashed.moved().next().unwrap().to;
    // `dd` here and `p` in another file system.
    let put = place.run(Request::Transfer(vec![Item {
        from: there,
        to: b.join("t"),
        mode: Mode::Move,
    }]));
    no_errors(&put);
    let end = describe(&b);
    let renamed = place.run(Request::Rename {
        from: b.join("t"),
        to: b.join("u"),
    });
    let journal = |report: Report| Journal {
        title: Text::raw(""),
        steps: report.steps,
    };
    let mut done: Vec<Journal> = [trashed, put, renamed].map(journal).into();
    let mut undone = Vec::new();
    // From one pile to the other, as the interface does.
    let turn = |from: &mut Vec<Journal>, to: &mut Vec<Journal>| {
        let old = from.pop().unwrap();
        let report = place.run(Request::Invert(old.clone()));
        no_errors(&report);
        let renewed = old.renewed(&report.steps);
        from.iter_mut()
            .chain(to.iter_mut())
            .for_each(|j| j.follow(&renewed));
        to.push(journal(report));
    };
    // Only the directory that held it has another date.
    let without_top = |mut d: BTreeMap<PathBuf, String>| {
        d.remove(Path::new(""));
        d
    };
    for _ in 0..2 {
        for _ in 0..3 {
            turn(&mut done, &mut undone);
        }
        assert_eq!(without_top(describe(&a)), without_top(start.clone()));
        turn(&mut undone, &mut done);
        turn(&mut undone, &mut done);
        assert_eq!(without_top(describe(&b)), without_top(end.clone()));
        turn(&mut undone, &mut done);
        assert!(b.join("u").exists());
    }
}

#[test]
fn links_absolute_and_relative() {
    let place = Place::new();
    let from = place.dir("a/b").join("f");
    fs::write(&from, "x").unwrap();
    let to = place.dir("c/d");
    for (name, relative) in [("abs", false), ("rel", true)] {
        let report = place.run(Request::Link {
            items: vec![(from.clone(), to.join(name))],
            relative,
        });
        no_errors(&report);
        assert_eq!(fs::read(to.join(name)).unwrap(), b"x");
    }
    assert_eq!(fs::read_link(to.join("abs")).unwrap(), from);
    assert_eq!(
        fs::read_link(to.join("rel")).unwrap(),
        Path::new("../../a/b/f")
    );
}

#[test]
fn the_queue_takes_turns_by_disk() {
    /// Holds every write until told.
    struct Gate(Arc<AtomicBool>);
    impl Sys for Gate {
        fn write(&self, to: &File, data: &[u8], offset: u64) -> io::Result<()> {
            while !self.0.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1));
            }
            to.write_all_at(data, offset)
        }
        fn clone_file(&self, _: &File, _: &File) -> io::Result<()> {
            Err(Errno::OPNOTSUPP.into())
        }
        fn copy_range(&self, _: &File, _: &File, _: u64, _: usize) -> io::Result<usize> {
            Err(Errno::OPNOTSUPP.into())
        }
    }
    let place = Place::new();
    let from = place.dir("a");
    for name in ["1", "2", "3", "4"] {
        fs::write(from.join(name), "x").unwrap();
    }
    let open = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();
    let queue = Queue::start(
        Arc::new(Gate(open.clone())),
        place.engine.trash.clone(),
        move |event| {
            let _ = tx.send(event);
        },
    );
    let (near, far) = (place.dir("b"), place.far("b"));
    queue.submit(1, "1".into(), items(Mode::Copy, &[&from.join("1")], &near));
    queue.submit(2, "2".into(), items(Mode::Copy, &[&from.join("2")], &near));
    queue.submit(3, "3".into(), items(Mode::Copy, &[&from.join("3")], &far));
    queue.submit(4, "4".into(), items(Mode::Copy, &[&from.join("4")], &near));
    // A rename does not wait for any disk.
    queue.submit(
        5,
        "5".into(),
        Request::MakeDir {
            paths: vec![near.join("d")],
            parents: false,
        },
    );
    let mut done = Vec::new();
    let mut states = Vec::new();
    let next = |done: &mut Vec<u64>, states: &mut Vec<JobState>| match rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
    {
        Event::Jobs(jobs) => *states = jobs.iter().map(|j| j.state).collect(),
        Event::Done { id, .. } => done.push(id),
        Event::Synced { .. } => {}
    };
    use JobState::{Queued, Running};
    while states != [Running, Queued, Running, Queued] {
        next(&mut done, &mut states);
    }
    assert_eq!(done, [5]);
    queue.shift(4, true);
    queue.cancel(2);
    open.store(true, Ordering::Relaxed);
    while done.len() < 5 {
        next(&mut done, &mut states);
    }
    assert!(!near.join("2").exists());
    for path in [near.join("1"), near.join("4"), far.join("3")] {
        assert!(path.exists(), "{path:?}");
    }
    queue.stop(Duration::from_secs(5));
}

#[test]
fn deleting_does_not_follow_links() {
    let place = Place::new();
    let keep = place.dir("keep");
    fs::write(keep.join("f"), "x").unwrap();
    let dir = place.dir("d/e");
    symlink(&keep, dir.join("l")).unwrap();
    symlink(&keep, place.tmp.path().join("m")).unwrap();
    let paths = vec![place.dir("d"), place.tmp.path().join("m")];
    let report = place.run(Request::Delete(paths));
    no_errors(&report);
    assert_eq!(report.steps, Vec::<Step>::new());
    assert!(keep.join("f").exists());
}
