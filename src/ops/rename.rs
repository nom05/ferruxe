//! Renaming many files at once: all of them, or none.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::meta::Stat;
use crate::i18n::Text;

type Pair = (PathBuf, PathBuf);

/// A name to leave a file under while its own is taken. It keeps the name
/// that the file had, for whoever finds it after a crash.
fn aside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Relaxed);
    let mut name = format!(".ferruxe-rename-{}-{n}-", std::process::id()).into_bytes();
    name.extend(path.file_name().unwrap_or_default().as_bytes());
    name.truncate(255);
    path.with_file_name(OsString::from_vec(name))
}

/// Only the case of the name changes, on a file system that does not tell:
/// the destination is the file itself.
fn same_but_case(from: &Path, to: &Path, stat: &Stat) -> bool {
    let lower = |p: &Path| p.to_string_lossy().to_lowercase();
    stat.links == 1
        && lower(from) == lower(to)
        && Stat::of(to).is_ok_and(|other| other.same_file(stat))
}

/// What is wrong with the new names, if anything. A file that is gone is not:
/// whoever renames them says so.
pub fn check_names(pairs: &[Pair]) -> Option<(PathBuf, Text)> {
    let wrong = check(pairs).err()?;
    let about_target = pairs.iter().all(|(from, _)| *from != wrong.0);
    about_target.then_some(wrong)
}

/// Says what forbids the whole, before anything is touched. The pairs that
/// need to step aside are returned.
pub(super) fn check(pairs: &[Pair]) -> Result<HashSet<PathBuf>, (PathBuf, Text)> {
    let sources: HashSet<&PathBuf> = pairs.iter().map(|(from, _)| from).collect();
    let mut targets = HashSet::new();
    let mut seen = HashSet::new();
    let mut apart = HashSet::new();
    for (from, to) in pairs {
        let fail = |path: &Path, why: &'static str| Err((path.to_path_buf(), Text::new(why)));
        if !seen.insert(from) {
            return fail(from, "ops-listed-twice");
        }
        if !targets.insert(to) {
            return fail(to, "ops-same-target");
        }
        let Ok(stat) = Stat::of(from) else {
            return fail(from, "error-not-found");
        };
        if Stat::of(to).is_ok() && !sources.contains(to) {
            if !same_but_case(from, to, &stat) {
                return fail(to, "error-exists");
            }
            apart.insert(from.clone());
        }
    }
    Ok(apart)
}

/// The renames, one by one, that do all the pairs without ever covering a
/// file. Targets are unique, so the pairs make chains and cycles.
pub(super) fn order(pairs: &[Pair], apart: &HashSet<PathBuf>) -> Vec<Pair> {
    let by_source: HashMap<&PathBuf, usize> = pairs
        .iter()
        .enumerate()
        .map(|(i, (from, _))| (from, i))
        .collect();
    let mut done = vec![false; pairs.len()];
    let mut steps = Vec::new();
    for start in 0..pairs.len() {
        if done[start] {
            continue;
        }
        // Follows what is in the way, up to a free name or back to the start.
        let mut chain = vec![start];
        let mut cycle = apart.contains(&pairs[start].0);
        while let Some(&next) = by_source.get(&pairs[chain[chain.len() - 1]].1) {
            if next == start {
                cycle = true;
                break;
            }
            if done[next] {
                break;
            }
            chain.push(next);
        }
        for &i in &chain {
            done[i] = true;
        }
        let (from, to) = &pairs[start];
        let held = cycle.then(|| aside(from));
        if let Some(held) = &held {
            steps.push((from.clone(), held.clone()));
        }
        for &i in chain.iter().skip(usize::from(cycle)).rev() {
            steps.push(pairs[i].clone());
        }
        if let Some(held) = held {
            steps.push((held, to.clone()));
        }
    }
    steps
}
