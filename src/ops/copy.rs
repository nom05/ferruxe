use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use rustix::fs::{CWD, FileType, Mode, OFlags, SeekFrom, makedev, mknodat, seek};
use rustix::io::Errno;

use super::control::{Cancelled, Control};
use super::meta::{Losses, Object, Stat, preserve, preserve_path};
use super::sys::Sys;

/// Longest stretch between two looks at pause and cancel.
const RANGE: usize = 32 << 20;
/// Buffer of the plain copy; measured in `docs/BENCH.md`.
pub const BUFFER: usize = 1 << 20;

#[derive(Debug)]
pub enum Fail {
    Cancelled,
    Io(io::Error),
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<Errno> for Fail {
    fn from(e: Errno) -> Self {
        Self::Io(e.into())
    }
}

impl From<Cancelled> for Fail {
    fn from(_: Cancelled) -> Self {
        Self::Cancelled
    }
}

/// What one pair of file systems has refused already, so as not to insist
/// with each file.
#[derive(Default)]
pub struct Refused {
    pub clone: AtomicBool,
    pub range: AtomicBool,
}

pub struct Copier<'a> {
    pub sys: &'a dyn Sys,
    pub control: &'a Control,
    pub refused: &'a Refused,
}

fn unsupported(e: &io::Error) -> bool {
    e.raw_os_error().is_some_and(|code| {
        matches!(
            Errno::from_raw_os_error(code),
            Errno::XDEV
                | Errno::INVAL
                | Errno::NOSYS
                | Errno::OPNOTSUPP
                | Errno::PERM
                | Errno::NOTTY
        )
    })
}

/// The result of copying one file.
pub struct Copied {
    /// What was read. The source is not deleted unless it still matches.
    pub stat: Stat,
    /// Its size or date moved while it was being read.
    pub changed: bool,
}

impl Copier<'_> {
    /// Copies anything but a directory to a path that does not exist. If it
    /// fails, nothing is left there.
    pub fn copy(
        &self,
        from: &Path,
        stat: &Stat,
        to: &Path,
        sync: bool,
        buffer: &mut Vec<u8>,
        losses: &mut Losses,
    ) -> Result<Copied, Fail> {
        match stat.kind() {
            FileType::RegularFile => {
                // Read-only and close-on-exec by default; non-blocking and
                // no-follow in case it stopped being a regular file.
                let source = OpenOptions::new()
                    .read(true)
                    .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
                    .open(from)?;
                let before = Stat::of_file(&source)?;
                if !before.is_file() {
                    return Err(io::Error::other("ya no es un fichero normal").into());
                }
                let target = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    // Its own from the start: one call less for most files. The
                    // special bits come last, once the owner is right.
                    .mode(before.mode & 0o777)
                    .open(to)?;
                let result = self
                    .contents(&source, &before, &target, buffer)
                    .and_then(|()| {
                        let mine = Stat::of_file(&target)?;
                        preserve(&Object::File(&source), &before, &target, &mine, losses);
                        if sync {
                            self.sys.sync(&target)?;
                        }
                        let after = Stat::of_file(&source)?;
                        Ok(Copied {
                            stat: before,
                            changed: !before.unchanged(&after),
                        })
                    });
                if result.is_err() {
                    let _ = std::fs::remove_file(to);
                }
                result
            }
            FileType::Symlink => {
                std::os::unix::fs::symlink(std::fs::read_link(from)?, to)?;
                Ok(self.finish_special(from, stat, to, losses))
            }
            FileType::Socket => Err(io::Error::other("los sockets no se copian").into()),
            kind @ (FileType::Fifo | FileType::CharacterDevice | FileType::BlockDevice) => {
                let device = makedev(stat.rdev.0, stat.rdev.1);
                mknodat(CWD, to, kind, Mode::RUSR | Mode::WUSR, device)?;
                Ok(self.finish_special(from, stat, to, losses))
            }
            FileType::Directory | FileType::Unknown => {
                Err(io::Error::other("tipo de fichero desconocido").into())
            }
        }
    }

    fn finish_special(&self, from: &Path, stat: &Stat, to: &Path, losses: &mut Losses) -> Copied {
        preserve_path(from, stat, to, losses);
        Copied {
            stat: *stat,
            changed: false,
        }
    }

    fn contents(
        &self,
        from: &File,
        stat: &Stat,
        to: &File,
        buffer: &mut Vec<u8>,
    ) -> Result<(), Fail> {
        self.control.check()?;
        if stat.size > 0 && !self.refused.clone.load(Relaxed) {
            match self.sys.clone_file(from, to) {
                Ok(()) => {
                    self.control.add_bytes(stat.size);
                    return Ok(());
                }
                Err(e) if unsupported(&e) => self.refused.clone.store(true, Relaxed),
                Err(e) => return Err(e.into()),
            }
        }
        if !stat.is_sparse() {
            return self.range(from, to, 0, None, buffer);
        }
        // Only the stretches with data; the size is set at the end.
        let mut at = 0;
        while at < stat.size {
            let data = match seek(from, SeekFrom::Data(at)) {
                Ok(data) => data,
                Err(Errno::NXIO) => break,
                // No holes known here: copy what is left as it comes.
                Err(Errno::INVAL | Errno::OPNOTSUPP) => {
                    return self.range(from, to, at, None, buffer);
                }
                Err(e) => return Err(e.into()),
            };
            let hole = seek(from, SeekFrom::Hole(data))?;
            self.control.add_bytes(data - at);
            self.range(from, to, data, Some(hole - data), buffer)?;
            at = hole;
        }
        self.control.add_bytes(stat.size.saturating_sub(at));
        Ok(to.set_len(stat.size)?)
    }

    /// Copies `len` bytes at `offset`, or up to the end of the file.
    fn range(
        &self,
        from: &File,
        to: &File,
        mut offset: u64,
        len: Option<u64>,
        buffer: &mut Vec<u8>,
    ) -> Result<(), Fail> {
        let end = len.map(|n| offset + n);
        let left = |offset: u64, most: usize| -> usize {
            end.map_or(most, |end| {
                usize::try_from(end - offset).unwrap_or(most).min(most)
            })
        };
        while !self.refused.range.load(Relaxed) {
            self.control.check()?;
            let want = left(offset, RANGE);
            if want == 0 {
                return Ok(());
            }
            match self.sys.copy_range(from, to, offset, want) {
                // The end, or a file system that lies about it: the plain
                // copy finds out.
                Ok(0) => break,
                Ok(n) => {
                    offset += n as u64;
                    self.control.add_bytes(n as u64);
                }
                Err(e) if unsupported(&e) => self.refused.range.store(true, Relaxed),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
        if buffer.is_empty() {
            buffer.resize(BUFFER, 0);
        }
        loop {
            self.control.check()?;
            let want = left(offset, buffer.len());
            if want == 0 {
                return Ok(());
            }
            match from.read_at(&mut buffer[..want], offset) {
                Ok(0) => return Ok(()),
                Ok(n) => {
                    self.sys.write(to, &buffer[..n], offset)?;
                    offset += n as u64;
                    self.control.add_bytes(n as u64);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}
