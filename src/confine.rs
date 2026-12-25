//! The directory that ferruxe does not leave by itself: `confine`. What it is
//! follows links; who only has the text of a path can seldom tell.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::i18n::Text;
use crate::ops::explain;

/// Links followed by hand before giving up, as the kernel does.
const MAX_LINKS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    /// As it is in the configuration, for what is said of it.
    written: Arc<Path>,
    /// With its links followed, to compare.
    real: Arc<Path>,
}

/// Why a place cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// It is beyond the limit.
    Outside,
    Failed(Text),
}

impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Self {
        Self::Failed(explain(&e))
    }
}

impl Limit {
    /// The limit that a value of the configuration gives. The error says why
    /// it gives none. Blocks.
    pub fn read(text: &str) -> Result<Self, Text> {
        let path = Path::new(text);
        if text.is_empty() {
            return Err("config-confine-empty".into());
        }
        if !path.is_absolute() {
            return Err(Text::new("config-confine-relative").with("text", text));
        }
        if path.components().any(|c| c == Component::ParentDir) {
            return Err(Text::new("config-confine-dots").with("text", text));
        }
        let at = |why: Text| Text::new("error-at").with("path", text).with("why", why);
        let real = fs::canonicalize(path).map_err(|e| at(explain(&e)))?;
        if !real.is_dir() {
            return Err(at("error-not-dir".into()));
        }
        // `/x/` and `/x` are the same place.
        let written: PathBuf = path.components().collect();
        Ok(Self {
            written: written.into(),
            real: real.into(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.written
    }

    /// The one place that decides what is inside. `real` has no links.
    fn holds(&self, real: &Path) -> bool {
        real.starts_with(&self.real)
    }

    /// Whether a directory is the limit, as far as its text tells.
    pub fn is_itself(&self, dir: &Path) -> bool {
        *dir == *self.written || *dir == *self.real
    }

    /// Whether the text is enough to know that a directory is outside. The
    /// ones above the real path of the limit have no links on the way.
    pub fn is_under(&self, dir: &Path) -> bool {
        *dir != *self.real && self.real.starts_with(dir)
    }

    pub fn refusal(&self) -> Text {
        Text::new("outside-limit").with("limit", self.shown())
    }

    pub fn shown(&self) -> String {
        self.written.to_string_lossy().into_owned()
    }

    /// Whether what a path leads to is inside. Blocks.
    pub fn admits(&self, path: &Path) -> Result<(), Refused> {
        if self.holds(&real(path)?) {
            Ok(())
        } else {
            Err(Refused::Outside)
        }
    }

    /// What is wrong with some files to open, if anything. Blocks.
    pub fn objects_to(&self, paths: &[PathBuf]) -> Option<Text> {
        paths.iter().find_map(|path| match self.admits(path) {
            Ok(()) => None,
            Err(Refused::Outside) => Some(self.refusal()),
            Err(Refused::Failed(why)) => Some(
                Text::new("error-at")
                    .with("path", path.to_string_lossy())
                    .with("why", why),
            ),
        })
    }

    /// Those of some directories that are outside. Blocks.
    pub fn strays(&self, dirs: HashSet<PathBuf>) -> HashSet<PathBuf> {
        dirs.into_iter()
            .filter(|dir| self.admits(dir) == Err(Refused::Outside))
            .collect()
    }
}

/// Where a path really is. The part that does not exist yet follows the real
/// path of what does. An archive counts as a directory that has nothing.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    resolve(path, MAX_LINKS)
}

fn resolve(path: &Path, links: usize) -> io::Result<PathBuf> {
    let error = match fs::canonicalize(path) {
        Ok(real) => return Ok(real),
        Err(e) => e,
    };
    let missing = matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    );
    // After something that does not exist, `..` leads nowhere.
    let (Some(parent), Some(name), true) = (path.parent(), path.file_name(), missing) else {
        return Err(error);
    };
    let dir = resolve(parent, links)?;
    match fs::read_link(path) {
        Ok(target) if links > 0 => resolve(&dir.join(target), links - 1),
        Ok(_) => Err(error),
        Err(_) => Ok(dir.join(name)),
    }
}

/// Decides about many files, that usually are in few directories. Blocks.
pub struct Judge<'a> {
    limit: &'a Limit,
    dirs: HashMap<PathBuf, Result<PathBuf, Text>>,
}

impl<'a> Judge<'a> {
    pub fn new(limit: &'a Limit) -> Self {
        Self {
            limit,
            dirs: HashMap::new(),
        }
    }

    /// The real directory of a file. The error is that it cannot be known.
    pub fn dir_of(&mut self, path: &Path) -> Result<&Path, Text> {
        // The root is in none.
        let dir = path.parent().unwrap_or(path);
        if !self.dirs.contains_key(dir) {
            let found = real(dir).map_err(|e| explain(&e));
            self.dirs.insert(dir.to_path_buf(), found);
        }
        match &self.dirs[dir] {
            Ok(real) => Ok(real),
            Err(why) => Err(why.clone()),
        }
    }

    /// Whether a file is inside: itself, and not what it leads to.
    pub fn has(&mut self, path: &Path) -> Result<bool, Text> {
        // What ends in `..` is not a name in its directory.
        if path.file_name().is_none() {
            return self.leads_inside(path);
        }
        let limit = self.limit;
        Ok(limit.holds(self.dir_of(path)?))
    }

    /// Whether what a file leads to is inside.
    pub fn leads_inside(&self, path: &Path) -> Result<bool, Text> {
        match self.limit.admits(path) {
            Ok(()) => Ok(true),
            Err(Refused::Outside) => Ok(false),
            Err(Refused::Failed(why)) => Err(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn t06_paths_are_compared_by_their_real_components() {
        let tmp = tempfile::tempdir().unwrap();
        let top = fs::canonicalize(tmp.path()).unwrap();
        for dir in ["ana/sub", "ana2"] {
            fs::create_dir_all(top.join(dir)).unwrap();
        }
        symlink("ana", top.join("alias")).unwrap();
        symlink("../ana2", top.join("ana/fuera")).unwrap();
        symlink("../ana2/nada", top.join("ana/roto")).unwrap();
        symlink("sub/nada", top.join("ana/pendiente")).unwrap();
        fs::write(top.join("ana/a.zip"), "").unwrap();
        for name in ["ana", "alias"] {
            let limit = Limit::read(top.join(name).to_str().unwrap()).unwrap();
            let inside = |path: &str| limit.admits(&top.join(path)).is_ok();
            for path in [
                "ana",
                "alias",
                "ana/sub",
                "alias/sub/no/existe",
                "ana/pendiente",
                "ana/a.zip/dentro/f",
                "ana2/../ana/sub",
            ] {
                assert!(inside(path), "{name}: {path}");
            }
            for path in [
                "",
                "ana2",
                "ana/fuera",
                "alias/fuera/nuevo",
                "ana/roto",
                "ana/sub/../..",
                "ana/no/../../x",
            ] {
                assert!(!inside(path), "{name}: {path}");
            }
            let mut judge = Judge::new(&limit);
            assert_eq!(judge.has(&top.join("ana/fuera")), Ok(true), "the link");
            assert_eq!(judge.has(&top.join("ana/fuera/x")), Ok(false));
            assert_eq!(judge.has(&top.join("ana")), Ok(false), "the limit");
            assert_eq!(judge.has(&top.join("ana/sub/../..")), Ok(false));
        }
    }
}
