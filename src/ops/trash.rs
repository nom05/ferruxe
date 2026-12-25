use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use rustix::io::Errno;

use serde::{Deserialize, Serialize};

use super::meta::Stat;
use super::sys::Sys;
use crate::confine::real;

/// The trash of freedesktop.org: one for the user, and one at the top of
/// each other file system.
#[derive(Debug, Clone)]
pub struct Trash {
    home: PathBuf,
    uid: u32,
    /// Nothing above this is looked at. Only for tests.
    ceiling: Option<PathBuf>,
}

/// A note of where a trashed file was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    #[serde(with = "crate::config::state::path")]
    pub path: PathBuf,
    pub text: Vec<u8>,
}

/// Longest name: with room for a number and `.trashinfo`.
const MAX_NAME: usize = 230;

struct Place {
    dir: PathBuf,
    /// Paths are noted from here, except in the trash of the user.
    top: Option<PathBuf>,
}

impl Trash {
    /// `home` is `$XDG_DATA_HOME/Trash`.
    pub fn new(home: PathBuf) -> Self {
        Self {
            home,
            uid: rustix::process::getuid().as_raw(),
            ceiling: None,
        }
    }

    /// The trash of the user.
    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn from_env(home: &Path) -> Self {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        Self::new(data.join("Trash"))
    }

    #[must_use]
    pub fn with_ceiling(mut self, ceiling: PathBuf) -> Self {
        self.ceiling = Some(ceiling);
        self
    }

    /// Whether the path is inside some trash, as far as its text tells.
    pub fn holds(&self, path: &Path) -> bool {
        if path.starts_with(&self.home) {
            return true;
        }
        let own = format!(".Trash-{}", self.uid);
        path.ancestors().skip(1).any(|dir| {
            dir.file_name() == Some(OsStr::new(&own))
                || (dir.file_name() == Some(OsStr::new(&self.uid.to_string()))
                    && dir.parent().and_then(Path::file_name) == Some(OsStr::new(".Trash")))
        })
    }

    /// Whether a directory without links on its way is where some trash keeps
    /// its files. The text of a path is not enough here: anyone can make a
    /// directory with the name of a trash.
    pub fn keeps(&self, dir: &Path) -> bool {
        if real(&self.home.join("files")).is_ok_and(|files| dir.starts_with(files)) {
            return true;
        }
        dir.ancestors()
            .filter(|files| files.file_name() == Some(OsStr::new("files")))
            .filter_map(Path::parent)
            .any(|trash| self.tops_a_disk(trash))
    }

    /// Whether it is one of those that `place` uses in other file systems.
    fn tops_a_disk(&self, trash: &Path) -> bool {
        let (Some(name), Some(parent)) = (trash.file_name(), trash.parent()) else {
            return false;
        };
        let top = if *name == *format!(".Trash-{}", self.uid) {
            parent
        } else if *name == *self.uid.to_string()
            && parent.file_name() == Some(OsStr::new(".Trash"))
            && let Some(top) = parent.parent()
        {
            top
        } else {
            return false;
        };
        let disk = |dir: &Path| Stat::of(dir).ok().map(|s| (s.dev, s.mount));
        Stat::of(trash).is_ok_and(|s| s.is_dir() && s.uid == self.uid)
            && (self.ceiling.as_deref() == Some(top)
                || top.parent().is_none_or(|above| disk(above) != disk(top)))
    }

