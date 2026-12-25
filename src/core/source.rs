use std::path::{Path, PathBuf};

/// Where the files of a pane come from.
#[derive(Debug, Clone, Eq)]
pub enum Source {
    Dir(PathBuf),
    /// A directory of an archive, as if the archive were one more.
    Archive {
        file: PathBuf,
        dir: PathBuf,
    },
    /// Files of any directories: the number of the list, and the directory
    /// that the pane showed when it was made.
    List {
        id: u64,
        origin: PathBuf,
    },
}

impl Default for Source {
    fn default() -> Self {
        Self::Dir(PathBuf::new())
    }
}

/// The same place. Whether a path leads into an archive is only known once it
/// is read, so that does not tell two of them apart.
impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.list() == other.list() && (self.list().is_some() || self.dir() == other.dir())
    }
}

impl From<PathBuf> for Source {
    fn from(dir: PathBuf) -> Self {
        Self::Dir(dir)
    }
}

impl Source {
    /// The directory shown or, for a list, the one it was made from.
    pub fn dir(&self) -> &Path {
        match self {
            Self::Dir(dir) | Self::Archive { dir, .. } | Self::List { origin: dir, .. } => dir,
        }
    }

    pub fn list(&self) -> Option<u64> {
        match self {
            Self::List { id, .. } => Some(*id),
            _ => None,
        }
    }
}
