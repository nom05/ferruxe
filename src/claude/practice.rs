//! Directories to practise in. Each one is new, and at the end only those of
//! this session are removed, and only if all that they have is ours.

use std::fs::{self, DirBuilder, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// What each file has. Anything else is not ours.
const CONTENT: &[u8] = b"ferruxe\n";

/// The files of each lesson, in the directory with its number. What ends in
/// `/` is an empty directory.
const FILES: [(&str, &[&str]); 8] = [
    (
        "1",
        &[
            "f01.txt", "f02.txt", "f03.txt", "f04.txt", "f05.txt", "f06.txt", "f07.txt", "f08.txt",
            "f09.txt", "f10.txt", "f11.txt", "f12.txt", "f13.txt", "f14.txt", "f15.txt", "f16.txt",
            "f17.txt", "f18.txt", "f19.txt", "f20.txt",
        ],
    ),
    (
        "2",
        &[
            "alfa/a1.txt",
            "alfa/a2.txt",
            "alfa/delta/d1.txt",
            "beta/b1.txt",
            "beta/b2.txt",
            "gamma/c1.txt",
        ],
    ),
    (
        "3",
        &[
            "alfa/f1.txt",
            "alfa/f2.txt",
            "alfa/f3.txt",
            "alfa/f4.txt",
            "alfa/f5.txt",
            "alfa/f6.txt",
            "beta/",
        ],
    ),
    (
        "4",
        &[
            "f01.txt", "f02.txt", "f03.txt", "f04.txt", "f05.txt", "f06.txt", "f07.txt", "f08.txt",
            "f09.txt", "f10.txt", "f11.txt", "f12.txt", "f13.txt", "f14.txt", "f15.txt",
        ],
    ),
    ("5", &["img1.jpg", "img2.jpg", "img3.jpg", "nota.txt"]),
    ("6", &["alfa/f1.txt", "alfa/f2.txt", "alfa/f3.txt", "beta/"]),
    (
        "7",
        &[
            "mar.log",
            "mar.txt",
            "sol.log",
            "sol.txt",
            "alfa/luna.log",
            "alfa/luna.txt",
            "beta/delta/sol.log",
        ],
    ),
    (
        "8",
        &[
            "alfa/x.log",
            "alfa/x.txt",
            "beta/x.log",
            "beta/y.log",
            "gamma/z.log",
            "gamma/z.txt",
        ],
    ),
];

fn builder() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    builder
}

/// A new directory in `base`, with the files of the course.
pub fn create(base: &Path) -> io::Result<PathBuf> {
    builder().recursive(true).create(base)?;
    let mut n = 1;
    let dir = loop {
        let dir = base.join(format!("practice-{n}"));
        match builder().create(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 10_000 => n += 1,
            Err(e) => return Err(e),
        }
    };
    match fill(&dir) {
        Ok(()) => Ok(dir),
        Err(e) => {
            // Half of it is of no use to anybody.
            let _ = remove(&dir);
            Err(e)
        }
    }
}

fn fill(dir: &Path) -> io::Result<()> {
    for (lesson, files) in FILES {
        for name in files {
            let path = dir.join(lesson).join(name);
            if name.ends_with('/') {
                builder().recursive(true).create(&path)?;
                continue;
            }
            builder()
                .recursive(true)
                .create(path.parent().unwrap_or(dir))?;
            File::create_new(&path)?.write_all(CONTENT)?;
        }
    }
    Ok(())
}

/// Whether a file can be made again: it has what we wrote, or nothing.
fn is_ours(path: &Path) -> io::Result<bool> {
    let mut found = Vec::new();
    let most = CONTENT.len() as u64 + 1;
    File::open(path)?.take(most).read_to_end(&mut found)?;
    Ok(found.is_empty() || found == CONTENT)
}

fn is_all_ours(dir: &Path) -> io::Result<bool> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let ours = if kind.is_dir() {
            is_all_ours(&entry.path())?
        } else {
            kind.is_file() && is_ours(&entry.path())?
        };
        if !ours {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Removes one of those that `create` made. `false` if it stays, because the
/// user has taken something there or it cannot be known.
pub fn remove(dir: &Path) -> bool {
    match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Ok(meta) if meta.is_dir() => {
            is_all_ours(dir).unwrap_or(false) && fs::remove_dir_all(dir).is_ok()
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn k14_each_one_is_new_and_only_ours_is_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("a/claude");
        let [first, second] = [(); 2].map(|()| create(&base).unwrap());
        assert_ne!(first, second);
        let mode = fs::metadata(&first).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        assert!(first.join("3/beta").is_dir());
        // What the lessons do: names, copies, new directories.
        fs::rename(first.join("1/f01.txt"), first.join("otro")).unwrap();
        fs::copy(first.join("otro"), first.join("8/copia")).unwrap();
        fs::create_dir(first.join("nueva")).unwrap();
        fs::write(first.join("vacio"), "").unwrap();
        assert!(remove(&first) && !first.exists());
        assert!(remove(&first), "it is gone already");

        // Something of the user.
        let mine = second.join("2/alfa/delta/mío");
        fs::write(&mine, "ferruxe\nx").unwrap();
        assert!(!remove(&second) && mine.exists() && second.join("1/f20.txt").exists());
        fs::remove_file(&mine).unwrap();
        symlink(tmp.path(), &mine).unwrap();
        assert!(!remove(&second) && second.exists());
        fs::remove_file(&mine).unwrap();
        assert!(remove(&second));

        // The name may lead elsewhere by now.
        let other = tmp.path().join("otra");
        fs::create_dir(&other).unwrap();
        symlink(&other, &second).unwrap();
        assert!(!remove(&second) && other.is_dir());
    }
}