    /// The trashes that a `:trash empty` in `near` would empty: the one of
    /// the user and, on another file system, the one of its top directory.
    pub fn to_empty(&self, near: &Path) -> Vec<PathBuf> {
        let mut found = vec![self.home.clone()];
        let Ok(near) = fs::canonicalize(near) else {
            return found;
        };
        let Ok(disk) = Stat::of(&near).map(|s| s.dev) else {
            return found;
        };
        for dir in near.ancestors() {
            if self.ceiling.as_deref().is_some_and(|c| !dir.starts_with(c))
                || Stat::of(dir).map_or(true, |s| s.dev != disk)
            {
                break;
            }
            let shared = dir.join(".Trash").join(self.uid.to_string());
            let own = dir.join(format!(".Trash-{}", self.uid));
            for trash in [shared, own] {
                let mine = Stat::of(&trash).is_ok_and(|s| s.is_dir() && s.uid == self.uid);
                if mine && trash != self.home {
                    found.push(trash);
                }
            }
        }
        found
    }

    /// The trash that a file can reach with a rename.
    fn place(&self, file: &Path) -> io::Result<Place> {
        let parent = fs::canonicalize(file.parent().unwrap_or(Path::new("/")))?;
        let here = Stat::of(&parent)?;
        let reachable = |s: &Stat| (s.dev, s.mount) == (here.dev, here.mount);
        // The trash may not exist yet: what counts is where it would be.
        let base = self.home.ancestors().find_map(|dir| {
            let real = fs::canonicalize(dir).ok()?;
            Stat::of(&real).ok()
        });
        if base.as_ref().is_some_and(reachable) {
            create_private(&self.home)?;
            return Ok(Place {
                dir: self.home.clone(),
                top: None,
            });
        }
        let mut top = parent.as_path();
        while let Some(above) = top.parent() {
            if self.ceiling.as_deref() == Some(top) || !Stat::of(above).is_ok_and(|s| reachable(&s))
            {
                break;
            }
            top = above;
        }
        // The shared directory only counts if it is a sticky directory, and
        // never through a link: anyone could have put it there.
        let shared = top.join(".Trash");
        if Stat::of(&shared).is_ok_and(|s| s.is_dir() && s.mode & 0o1000 != 0) {
            let dir = shared.join(self.uid.to_string());
            if self.create_own(&dir).is_ok() {
                return Ok(Place {
                    dir,
                    top: Some(top.to_path_buf()),
                });
            }
        }
        let dir = top.join(format!(".Trash-{}", self.uid));
        self.create_own(&dir)?;
        Ok(Place {
            dir,
            top: Some(top.to_path_buf()),
        })
    }

