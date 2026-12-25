//! Looking for files for Claude: by name, type, size and date. Never by what
//! is in them. Blocks: it is done in a worker.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use globset::{GlobBuilder, GlobMatcher};
use ignore::WalkBuilder;
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde_json::{Value, json};

use super::errand::admit;
use super::{Cancel, describe};
use crate::config::state::encode;
use crate::confine::Limit;
use crate::fs::{Entry, Kind, entry};

/// The most files that are given.
pub const MAX_FOUND: usize = 1000;
/// How long it looks.
pub const MAX_TIME: Duration = Duration::from_secs(10);
/// Claude Code does not take an answer longer than 500 000 characters.
const MAX_BYTES: usize = 400 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    File,
    Dir,
    Link,
}

impl Type {
    pub const ALL: [(&'static str, Self); 3] = [
        ("file", Self::File),
        ("directory", Self::Dir),
        ("link", Self::Link),
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    pub dir: PathBuf,
    pub pattern: Option<String>,
    pub kind: Option<Type>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub after: Option<String>,
    pub before: Option<String>,
    pub recursive: bool,
    pub hidden: bool,
    pub most: usize,
}

/// A date alone is the start of that day, where the user is.
fn moment(text: Option<&str>) -> Result<Option<Timestamp>, String> {
    let Some(text) = text else { return Ok(None) };
    if let Ok(exact) = text.parse::<Timestamp>() {
        return Ok(Some(exact));
    }
    let local = text.parse::<DateTime>().ok();
    let local = local.and_then(|time| TimeZone::system().to_timestamp(time).ok());
    match local {
        Some(time) => Ok(Some(time)),
        None => Err(format!(
            "{} is not a date such as 2026-01-31 or 2026-01-31T10:00:00Z.",
            Value::from(text)
        )),
    }
}

fn glob(text: Option<&str>) -> Result<Option<GlobMatcher>, String> {
    let Some(text) = text else { return Ok(None) };
    if text.contains('/') {
        return Err("The pattern is for the name alone: it cannot have `/`.".into());
    }
    // Lowercase matches either case, as when the user searches.
    let any_case = !text.chars().any(char::is_uppercase);
    let glob = GlobBuilder::new(text).case_insensitive(any_case).build();
    glob.map(|glob| Some(glob.compile_matcher()))
        .map_err(|e| format!("The pattern is wrong: {e}."))
}

impl Search {
    fn wants(&self, entry: &Entry, after: Option<Timestamp>, before: Option<Timestamp>) -> bool {
        let kind = match self.kind {
            None => true,
            Some(Type::File) => entry.kind == Kind::File,
            Some(Type::Dir) => entry.kind == Kind::Dir,
            Some(Type::Link) => entry.kind == Kind::Symlink,
        };
        // The size of a directory is not that of what it has.
        let sized = self.min_size.is_some() || self.max_size.is_some();
        let size = !sized
            || entry.kind == Kind::File
                && self.min_size.is_none_or(|min| entry.size >= min)
                && self.max_size.is_none_or(|max| entry.size <= max);
        kind && size && {
            let time = (entry.mtime.0, i64::from(entry.mtime.1));
            let split = |t: Timestamp| {
                let nanos = t.as_nanosecond();
                let second = nanos.div_euclid(1_000_000_000) as i64;
                (second, nanos.rem_euclid(1_000_000_000) as i64)
            };
            after.is_none_or(|t| time >= split(t)) && before.is_none_or(|t| time < split(t))
        }
    }

    pub fn run(&self, limit: Option<&Limit>, cancel: &Cancel) -> Result<Value, String> {
        self.run_for(limit, cancel, MAX_TIME)
    }

    fn run_for(
        &self,
        limit: Option<&Limit>,
        cancel: &Cancel,
        time: Duration,
    ) -> Result<Value, String> {
        let start = Instant::now();
        let pattern = glob(self.pattern.as_deref())?;
        let after = moment(self.after.as_deref())?;
        let before = moment(self.before.as_deref())?;
        admit(&self.dir, limit)?;
        match fs::metadata(&self.dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(format!("{} is not a directory.", encode(&self.dir))),
            Err(e) => return Err(format!("{}: {e}.", encode(&self.dir))),
        }
        // A link to a directory is walked, but none of those inside.
        let root = self.dir.join("");
        let mut builder = WalkBuilder::new(&root);
        builder
            .standard_filters(false)
            .follow_links(false)
            .sort_by_file_name(|a, b| a.cmp(b));
        if !self.recursive {
            builder.max_depth(Some(1));
        }
        let skipped = Arc::new(AtomicUsize::new(0));
        if !self.hidden {
            let skipped = skipped.clone();
            builder.filter_entry(move |found| {
                let name = found.file_name().as_encoded_bytes();
                let hidden = found.depth() > 0 && name.starts_with(b".");
                skipped.fetch_add(usize::from(hidden), Ordering::Relaxed);
                !hidden
            });
        }
        let mut found: Vec<Value> = Vec::new();
        let (mut unreadable, mut size) = (0, 0);
        let mut cut = None;
        for step in builder.build() {
            if cancel.is_set() {
                return Err("Cancelled.".into());
            }
            if start.elapsed() >= time {
                cut = Some("time: not everything has been looked at");
                break;
            }
            let Ok(step) = step else {
                unreadable += 1;
                continue;
            };
            if step.depth() == 0 {
                continue;
            }
            if pattern
                .as_ref()
                .is_some_and(|p| !p.is_match(Path::new(step.file_name())))
            {
                continue;
            }
            // It may be gone by now.
            let Some(entry) = entry(step.path()) else {
                continue;
            };
            if !self.wants(&entry, after, before) {
                continue;
            }
            if found.len() == self.most {
                cut = Some("results: there are more");
                break;
            }
            let file = describe(step.path(), &entry);
            size += file.to_string().len() + 1;
            if size > MAX_BYTES {
                cut = Some("size of the answer: there are more");
                break;
            }
            found.push(file);
        }
        let mut out = json!({
            "directory": encode(&self.dir),
            "count": found.len(),
            "cut": cut.is_some(),
            "found": found,
        });
        if let Some(why) = cut {
            out["cut_by"] = json!(why);
        }
        if unreadable > 0 {
            out["unreadable_directories"] = json!(unreadable);
        }
        let skipped = skipped.load(Ordering::Relaxed);
        if skipped > 0 {
            out["hidden_left_out"] = json!(skipped);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k13_time_and_cancelling_stop_the_search() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..10 {
            fs::write(tmp.path().join(i.to_string()), "").unwrap();
        }
        let search = Search {
            dir: tmp.path().into(),
            pattern: None,
            kind: None,
            min_size: None,
            max_size: None,
            after: None,
            before: None,
            recursive: true,
            hidden: false,
            most: MAX_FOUND,
        };
        let cancel = Cancel::default();
        let found = search.run_for(None, &cancel, Duration::ZERO).unwrap();
        assert_eq!((&found["cut"], &found["count"]), (&json!(true), &json!(0)));
        assert!(found["cut_by"].as_str().unwrap().starts_with("time"));
        assert_eq!(search.run(None, &cancel).unwrap()["count"], 10);
        cancel.set();
        assert!(search.run(None, &cancel).is_err());
    }
}
