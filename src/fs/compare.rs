//! What differs between two directory trees, by content. Links are compared
//! by where they lead and never followed. Blocks: call it from a worker.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// More differences than these are not listed.
const LIMIT: usize = 10_000;
const CHUNK: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    OnlyLeft,
    OnlyRight,
    Different,
    /// It could not be read, so nothing is claimed about it.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// From the directories compared.
    pub path: PathBuf,
    pub side: Side,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Comparison {
    /// In order of path.
    pub differences: Vec<Difference>,
    pub truncated: bool,
}

fn names(dir: &Path, hidden: bool) -> io::Result<BTreeMap<OsString, fs::Metadata>> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if !hidden && name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        out.insert(name, fs::symlink_metadata(entry.path())?);
    }
    Ok(out)
}

fn open(path: &Path) -> io::Result<File> {
    // Non-blocking, in case it became a FIFO since it was looked at.
    OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)
}

/// Fills the buffer unless the file ends first.
fn fill(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buffer.len() {
        match file.read(&mut buffer[n..]) {
            Ok(0) => break,
            Ok(read) => n += read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

fn same_content(a: &Path, b: &Path, cancelled: &dyn Fn() -> bool) -> io::Result<bool> {
    let (mut a, mut b) = (open(a)?, open(b)?);
    let (mut x, mut y) = (vec![0; CHUNK], vec![0; CHUNK]);
    while !cancelled() {
        let n = fill(&mut a, &mut x)?;
        let m = fill(&mut b, &mut y)?;
        if x[..n] != y[..m] {
            return Ok(false);
        }
        if n == 0 {
            return Ok(true);
        }
    }
    Ok(true)
}

/// `None` when cancelled. The error is that one of the two cannot be read.
pub fn compare(
    left: &Path,
    right: &Path,
    hidden: bool,
    cancelled: &dyn Fn() -> bool,
) -> io::Result<Option<Comparison>> {
    let mut found = Comparison::default();
    let mut todo = vec![PathBuf::new()];
    while let Some(dir) = todo.pop() {
        if cancelled() {
            return Ok(None);
        }
        let read = |root: &Path| names(&root.join(&dir), hidden);
        let (mut a, b) = match (read(left), read(right)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) if dir.as_os_str().is_empty() => return Err(e),
            _ => {
                found.differences.push(Difference {
                    path: dir,
                    side: Side::Unknown,
                    is_dir: true,
                });
                continue;
            }
        };
        let mut note = |name: &OsString, side, is_dir| {
            if found.differences.len() < LIMIT {
                found.differences.push(Difference {
                    path: dir.join(name),
                    side,
                    is_dir,
                });
            } else {
                found.truncated = true;
            }
        };
        for (name, other) in &b {
            let Some(one) = a.remove(name) else {
                note(name, Side::OnlyRight, other.is_dir());
                continue;
            };
            let kind = |m: &fs::Metadata| {
                let t = m.file_type();
                (
                    t.is_dir(),
                    t.is_file(),
                    t.is_symlink(),
                    t.is_fifo(),
                    t.is_socket(),
                )
            };
            let path = dir.join(name);
            let (x, y) = (left.join(&path), right.join(&path));
            let same = if kind(&one) != kind(other) {
                Ok(false)
            } else if one.is_dir() {
                todo.push(path);
                continue;
            } else if one.is_symlink() {
                fs::read_link(&x).and_then(|x| Ok(x == fs::read_link(&y)?))
            } else if one.is_file() {
                if one.len() != other.len() {
                    Ok(false)
                } else {
                    same_content(&x, &y, cancelled)
                }
            } else {
                Ok(true)
            };
            match same {
                Ok(true) => {}
                Ok(false) => note(name, Side::Different, one.is_dir()),
                Err(_) => note(name, Side::Unknown, false),
            }
        }
        for (name, one) in &a {
            note(name, Side::OnlyLeft, one.is_dir());
        }
    }
    if cancelled() {
        return Ok(None);
    }
    found.differences.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Some(found))
}
