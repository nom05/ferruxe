//! What has to be looked at in the disk before the pane changes. Blocks: it is
//! done in a worker, and `core` decides again when it comes back.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::find::Search;
use super::say::outside;
use super::{Cancel, News, practice};
use crate::config::state::encode;
use crate::confine::{Judge, Limit, Refused};
use crate::fs::archive;

#[derive(Debug, Clone, PartialEq)]
pub struct Errand {
    pub id: u64,
    pub limit: Option<Limit>,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// Which directory shows a path.
    Place(PathBuf),
    /// Which of these files can be in a list.
    Sift(Vec<PathBuf>),
    Find(Search, Cancel),
    /// A new directory to practise in, there.
    Practice(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Place {
        dir: PathBuf,
        /// It is a file of that directory.
        file: Option<PathBuf>,
    },
    Sifted {
        there: Vec<PathBuf>,
        missing: usize,
        outside: usize,
    },
    Found(Value),
    Practice(PathBuf),
}

impl Errand {
    pub fn run(self) -> News {
        let limit = self.limit.as_ref();
        let outcome = match self.what {
            What::Place(path) => place(path, limit),
            What::Sift(paths) => Ok(sift(paths, limit)),
            What::Find(search, cancel) => search.run(limit, &cancel).map(Outcome::Found),
            What::Practice(base) => admit(&base, limit).and_then(|()| {
                let made = practice::create(&base);
                made.map(Outcome::Practice)
                    .map_err(|e| format!("{}: {e}. Nothing has changed.", encode(&base)))
            }),
        };
        News::Done {
            id: self.id,
            outcome,
        }
    }
}

pub(super) fn admit(path: &Path, limit: Option<&Limit>) -> Result<(), String> {
    match limit.map(|limit| (limit, limit.admits(path))) {
        None | Some((_, Ok(()))) => Ok(()),
        Some((limit, Err(Refused::Outside))) => Err(outside(limit)),
        Some((_, Err(Refused::Failed(_)))) => Err(format!("{} cannot be read.", encode(path))),
    }
}

fn place(path: PathBuf, limit: Option<&Limit>) -> Result<Outcome, String> {
    // What a link leads to counts, as when the user goes into it.
    let is_dir = fs::metadata(&path).is_ok_and(|meta| meta.is_dir());
    let parent = path.parent().filter(|_| !is_dir).map(Path::to_path_buf);
    let Some(parent) = parent else {
        admit(&path, limit)?;
        return Ok(Outcome::Place {
            dir: path,
            file: None,
        });
    };
    // Before looking: what is outside is not told.
    admit(&parent, limit)?;
    match fs::symlink_metadata(&path) {
        Ok(_) => Ok(Outcome::Place {
            dir: parent,
            file: Some(path),
        }),
        Err(_) if archive::split(&path).is_some() => Err(format!(
            "{} is inside an archive, and you cannot go there. Point at the archive and ask the \
             user to go in.",
            encode(&path)
        )),
        Err(e) => Err(format!("{}: {e}. Nothing has changed.", encode(&path))),
    }
}

fn sift(paths: Vec<PathBuf>, limit: Option<&Limit>) -> Outcome {
    let mut judge = limit.map(Judge::new);
    let (mut missing, mut outside) = (0, 0);
    let mut seen = HashSet::new();
    let there = paths.into_iter().filter(|path| {
        if !seen.insert(path.clone()) {
            return false;
        }
        if judge.as_mut().is_some_and(|j| j.has(path) == Ok(false)) {
            outside += 1;
            return false;
        }
        let is_there = path.file_name().is_some() && fs::symlink_metadata(path).is_ok();
        missing += usize::from(!is_there);
        is_there
    });
    Outcome::Sifted {
        there: there.collect(),
        missing,
        outside,
    }
}
