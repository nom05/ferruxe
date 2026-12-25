//! Zip and tar files read as folders.

mod common;

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;

use common::{Harness, TIME, write};
use ferruxe::core::{Effect, Message, Mode};
use ferruxe::fs::{Kind, Sort, archive, list};
use ferruxe::i18n::Lang;
use ferruxe::ops::{Control, Engine, Item, Mode as Way, Real, Request, Trash, explain};
use zip::write::SimpleFileOptions;

/// A tar with whatever names it is given, even the ones no program would.
fn raw_tar(members: &[(&str, tar::EntryType, &str, &str)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, kind, link, content) in members {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(*kind);
        header.set_size(content.len() as u64);
        header.set_mode(if kind.is_dir() { 0o755 } else { 0o644 });
        header.set_mtime(TIME);
        let fields = header.as_gnu_mut().unwrap();
        fields.name[..name.len()].copy_from_slice(name.as_bytes());
        fields.linkname[..link.len()].copy_from_slice(link.as_bytes());
        header.set_cksum();
        tar.append(&header, content.as_bytes()).unwrap();
    }
    tar.into_inner().unwrap()
}

fn usual() -> Vec<u8> {
    use tar::EntryType as T;
    raw_tar(&[
        ("uno", T::Regular, "", "primero\n"),
        ("dir/", T::Directory, "", ""),
        ("dir/dos", T::Regular, "", "segundo\n"),
        ("dir/sub/tres", T::Regular, "", "tercero\n"),
        ("enlace", T::Symlink, "dir", ""),
        ("duro", T::Link, "uno", ""),
    ])
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(data).unwrap();
    out.finish().unwrap()
}

