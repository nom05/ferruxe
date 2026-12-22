use std::fs::File;
use std::io;
use std::path::Path;

use rustix::fs::{CWD, RenameFlags, renameat_with};
use rustix::io::Errno;

/// The system calls that can fail in interesting ways. Tests replace some.
pub trait Sys: Send + Sync {
    /// Renames without ever replacing the destination.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
            // Some file systems do not know the flag. Looking first leaves a
            // tiny window, and is all that can be done there.
            Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
                if to.symlink_metadata().is_ok() {
                    return Err(Errno::EXIST.into());
                }
                std::fs::rename(from, to)
            }
            other => Ok(other?),
        }
    }

    fn clone_file(&self, from: &File, to: &File) -> io::Result<()> {
        Ok(rustix::fs::ioctl_ficlone(to, from)?)
    }

    /// Copies up to `len` bytes at `offset` of both files.
    fn copy_range(&self, from: &File, to: &File, offset: u64, len: usize) -> io::Result<usize> {
        let (mut a, mut b) = (offset, offset);
        Ok(rustix::fs::copy_file_range(
            from,
            Some(&mut a),
            to,
            Some(&mut b),
            len,
        )?)
    }

    fn write(&self, to: &File, data: &[u8], offset: u64) -> io::Result<()> {
        std::os::unix::fs::FileExt::write_all_at(to, data, offset)
    }

    /// The user that the program acts as.
    fn user(&self) -> u32 {
        rustix::process::geteuid().as_raw()
    }

    /// Waits until a file or directory is on the disk.
    fn sync(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    /// Waits until a whole file system is on the disk.
    fn sync_fs(&self, file: &File) -> io::Result<()> {
        Ok(rustix::fs::syncfs(file)?)
    }
}

pub struct Real;

impl Sys for Real {}
