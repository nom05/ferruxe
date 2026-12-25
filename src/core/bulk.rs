//! Renaming many files with the editor: what it is given, and what is made of
//! what it gives back.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use super::operate::{After, check_name};
use super::{Effect, Mode, Question, State};
use crate::i18n::Text;
use crate::ops::{Request, outermost};

/// A rename in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulk {
    /// What is renamed, one for each line.
    pub(super) paths: Vec<PathBuf>,
    /// Extensions that are not being edited.
    suffixes: Vec<OsString>,
    /// What comes before each name, in a list: its directory, that stays.
    dirs: Vec<Vec<u8>>,
    /// Files on the screen that are not being renamed: their names are taken.
    others: HashSet<PathBuf>,
}

/// Names from the editor that still have to be checked against the disk.
#[derive(Debug, Clone)]
pub(super) struct Edited {
    bulk: Bulk,
    text: Vec<u8>,
    pairs: Vec<(PathBuf, PathBuf)>,
}

/// The extension, with its dot. A name that begins with a dot has none there.
fn suffix(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b'.') {
        Some(dot) if dot > 0 => &name[dot..],
        _ => b"",
    }
}

/// Something about a name.
fn about(id: &'static str, name: &[u8]) -> Text {
    let name = crate::text::display_name(OsStr::from_bytes(name));
    Text::new(id).with("name", name)
}

/// The new paths, for those that change. The error says what is wrong.
fn read(bulk: &Bulk, text: &[u8]) -> Result<Vec<(PathBuf, PathBuf)>, Text> {
    let mut lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let wanted = bulk.paths.len();
    if lines.len() != wanted {
        let problem = if lines.len() < wanted {
            "bulk-missing"
        } else {
            "bulk-extra"
        };
        return Err(Text::new(problem)
            .with("have", lines.len())
            .with("want", wanted));
    }
    let mut taken = HashSet::new();
    let mut pairs = Vec::new();
    let parts = bulk.suffixes.iter().zip(&bulk.dirs);
    for ((from, (suffix, dir)), line) in bulk.paths.iter().zip(parts).zip(lines) {
        let old = from.file_name().unwrap_or_default();
        // An empty line leaves the file as it is.
        let name = if line.is_empty() {
            old.to_os_string()
        } else {
            if line.contains(&b'\r') {
                return Err(about("bulk-return", line));
            }
            let name = line.strip_prefix(dir.as_slice());
            let name = name.filter(|name| dir.is_empty() || !name.contains(&b'/'));
            let Some(name) = name else {
                return Err(about("bulk-other-dir", line));
            };
            let mut name = name.to_vec();
            name.extend(suffix.as_bytes());
            let name = OsString::from_vec(name);
            check_name(&name)
                .map_err(|why| about("bulk-bad-name", line).with("why", Text::new(why)))?;
            name
        };
        let to = from.with_file_name(&name);
        let shown = || [dir.as_slice(), name.as_bytes()].concat();
        if !taken.insert(to.clone()) {
            return Err(about("bulk-repeated", &shown()));
        }
        if bulk.others.contains(&to) {
            return Err(about("bulk-exists", &shown()));
        }
        if name != old {
            pairs.push((from.clone(), to));
        }
    }
    Ok(pairs)
}

impl State {
    /// Opens the editor with the names, without their extensions if `stem`.
    pub(super) fn begin_bulk(&mut self, paths: Vec<PathBuf>, stem: bool) {
        if outermost(paths.clone()).len() < paths.len() {
            return self.warn("bulk-nested");
        }
        let pane = self.pane();
        let mut text = Vec::new();
        let mut suffixes = Vec::new();
        let mut dirs = Vec::new();
        let chosen: HashSet<&PathBuf> = paths.iter().collect();
        let entries = pane.listing.iter().flat_map(|l| &l.entries);
        let others = entries
            .map(|e| pane.path_of(e))
            .filter(|path| !chosen.contains(path))
            .collect();
        for path in &paths {
            // As the row says it: in a list, with its directory.
            let label = path.strip_prefix(pane.dir()).unwrap_or(path);
            let label = label.as_os_str().as_bytes();
            let name = path.file_name().unwrap_or_default().as_bytes();
            let before = &label[..label.len() - name.len()];
            if before.contains(&b'\n') || before.contains(&b'\r') {
                return self.warn(about("bulk-newline", label));
            }
            dirs.push(before.to_vec());
            text.extend(before);
            if name.contains(&b'\n') || name.contains(&b'\r') {
                return self.warn(about("bulk-newline", name));
            }
            let dir = pane
                .position(path)
                .and_then(|i| pane.entry(i))
                .is_some_and(|e| e.is_dir());
            let kept: &[u8] = if stem && !dir { suffix(name) } else { b"" };
            text.extend(&name[..name.len() - kept.len()]);
            text.push(b'\n');
            suffixes.push(OsStr::from_bytes(kept).to_os_string());
        }
        let bulk = Bulk {
            paths,
            suffixes,
            dirs,
            others,
        };
        self.edit_names(bulk, text);
    }

    pub(super) fn edit_names(&mut self, bulk: Bulk, text: Vec<u8>) {
        let id = self.fresh_id();
        self.renaming = Some((id, bulk));
        self.effects.push(Effect::EditNames { id, text });
    }

    /// `None` when the editor was left with an error.
    pub(super) fn edited(&mut self, id: u64, text: Option<Vec<u8>>) {
        let Some((_, bulk)) = self.renaming.take_if(|(wanted, _)| *wanted == id) else {
            return;
        };
        let Some(text) = text else {
            return self.info("bulk-cancelled");
        };
        match read(&bulk, &text) {
            Ok(pairs) if pairs.is_empty() => self.info("bulk-nothing"),
            Ok(pairs) if self.pane().is_list() => {
                // The directories have more files than the list shows.
                let id = self.fresh_id();
                self.awaited = Some(id);
                self.effects.push(Effect::CheckNames {
                    id,
                    pairs: pairs.clone(),
                });
                self.checking = Some((id, Edited { bulk, text, pairs }));
            }
            Ok(pairs) => self.rename_many(pairs),
            Err(why) => {
                self.mode = Mode::Confirm(Question::EditAgain { why, bulk, text });
            }
        }
    }

    pub(super) fn names_checked(&mut self, id: u64, wrong: Option<(PathBuf, Text)>) {
        let Some((_, edited)) = self.checking.take_if(|(wanted, _)| *wanted == id) else {
            return;
        };
        if self.awaited == Some(id) {
            self.awaited = None;
        }
        let Some((path, why)) = wrong else {
            return self.rename_many(edited.pairs);
        };
        let why = Text::new("error-at")
            .with("path", self.display_path(&path))
            .with("why", why);
        let Edited { bulk, text, .. } = edited;
        self.mode = Mode::Confirm(Question::EditAgain { why, bulk, text });
    }

    fn rename_many(&mut self, pairs: Vec<(PathBuf, PathBuf)>) {
        let title = Text::new("job-rename-many")
            .with("n", pairs.len())
            .with("place", self.display_path(self.pane().dir()));
        let request = Request::RenameMany(pairs);
        self.submit(title, "done-rename", After::Record, request);
    }
}