fn zipped(path: &Path) {
    let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default().unix_permissions(0o640);
    zip.add_directory("dir/", options).unwrap();
    for (name, content) in [("uno", "primero\n"), ("dir/dos", "segundo\n")] {
        zip.start_file(name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

/// A home with `d/a.tar.gz` and an empty `d/out`.
fn harness() -> Harness {
    // With the shell on, so that the archive is what refuses `:!` and `s`.
    let config = "[behavior]\nshell = true\n";
    Harness::new((120, 40), config, |home| {
        fs::create_dir_all(home.join("d/out")).unwrap();
        fs::write(home.join("d/a.tar.gz"), gzip(&usual())).unwrap();
        home.join("d")
    })
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| format!("{}: {e}", path.display()))
}

#[test]
fn a01_every_format_is_a_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let tar = usual();
    let run = |program: &str, input: &[u8]| {
        let mut child = std::process::Command::new(program)
            .arg("-c")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .ok()?;
        child.stdin.take()?.write_all(input).ok()?;
        Some(child.wait_with_output().ok()?.stdout)
    };
    let mut cases = vec![("a.tar", tar.clone()), ("a.tgz", gzip(&tar))];
    for (name, program) in [
        ("a.tar.bz2", "bzip2"),
        ("a.tar.xz", "xz"),
        ("a.tar.zst", "zstd"),
    ] {
        match run(program, &tar) {
            Some(data) => cases.push((name, data)),
            None => eprintln!("sin {program}: no se prueba {name}"),
        }
    }
    // Two frames, one after the other, as `pzstd` writes.
    if let (Some(mut a), Some(b)) = (run("zstd", &tar[..700]), run("zstd", &tar[700..])) {
        a.extend(b);
        cases.push(("b.tar.zst", a));
    }
    zipped(&tmp.path().join("a.zip"));
    for (name, data) in &cases {
        fs::write(tmp.path().join(name), data).unwrap();
    }
    for name in cases.iter().map(|c| c.0).chain(["a.zip"]) {
        let path = tmp.path().join(name);
        let top = list(&path, Sort::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(top.archive.as_deref(), Some(path.as_path()), "{name}");
        let names: Vec<_> = top
            .entries
            .iter()
            .map(|e| e.name.to_str().unwrap())
            .collect();
        assert!(
            names.contains(&"dir") && names.contains(&"uno"),
            "{name}: {names:?}"
        );
        let inner = list(&path.join("dir"), Sort::default()).unwrap();
        let dos = inner.entries.iter().find(|e| e.name == "dos").unwrap();
        assert_eq!((dos.size, dos.kind), (8, Kind::File), "{name}");
    }
}

#[test]
fn a01_entering_and_leaving() {
    let mut h = harness();
    h.keys("jl");
    assert_eq!(h.dir(), "~/d/a.tar.gz", "{}", h.notice());
    h.keys("l");
    assert_eq!(h.dir(), "~/d/a.tar.gz/dir");
    assert_eq!(h.cursor(), "sub");
    h.keys("2h");
    assert_eq!((h.dir(), h.cursor()), ("~/d".into(), "a.tar.gz".into()));
    // Through a link of the archive.
    h.keys("lj");
    assert_eq!(h.cursor(), "enlace");
    h.keys("l");
    assert_eq!(h.names_shown(), ["sub", "dos"]);
}

#[test]
fn a01_a_broken_archive_stays_where_it_is() {
    let mut h = Harness::new((120, 40), "", |home| {
        write(&home.join("d/malo.zip"), "no es un zip");
        home.join("d")
    });
    h.keys("l");
    assert_eq!(h.dir(), "~/d");
    assert!(h.notice().contains("malo.zip"), "{}", h.notice());
}

#[test]
fn a01_archives_can_be_left_to_the_rules() {
    let mut h = Harness::new((120, 40), "[behavior]\narchives = false\n", |home| {
        fs::create_dir(home.join("d")).unwrap();
        zipped(&home.join("d/a.zip"));
        home.join("d")
    });
    h.keys("l");
    assert!(matches!(h.others.pop(), Some(Effect::Open(_))));
}

#[test]
fn a02_nothing_inside_can_be_changed() {
    let mut h = harness();
    h.keys("jl");
    let before = fs::read(h.home.join("d/a.tar.gz")).unwrap();
    for keys in [
        "dd",
        "DD",
        "Vjd",
        "cw",
        "cc",
        "<f7>",
        "<f8>",
        "<f6>",
        ":delete<cr>",
        ":rename<cr>",
        ":mkdir<space>x<cr>",
        ":touch<space>x<cr>",
        ":chmod<space>600<cr>",
        ":move<cr>",
        ":!ls<cr>",
        "s",
    ] {
        h.others.clear();
        h.keys("gg").keys(keys);
        assert!(
            h.notice().contains("solo lectura"),
            "{keys}: {}",
            h.notice()
        );
        assert!(matches!(h.state.mode, Mode::Normal), "{keys}");
        assert!(h.others.is_empty(), "{keys}: {:?}", h.others);
    }
    // Nor can anything be put in it.
    h.keys("Gyy<tab>");
    h.keys("jl");
    h.keys("p");
    assert!(h.notice().contains("solo lectura"), "{}", h.notice());
    assert_eq!(fs::read(h.home.join("d/a.tar.gz")).unwrap(), before);
}

#[test]
fn a03_copying_out_extracts_with_undo() {
    let mut h = harness();
    h.keys("jlVGyhggl");
    assert_eq!(h.dir(), "~/d/out");
    h.keys("p");
    let out = h.home.join("d/out");
    assert_eq!(
        h.names("d/out"),
        ["dir", "duro", "enlace", "uno"],
        "{}",
        h.notice()
    );
    assert_eq!(read(&out.join("uno")), "primero\n");
    assert_eq!(read(&out.join("duro")), "primero\n");
    assert_eq!(read(&out.join("dir/sub/tres")), "tercero\n");
    assert_eq!(fs::read_link(out.join("enlace")).unwrap(), Path::new("dir"));
    let meta = fs::metadata(out.join("uno")).unwrap();
    let age = meta
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    assert_eq!(age.as_secs(), TIME);
    h.keys("u");
    assert!(h.names("d/out").is_empty(), "{}", h.notice());
    h.keys("<c-r>");
    assert_eq!(
        h.names("d/out"),
        ["dir", "duro", "enlace", "uno"],
        "{}",
        h.notice()
    );
}

#[test]
fn a03_conflicts_ask_and_what_was_there_comes_back() {
    let mut h = harness();
    write(&h.home.join("d/out/uno"), "el de antes");
    h.keys("jlGyyhgglp");
    assert!(
        matches!(h.state.mode, Mode::Conflict { .. }),
        "{}",
        h.notice()
    );
    // The original is the one inside the archive, not where it waits.
    let screen = h.screen();
    assert!(screen.contains("d/a.tar.gz/uno"), "{screen}");
    assert!(!screen.contains(".ferruxe-"), "{screen}");
    h.keys("s");
    assert_eq!(read(&h.home.join("d/out/uno")), "primero\n");
    h.keys("u");
    assert_eq!(read(&h.home.join("d/out/uno")), "el de antes");
    assert_eq!(h.names("d/out"), ["uno"], "no temporaries left");
}

#[test]
fn a03_merging_a_directory_and_undoing_it() {
    let mut h = harness();
    write(&h.home.join("d/out/dir/mio"), "mio");
    write(&h.home.join("d/out/dir/dos"), "el de antes");
    h.keys("jlyyhgglp");
    h.keys("f");
    h.keys("s");
    assert_eq!(
        h.names("d/out/dir"),
        ["dos", "mio", "sub"],
        "{}",
        h.notice()
    );
    assert_eq!(read(&h.home.join("d/out/dir/dos")), "segundo\n");
    h.keys("u");
    assert_eq!(h.names("d/out/dir"), ["dos", "mio"], "{}", h.notice());
    assert_eq!(read(&h.home.join("d/out/dir/dos")), "el de antes");
    assert_eq!(h.names("d/out"), ["dir"]);
}

#[test]
fn a03_a_read_only_destination_is_an_error_and_nothing_is_left() {
    let mut h = harness();
    let out = h.home.join("d/out");
    fs::set_permissions(&out, fs::Permissions::from_mode(0o555)).unwrap();
    h.keys("jlyyhgglp");
    let notice = h.notice();
    fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(notice.contains("permiso"), "{notice}");
    assert!(h.names("d/out").is_empty());
}

#[test]
fn a01_choosing_a_file_picks_the_archive() {
    let mut h = harness();
    h.state.choosing = true;
    h.keys("jl");
    assert!(matches!(h.others.pop(), Some(Effect::Open(_))));
}

#[test]
fn a03_f5_copies_to_the_other_pane() {
    let mut h = harness();
    h.keys("<tab>l<tab>jllggG<f5>");
    assert_eq!(
        read(&h.home.join("d/out/dos")),
        "segundo\n",
        "{}",
        h.notice()
    );
    assert_eq!(h.names("d/out"), ["dos"]);
}

#[test]
fn a04_a_hostile_archive_writes_only_where_it_is_told() {
    use tar::EntryType as T;
    let outside = tempfile::tempdir().unwrap();
    let out = outside.path().to_str().unwrap().to_string();
    let absolute = format!("{out}/absoluto");
    let data = raw_tar(&[
        ("t/../../escapado", T::Regular, "", "mal"),
        (&absolute, T::Regular, "", "mal"),
        ("t/fuera", T::Symlink, &out, ""),
        ("t/fuera/a-traves", T::Regular, "", "mal"),
        ("t/duro", T::Link, "../../../etc/passwd", ""),
        ("t/bien", T::Regular, "", "bien"),
    ]);
    let mut h = Harness::new((120, 40), "", |home| {
        fs::create_dir_all(home.join("d/out")).unwrap();
        fs::write(home.join("d/h.tar"), &data).unwrap();
        home.join("d")
    });
    h.keys("jlyyhgglp");
    assert_eq!(h.names("d/out"), ["t"], "{}", h.notice());
    assert_eq!(h.names("d/out/t"), ["bien", "fuera"]);
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
    assert!(!h.home.join("escapado").exists());
    assert!(!h.home.join("d/escapado").exists());
}

#[test]
fn a04_setuid_bits_are_not_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let mut zip = zip::ZipWriter::new(File::create(tmp.path().join("s.zip")).unwrap());
    zip.start_file("x", SimpleFileOptions::default().unix_permissions(0o4755))
        .unwrap();
    zip.finish().unwrap();
    ferruxe::fs::archive::extract(
        &tmp.path().join("s.zip"),
        &[("x".into(), tmp.path().join("x"))],
        &mut |_| Ok(()),
    )
    .unwrap();
    let mode = fs::metadata(tmp.path().join("x"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o7777, 0o755);
}

#[test]
fn a05_preview_shows_what_is_inside() {
    let mut h = harness();
    h.keys("j");
    let screen = h.screen();
    assert!(screen.contains("dir") && screen.contains("uno"), "{screen}");
    h.keys("lG");
    assert_eq!(h.cursor(), "uno");
    let screen = h.screen();
    assert!(screen.contains("primero"), "{screen}");
}

#[test]
fn a05_opening_a_file_inside_opens_a_copy() {
    let mut h = harness();
    h.keys("jlGl");
    let Some(Effect::Extract { path, then }) = h.others.pop() else {
        panic!("{:?} {}", h.others, h.notice());
    };
    assert_eq!(path, h.home.join("d/a.tar.gz/uno"));
    let copy = h.home.join("copia");
    write(&copy, "primero\n");
    let message = Message::Extracted {
        copy: Ok(copy.clone()),
        then,
    };
    let effects = h.state.message(message);
    h.carry_out(effects);
    assert!(matches!(h.others.pop(), Some(Effect::Open(p)) if p == copy));
    h.keys("<f4>");
    assert!(matches!(h.others.pop(), Some(Effect::Extract { .. })));
}

#[test]
fn a05_a_link_in_the_real_tree_to_an_archive_is_entered() {
    let mut h = harness();
    symlink("a.tar.gz", h.home.join("d/z.tar.gz")).unwrap();
    let d = h.home.join("d");
    h.changed(&d);
    h.keys("Gl");
    assert_eq!(h.dir(), "~/d/z.tar.gz", "{}", h.notice());
}

/// Overwrites two bytes in both headers of every member of a zip.
fn patch_zip(data: &mut [u8], local: usize, value: u16) {
    for i in 0..data.len() - 4 {
        let at = match &data[i..i + 4] {
            b"PK\x03\x04" => i + local,
            b"PK\x01\x02" => i + local + 2,
            _ => continue,
        };
        data[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
}

/// What is said of `uno` when the preview reads it and when it is copied.
fn complaints(name: &str, data: &[u8]) -> Vec<String> {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join(name);
    fs::write(&file, data).unwrap();
    let say = |text| Lang::Es.catalog().text(&text);
    let out = tmp.path().join("out");
    let copied = match archive::extract(&file, &[("uno".into(), out)], &mut |_| Ok(())) {
        Ok(done) => done.errors.into_iter().next().expect(name).1,
        Err(e) => explain(&e),
    };
    let seen = archive::head(&file.join("uno"), 1 << 20).unwrap_err();
    vec![say(copied), say(explain(&seen))]
}

#[test]
fn l08_a_bad_archive_is_explained_in_the_language_of_the_user() {
    let tmp = tempfile::tempdir().unwrap();
    zipped(&tmp.path().join("a.zip"));
    let zip = fs::read(tmp.path().join("a.zip")).unwrap();
    let long: String = (0..60_000).map(|n| format!("{n}\n")).collect();
    let tar = raw_tar(&[("uno", tar::EntryType::Regular, "", &long)]);
    let packed = gzip(&tar);

    let damaged = "el archivo está dañado o incompleto, o ferruxe no sabe leerlo";
    for (name, data) in [
        ("a.zip", &b"no es un zip"[..]),
        ("cortado.zip", &zip[..zip.len() - 30]),
        ("a.tar", &[7; 2000]),
        ("cortado.tar", &tar[..5000]),
        ("a.tar.gz", b"no es un gzip"),
        ("cortado.tar.gz", &packed[..packed.len() / 2]),
        ("a.tar.bz2", b"no es un bzip2"),
        ("a.tar.xz", b"no es un xz, seguro"),
        ("a.tar.zst", b"no es un zstd, seguro"),
    ] {
        assert_eq!(complaints(name, data), [damaged; 2], "{name}");
    }
    // The content does not match its checksum.
    let mut wrong = zip.clone();
    patch_zip(&mut wrong, 14, 0x1234);
    assert_eq!(complaints("suma.zip", &wrong), [damaged; 2]);
    let mut locked = zip.clone();
    patch_zip(&mut locked, 6, 1);
    let password = "está cifrado con una contraseña, y ferruxe no sabe abrirlo";
    assert_eq!(complaints("cifrado.zip", &locked), [password; 2]);
    let mut method = zip.clone();
    patch_zip(&mut method, 8, 98);
    let unknown = "ferruxe no conoce ese método de compresión";
    assert_eq!(complaints("ppmd.zip", &method), [unknown; 2]);
}

#[test]
fn l08_an_error_of_the_disk_is_not_blamed_on_the_archive() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a.tar.gz");
    fs::write(&file, gzip(&usual())).unwrap();
    let there = tmp.path().join("no/existe");
    let error = archive::extract(&file, &[("uno".into(), there)], &mut |_| Ok(()));
    assert_eq!(explain(&error.unwrap_err()), "error-not-found".into());
    // Nor is a cancelled copy.
    let stop = &mut |_| Err(std::io::ErrorKind::Interrupted.into());
    let error = archive::extract(&file, &[("uno".into(), tmp.path().join("x"))], stop);
    assert_eq!(error.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
}

#[test]
fn a03_what_cannot_be_extracted_is_one_error_and_the_rest_is_copied() {
    // `dir/dos`, the last member, does not match the checksum of the index.
    let tmp = tempfile::tempdir().unwrap();
    zipped(&tmp.path().join("a.zip"));
    let mut data = fs::read(tmp.path().join("a.zip")).unwrap();
    let last = data.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    patch_zip(&mut data[last..], 14, 0x1234);
    let archive = tmp.path().join("a.zip");
    fs::write(&archive, data).unwrap();

    let copy = |names: &[&str]| {
        let out = tempfile::tempdir().unwrap();
        let items = names.iter().map(|name| Item {
            from: archive.join(name),
            to: out.path().join(Path::new(name).file_name().unwrap()),
            mode: Way::Copy,
        });
        let engine = Engine {
            sys: Arc::new(Real),
            trash: Trash::new(out.path().join("trash")),
            threads: 2,
        };
        let report = engine.run(&Request::Transfer(items.collect()), &Control::default());
        let errors: Vec<_> = report.errors.into_iter().map(|(p, _)| p).collect();
        let mut left: Vec<_> = fs::read_dir(out.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        (errors, left)
    };
    let bad = archive.join("dir/dos");
    assert_eq!(copy(&["dir/dos"]), (vec![bad.clone()], vec![]));
    assert_eq!(
        copy(&["dir/dos", "uno"]),
        (vec![bad.clone()], vec!["uno".into()])
    );
    // A directory is copied without what fails in it.
    assert_eq!(copy(&["dir"]), (vec![bad], vec!["dir".into()]));
}