    fn create_own(&self, dir: &Path) -> io::Result<()> {
        match DirBuilder::new().mode(0o700).create(dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        let stat = Stat::of(dir)?;
        if stat.is_dir() && stat.uid == self.uid {
            Ok(())
        } else {
            Err(Errno::PERM.into())
        }
    }

    /// Reserves a place for a file: writes its note and says where to move
    /// it. The note must be removed if the move fails.
    pub fn reserve(&self, file: &Path) -> io::Result<(PathBuf, Info)> {
        self.reserve_as(file, file.file_name().ok_or(Errno::INVAL)?)
    }

    fn reserve_as(&self, file: &Path, wanted: &OsStr) -> io::Result<(PathBuf, Info)> {
        let place = self.place(file)?;
        let (files, infos) = (place.dir.join("files"), place.dir.join("info"));
        create_private(&files)?;
        create_private(&infos)?;
        let name = file.file_name().ok_or(Errno::INVAL)?;
        let noted = match &place.top {
            Some(top) => {
                let parent = fs::canonicalize(file.parent().unwrap_or(Path::new("/")))?;
                let real = parent.join(name);
                real.strip_prefix(top)
                    .map_or(real.clone(), Path::to_path_buf)
            }
            None => file.to_path_buf(),
        };
        let now = jiff::ZonedDateTime::now();
        let text = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            encode(&noted),
            now.strftime("%Y-%m-%dT%H:%M:%S")
        )
        .into_bytes();
        for n in 1..u32::MAX {
            let name = numbered(wanted, n);
            let mut info_name = name.clone();
            info_name.push(".trashinfo");
            let path = infos.join(info_name);
            let mut note = match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(note) => note,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            };
            let target = files.join(&name);
            // A file without its note may be there already.
            if Stat::of(&target).is_ok() {
                let _ = fs::remove_file(&path);
                continue;
            }
            if let Err(e) = note.write_all(&text) {
                let _ = fs::remove_file(&path);
                return Err(e);
            }
            return Ok((target, Info { path, text }));
        }
        Err(Errno::EXIST.into())
    }

    /// Moves a file to the trash with a rename, never with a copy.
    pub fn put(&self, sys: &dyn Sys, file: &Path) -> io::Result<(PathBuf, Info)> {
        let place = self.reserve(file)?;
        Self::fill(sys, file, place)
    }

    /// The same for what an undo takes away. Older steps may still have to
    /// return files to the names they had in the trash, so this uses one of
    /// its own.
    pub fn put_apart(&self, sys: &dyn Sys, file: &Path) -> io::Result<(PathBuf, Info)> {
        let name = file.file_name().ok_or(Errno::INVAL)?.as_bytes();
        let mut wanted = name[..name.len().min(MAX_NAME - 20)].to_vec();
        let now = jiff::Timestamp::now().as_nanosecond();
        wanted.extend(format!("_{now:x}").bytes());
        let place = self.reserve_as(file, OsStr::from_bytes(&wanted))?;
        Self::fill(sys, file, place)
    }

    fn fill(
        sys: &dyn Sys,
        file: &Path,
        (target, info): (PathBuf, Info),
    ) -> io::Result<(PathBuf, Info)> {
        match sys.rename(file, &target) {
            Ok(()) => Ok((target, info)),
            Err(e) => {
                let _ = fs::remove_file(&info.path);
                Err(e)
            }
        }
    }

    /// The note of a trashed file, if it has one.
    pub fn info(file: &Path) -> Option<Info> {
        let mut name = file.file_name()?.to_os_string();
        name.push(".trashinfo");
        let path = file.parent()?.parent()?.join("info").join(name);
        let text = fs::read(&path).ok()?;
        Some(Info { path, text })
    }
}

fn create_private(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

fn numbered(name: &OsStr, n: u32) -> OsString {
    let bytes = name.as_bytes();
    let mut out = bytes[..bytes.len().min(MAX_NAME)].to_vec();
    if n > 1 {
        out.extend(format!("_{n}").bytes());
    }
    OsString::from_vec(out)
}

fn encode(path: &Path) -> String {
    let mut out = String::new();
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::sys::Real;
    use super::*;

    #[test]
    fn trashed_files_have_a_note_and_never_collide() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = Trash::new(tmp.path().join("data/Trash"));
        let name = OsStr::from_bytes(b"a \xff%\n\xc3\xb1");
        let file = tmp.path().join(name);
        let mut targets = Vec::new();
        for i in 0..2 {
            fs::write(&file, i.to_string()).unwrap();
            targets.push(trash.put(&Real, &file).unwrap());
        }
        assert!(!file.exists());
        assert_ne!(targets[0].0, targets[1].0);
        assert_eq!(fs::read(&targets[1].0).unwrap(), b"1");
        let note = String::from_utf8(fs::read(&targets[0].1.path).unwrap()).unwrap();
        assert!(note.starts_with("[Trash Info]\nPath=/"), "{note}");
        assert!(
            note.contains("/a%20%FF%25%0A%C3%B1\nDeletionDate=20"),
            "{note}"
        );
        assert!(trash.holds(&targets[0].0));
        assert!(!trash.holds(&file));
        assert_eq!(Trash::info(&targets[0].0).unwrap().path, targets[0].1.path);
    }

    #[test]
    fn a_failed_move_leaves_no_note() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = Trash::new(tmp.path().join("Trash"));
        assert!(trash.put(&Real, &tmp.path().join("nada")).is_err());
        let notes = fs::read_dir(tmp.path().join("Trash/info")).unwrap().count();
        assert_eq!(notes, 0);
    }
}
