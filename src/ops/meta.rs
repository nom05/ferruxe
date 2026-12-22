use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::{
    AtFlags, CWD, FileType, Gid, Mode, StatxFlags, Timespec, Timestamps, Uid, XattrFlags, fchmod,
    fchown, fgetxattr, flistxattr, fsetxattr, futimens, lgetxattr, llistxattr, lsetxattr, statx,
};
use rustix::io::Errno;

/// What is compared, shown and preserved of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub dev: (u32, u32),
    pub mount: u64,
    pub ino: u64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub links: u32,
    pub rdev: (u32, u32),
    pub size: u64,
    /// Units of 512 bytes really in use.
    pub blocks: u64,
    pub atime: (i64, u32),
    pub mtime: (i64, u32),
}

impl Stat {
    pub fn of(path: &Path) -> io::Result<Self> {
        Self::at(CWD, path, AtFlags::SYMLINK_NOFOLLOW)
    }

    pub fn of_file(file: &File) -> io::Result<Self> {
        Self::at(file, Path::new(""), AtFlags::EMPTY_PATH)
    }

    fn at(dir: impl std::os::fd::AsFd, path: &Path, flags: AtFlags) -> io::Result<Self> {
        let s = statx(
            dir,
            path,
            flags | AtFlags::NO_AUTOMOUNT,
            StatxFlags::BASIC_STATS | StatxFlags::MNT_ID,
        )?;
        Ok(Self {
            dev: (s.stx_dev_major, s.stx_dev_minor),
            mount: s.stx_mnt_id,
            ino: s.stx_ino,
            mode: u32::from(s.stx_mode),
            uid: s.stx_uid,
            gid: s.stx_gid,
            links: s.stx_nlink,
            rdev: (s.stx_rdev_major, s.stx_rdev_minor),
            size: s.stx_size,
            blocks: s.stx_blocks,
            atime: (s.stx_atime.tv_sec, s.stx_atime.tv_nsec),
            mtime: (s.stx_mtime.tv_sec, s.stx_mtime.tv_nsec),
        })
    }

    pub fn kind(&self) -> FileType {
        FileType::from_raw_mode(self.mode)
    }

    pub fn is_dir(&self) -> bool {
        self.kind() == FileType::Directory
    }

    pub fn is_file(&self) -> bool {
        self.kind() == FileType::RegularFile
    }

    pub fn same_file(&self, other: &Self) -> bool {
        self.dev == other.dev && self.ino == other.ino
    }

    /// The same contents, as far as size and date can tell.
    pub fn unchanged(&self, other: &Self) -> bool {
        self.same_file(other) && self.size == other.size && self.mtime == other.mtime
    }

    pub fn is_sparse(&self) -> bool {
        self.blocks.saturating_mul(512) < self.size
    }
}

/// Metadata that could not be kept, and in how many files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Losses(BTreeMap<&'static str, u64>);

impl Losses {
    pub fn add(&mut self, what: &'static str) {
        *self.0.entry(what).or_default() += 1;
    }

    pub fn merge(&mut self, other: Self) {
        for (what, n) in other.0 {
            *self.0.entry(what).or_default() += n;
        }
    }

    pub fn describe(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|(what, n)| {
                let files = if *n == 1 { "fichero" } else { "ficheros" };
                format!("no se conserva {what} en {n} {files}")
            })
            .collect()
    }
}

/// How to reach the object: an open file, or a path not to be followed.
pub enum Object<'a> {
    File(&'a File),
    Path(&'a Path),
}

impl Object<'_> {
    fn list(&self, buffer: &mut [u8]) -> rustix::io::Result<usize> {
        match self {
            Self::File(f) => flistxattr(f, buffer),
            Self::Path(p) => llistxattr(*p, buffer),
        }
    }

    fn get(&self, name: &OsStr, buffer: &mut [u8]) -> rustix::io::Result<usize> {
        match self {
            Self::File(f) => fgetxattr(f, name, buffer),
            Self::Path(p) => lgetxattr(*p, name, buffer),
        }
    }

    fn set(&self, name: &OsStr, value: &[u8]) -> rustix::io::Result<()> {
        match self {
            Self::File(f) => fsetxattr(f, name, value, XattrFlags::empty()),
            Self::Path(p) => lsetxattr(*p, name, value, XattrFlags::empty()),
        }
    }
}

