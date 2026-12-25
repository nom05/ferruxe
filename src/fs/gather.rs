//! Reading files of any directories, one by one, as if they were in one.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::compare::Side;
use super::list::{Entry, Listing, entry, workers};
use super::sort::Sort;
use crate::confine::{Judge, Limit, Refused};

/// A path that a list remembers, whether there is a file or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub path: PathBuf,
    /// Where one of our operations took the file, while it has not come back.
    pub away: Option<PathBuf>,
    /// What a comparison said of it.
    pub sign: Option<Side>,
}

impl Member {
    pub fn new(path: PathBuf, sign: Option<Side>) -> Self {
        Self {
            path,
            away: None,
            sign,
        }
    }
}

fn read(members: &[&Member]) -> Vec<Entry> {
    let mut last: Option<Arc<Path>> = None;
    let read = members.iter().filter_map(|member| {
        let dir = member.path.parent()?;
        let mut found = entry(&member.path)?;
        let shared = match last.take() {
            Some(known) if *known == *dir => known,
            _ => Arc::from(dir),
        };
        last = Some(shared.clone());
        found.dir = Some(shared);
        found.sign = member.sign;
        Some(found)
    });
    read.collect()
}

/// Those that exist, once each. Blocks: call it from a worker.
pub fn gather(origin: &Path, members: &[Member], sort: Sort) -> Listing {
    read_all(origin, members, sort, None)
}

/// The same without those beyond the limit, that are told apart. The error is
/// that the directory it was made from is.
pub fn gather_within(
    origin: &Path,
    members: &[Member],
    sort: Sort,
    limit: Option<&Limit>,
) -> Result<Listing, Refused> {
    if let Some(limit) = limit {
        limit.admits(origin)?;
    }
    Ok(read_all(origin, members, sort, limit))
}

fn read_all(origin: &Path, members: &[Member], sort: Sort, limit: Option<&Limit>) -> Listing {
    // A path may be remembered twice: by a file that was taken away and by
    // another that got its name.
    let here: HashSet<&OsStr> = members
        .iter()
        .filter(|m| m.away.is_none())
        .map(|m| m.path.as_os_str())
        .collect();
    let mut seen: HashSet<&OsStr> = HashSet::with_capacity(members.len());
    let mut wanted: Vec<&Member> = members
        .iter()
        .filter(|m| m.away.is_none() || !here.contains(m.path.as_os_str()))
        .filter(|m| seen.insert(m.path.as_os_str()))
        .collect();
    let mut outside = Vec::new();
    if let Some(mut judge) = limit.map(Judge::new) {
        wanted.retain(|m| {
            let inside = judge.has(&m.path);
            if inside == Ok(false) {
                outside.push(m.path.clone());
            }
            // Where nobody can look there is no file to show.
            inside == Ok(true)
        });
    }
    let size = wanted.len().div_ceil(workers(wanted.len())).max(1);
    let mut entries: Vec<Entry> = std::thread::scope(|scope| {
        let mut chunks = wanted.chunks(size);
        let first = chunks.next().unwrap_or_default();
        let rest: Vec<_> = chunks
            .map(|chunk| scope.spawn(move || read(chunk)))
            .collect();
        let mut out = read(first);
        for worker in rest {
            out.extend(worker.join().expect("listing worker"));
        }
        out
    });
    sort.apply(&mut entries);
    Listing {
        dir: origin.to_path_buf(),
        entries,
        sort,
        archive: None,
        outside,
    }
}
