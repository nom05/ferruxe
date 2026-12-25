use std::ffi::{CStr, CString, OsStr, OsString};
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, StatxFlags, open, readlinkat, statx};

use super::compare::Side;
use super::sort::Sort;
use crate::confine::{Limit, Refused};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    Fifo,
    Socket,
    CharDevice,
    BlockDevice,
    Unknown,
}

impl From<FileType> for Kind {
    fn from(t: FileType) -> Self {
        match t {
            FileType::RegularFile => Self::File,
            FileType::Directory => Self::Dir,
            FileType::Symlink => Self::Symlink,
            FileType::Fifo => Self::Fifo,
            FileType::Socket => Self::Socket,
            FileType::CharacterDevice => Self::CharDevice,
            FileType::BlockDevice => Self::BlockDevice,
            FileType::Unknown => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub target: PathBuf,
    /// What it leads to; `None` when it is broken.
    pub kind: Option<Kind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: OsString,
    /// Where it is, in a list with files of many directories.
    pub dir: Option<Arc<Path>>,
    /// What a comparison said of it.
    pub sign: Option<Side>,
    pub kind: Kind,
    pub size: u64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    /// Seconds and nanoseconds.
    pub mtime: (i64, u32),
    pub link: Option<Box<Link>>,
}

impl Entry {
    /// A directory, or a link that leads to one.
    pub fn is_dir(&self) -> bool {
        self.kind == Kind::Dir
            || self
                .link
                .as_ref()
                .is_some_and(|l| l.kind == Some(Kind::Dir))
    }

    pub fn is_hidden(&self) -> bool {
        self.name.as_bytes().first() == Some(&b'.')
    }

    pub fn is_executable(&self) -> bool {
        self.kind == Kind::File && self.mode & 0o111 != 0
    }
}

#[derive(Debug, Clone)]
pub struct Listing {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub sort: Sort,
    /// The file that this is inside of. Nothing there can be changed.
    pub archive: Option<PathBuf>,
    /// Files of a list that are left out: they are beyond the limit.
    pub outside: Vec<PathBuf>,
}

/// Below this many entries one thread is faster than starting more.
const ENTRIES_PER_THREAD: usize = 2_000;
const MAX_THREADS: usize = 8;

/// Reads and sorts a directory. Blocks: call it from a worker.
pub fn list(dir: &Path, sort: Sort) -> io::Result<Listing> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let fd = match open(dir, flags, Mode::empty()) {
        Ok(fd) => fd,
        // A file on the way: it may be an archive to look into.
        Err(rustix::io::Errno::NOTDIR) => return super::archive::list(dir, sort),
        Err(e) => return Err(e.into()),
    };
    let mut names: Vec<(CString, FileType)> = Vec::new();
    for entry in Dir::read_from(&fd)? {
        let entry = entry?;
        let name = entry.file_name();
        if name != c"." && name != c".." {
            names.push((name.to_owned(), entry.file_type()));
        }
    }

    let threads = workers(names.len());
    let mut entries = if threads == 1 {
        let mut part = read_entries(fd.as_fd(), names);
        sort.apply(&mut part);
        part
    } else {
        let size = names.len().div_ceil(threads);
        let mut chunks = Vec::with_capacity(threads);
        while !names.is_empty() {
            let tail = names.split_off(names.len().saturating_sub(size));
            chunks.push(tail);
        }
        let fd = fd.as_fd();
        let parts: Vec<Vec<Entry>> = std::thread::scope(|scope| {
            let workers: Vec<_> = chunks
                .into_iter()
                .map(|chunk| {
                    scope.spawn(move || {
                        let mut part = read_entries(fd, chunk);
                        sort.apply(&mut part);
                        part
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|w| w.join().expect("listing worker"))
                .collect()
        });
        parts.into_iter().flatten().collect()
    };
    if threads > 1 {
        // A stable sort merges the runs that the workers left in order.
        entries.sort_by(|a, b| sort.compare(a, b));
    }
    Ok(Listing {
        dir: dir.to_path_buf(),
        entries,
        sort,
        archive: None,
        outside: Vec::new(),
    })
}

/// The same, unless it is beyond the limit.
pub fn list_within(dir: &Path, sort: Sort, limit: Option<&Limit>) -> Result<Listing, Refused> {
    if let Some(limit) = limit {
        limit.admits(dir)?;
    }
    Ok(list(dir, sort)?)
}

/// What a path that begins with this directory may go on with: without the
/// links that lead beyond the limit.
pub fn offered(dir: &Path, limit: Option<&Limit>) -> Result<Listing, Refused> {
    let mut listing = list_within(dir, Sort::default(), limit)?;
    if let Some(limit) = limit {
        let inside = |e: &Entry| e.link.is_none() || limit.admits(&dir.join(&e.name)).is_ok();
        listing.entries.retain(inside);
    }
    Ok(listing)
}

/// How many threads are worth it to read this many files.
pub(super) fn workers(files: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAX_THREADS)
        .min(files / ENTRIES_PER_THREAD + 1)
}

fn read_entries(dir: BorrowedFd<'_>, names: Vec<(CString, FileType)>) -> Vec<Entry> {
    names
        .into_iter()
        .map(|(name, kind)| read_entry(dir, name, kind))
        .collect()
}

fn stat(dir: BorrowedFd<'_>, name: &CStr, flags: AtFlags) -> Option<rustix::fs::Statx> {
    statx(
        dir,
        name,
        flags | AtFlags::NO_AUTOMOUNT,
        StatxFlags::BASIC_STATS,
    )
    .ok()
}

/// One file, as it would appear in its directory. `None` when it is gone.
pub fn entry(path: &Path) -> Option<Entry> {
    let name = path.file_name()?;
    let full = CString::new(path.as_os_str().as_bytes()).ok()?;
    let found = stat(rustix::fs::CWD, &full, AtFlags::SYMLINK_NOFOLLOW)?;
    let kind = FileType::from_raw_mode(u32::from(found.stx_mode));
    let mut entry = read_entry(rustix::fs::CWD, full, kind);
    entry.name = name.to_os_string();
    Some(entry)
}

/// A file whose metadata cannot be read is still listed, with what the
/// directory says about it.
fn read_entry(dir: BorrowedFd<'_>, name: CString, listed: FileType) -> Entry {
    let mut entry = Entry {
        kind: listed.into(),
        size: 0,
        mode: 0,
        uid: 0,
        gid: 0,
        mtime: (0, 0),
        link: None,
        name: OsString::new(),
        dir: None,
        sign: None,
    };
    if let Some(s) = stat(dir, &name, AtFlags::SYMLINK_NOFOLLOW) {
        entry.kind = FileType::from_raw_mode(u32::from(s.stx_mode)).into();
        entry.size = s.stx_size;
        entry.mode = u32::from(s.stx_mode);
        entry.uid = s.stx_uid;
        entry.gid = s.stx_gid;
        entry.mtime = (s.stx_mtime.tv_sec, s.stx_mtime.tv_nsec);
    }
    if entry.kind == Kind::Symlink {
        let target = readlinkat(dir, &name, Vec::new()).unwrap_or_default();
        entry.link = Some(Box::new(Link {
            target: PathBuf::from(OsStr::from_bytes(target.as_bytes())),
            kind: stat(dir, &name, AtFlags::empty())
                .map(|s| FileType::from_raw_mode(u32::from(s.stx_mode)).into()),
        }));
    }
    entry.name = OsString::from_vec(name.into_bytes());
    entry
}

#[cfg(test)]
mod tests {
    use super::super::Filter;
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn names(listing: &Listing) -> Vec<String> {
        listing
            .entries
            .iter()
            .map(|e| e.name.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn lists_directories_first_in_natural_order() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["v10", "v2", ".oculto"] {
            fs::write(tmp.path().join(name), "x").unwrap();
        }
        fs::create_dir(tmp.path().join("z")).unwrap();
        symlink("z", tmp.path().join("enlace")).unwrap();
        symlink("nada", tmp.path().join("roto")).unwrap();
        let listing = list(tmp.path(), Sort::default()).unwrap();
        assert_eq!(
            names(&listing),
            ["enlace", "z", ".oculto", "roto", "v2", "v10"]
        );
        assert_eq!(listing.entries[3].link.as_ref().unwrap().kind, None);
        assert_eq!(listing.entries[4].size, 1);

        assert_eq!(Filter::default().apply(&listing.entries, false).len(), 5);
        assert_eq!(Filter::new("^v").apply(&listing.entries, false), [4, 5]);
        assert_eq!(Filter::new("V").apply(&listing.entries, true).len(), 0);
        assert_eq!(Filter::new("v[").apply(&listing.entries, true).len(), 0);
    }

    #[test]
    fn names_are_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let name = OsStr::from_bytes(b"-rf\xff\n%");
        fs::write(tmp.path().join(name), "").unwrap();
        let listing = list(tmp.path(), Sort::default()).unwrap();
        assert_eq!(listing.entries[0].name, name);
    }

    #[test]
    fn many_entries_are_merged_in_order() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..5_000 {
            fs::write(tmp.path().join(format!("f{i}")), "").unwrap();
        }
        let listing = list(tmp.path(), Sort::default()).unwrap();
        let expected: Vec<String> = (0..5_000).map(|i| format!("f{i}")).collect();
        assert_eq!(names(&listing), expected);
    }

    #[test]
    fn missing_directories_are_errors() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(list(&tmp.path().join("no"), Sort::default()).is_err());
    }
}