/// Reads with a growing buffer: attributes may change size in between.
fn read_all(
    first: usize,
    read: impl Fn(&mut [u8]) -> rustix::io::Result<usize>,
) -> rustix::io::Result<Vec<u8>> {
    let mut buffer = vec![0; first];
    loop {
        match read(&mut buffer) {
            Ok(n) => {
                buffer.truncate(n);
                return Ok(buffer);
            }
            Err(Errno::RANGE) if buffer.len() < 1 << 20 => {
                let len = buffer.len() * 8;
                buffer.resize(len, 0);
            }
            Err(e) => return Err(e),
        }
    }
}

/// Extended attributes, and with them the access lists. Tells if there were
/// any.
fn copy_xattrs(from: &Object, to: &Object, losses: &mut Losses) -> bool {
    let names = match read_all(256, |b| from.list(b)) {
        Ok(names) => names,
        Err(Errno::OPNOTSUPP | Errno::NOSYS) => return false,
        Err(_) => {
            losses.add("los atributos extendidos");
            return false;
        }
    };
    for name in names.split(|&b| b == 0).filter(|n| !n.is_empty()) {
        let name = OsStr::from_bytes(name);
        let copied = read_all(256, |b| from.get(name, b)).and_then(|value| to.set(name, &value));
        // Labels of the security modules belong to the destination.
        if copied.is_err() && !name.as_bytes().starts_with(b"security.") {
            losses.add(if name.as_bytes().starts_with(b"system.posix_acl") {
                "la lista de acceso (ACL)"
            } else {
                "los atributos extendidos"
            });
        }
    }
    !names.is_empty()
}

pub fn times(stat: &Stat) -> Timestamps {
    let spec = |(sec, nsec): (i64, u32)| Timespec {
        tv_sec: sec,
        tv_nsec: i64::from(nsec),
    };
    Timestamps {
        last_access: spec(stat.atime),
        last_modification: spec(stat.mtime),
    }
}

/// Owner, attributes, permissions and dates, in the order in which none
/// undoes another. `created` is what the new file has now.
pub fn preserve(from: &Object, stat: &Stat, to: &File, created: &Stat, losses: &mut Losses) {
    let mut mode = stat.mode & 0o7777;
    let same_owner = (stat.uid, stat.gid) == (created.uid, created.gid);
    if !same_owner {
        let owner = fchown(
            to,
            Some(Uid::from_raw(stat.uid)),
            Some(Gid::from_raw(stat.gid)),
        );
        if owner.is_err() {
            // The group alone may still be possible.
            let group =
                stat.gid == created.gid || fchown(to, None, Some(Gid::from_raw(stat.gid))).is_ok();
            // These bits would now act for someone else.
            mode &= !0o4000;
            if !group {
                mode &= !0o2000;
            }
            losses.add("el propietario");
        }
    }
    // An access list changes the permissions too.
    let extra = copy_xattrs(from, &Object::File(to), losses);
    let right = same_owner && !extra && created.mode & 0o7777 == mode;
    if !right && fchmod(to, Mode::from_raw_mode(mode)).is_err() {
        losses.add("los permisos");
    }
    if futimens(to, &times(stat)).is_err() {
        losses.add("la fecha");
    }
}

/// The same for what cannot be opened: links, pipes and devices.
pub fn preserve_path(from: &Path, stat: &Stat, to: &Path, losses: &mut Losses) {
    use rustix::fs::{chmodat, chownat, utimensat};
    let created = Stat::of(to).map(|s| (s.uid, s.gid)).unwrap_or((0, 0));
    if (stat.uid, stat.gid) != created
        && chownat(
            CWD,
            to,
            Some(Uid::from_raw(stat.uid)),
            Some(Gid::from_raw(stat.gid)),
            AtFlags::SYMLINK_NOFOLLOW,
        )
        .is_err()
    {
        losses.add("el propietario");
    }
    copy_xattrs(&Object::Path(from), &Object::Path(to), losses);
    if stat.kind() != FileType::Symlink
        && chmodat(
            CWD,
            to,
            Mode::from_raw_mode(stat.mode & 0o777),
            AtFlags::empty(),
        )
        .is_err()
    {
        losses.add("los permisos");
    }
    if utimensat(CWD, to, &times(stat), AtFlags::SYMLINK_NOFOLLOW).is_err() {
        losses.add("la fecha");
    }
}
