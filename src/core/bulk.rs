//! Renaming many files with the editor: what it is given, and what is made of
//! what it gives back.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use super::operate::{After, check_name};
use super::{Effect, Mode, Question, State, files};
use crate::ops::Request;

/// A rename in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulk {
    /// What is renamed, one for each line.
    pub(super) paths: Vec<PathBuf>,
    /// Extensions that are not being edited.
    suffixes: Vec<OsString>,
    /// Names of the directory that are not being renamed: taken.
    others: HashSet<OsString>,
}

/// The extension, with its dot. A name that begins with a dot has none there.
fn suffix(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b'.') {
        Some(dot) if dot > 0 => &name[dot..],
        _ => b"",
    }
}

fn quoted(name: &[u8]) -> String {
    format!("«{}»", crate::text::display_name(OsStr::from_bytes(name)))
}

/// The new paths, for those that change. The error says what is wrong.
fn read(bulk: &Bulk, text: &[u8]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let wanted = bulk.paths.len();
    if lines.len() != wanted {
        let problem = if lines.len() < wanted {
            "faltan"
        } else {
            "sobran"
        };
        return Err(format!(
            "{problem} líneas: hay {} y deben ser {wanted}",
            lines.len()
        ));
    }
    let mut taken = HashSet::new();
    let mut pairs = Vec::new();
    for ((from, suffix), line) in bulk.paths.iter().zip(&bulk.suffixes).zip(lines) {
        let old = from.file_name().unwrap_or_default();
        // An empty line leaves the file as it is.
        let name = if line.is_empty() {
            old.to_os_string()
        } else {
            if line.contains(&b'\r') {
                return Err(format!("{}: lleva un retorno de carro", quoted(line)));
            }
            let mut name = line.to_vec();
            name.extend(suffix.as_bytes());
            let name = OsString::from_vec(name);
            check_name(&name).map_err(|why| format!("{}: {why}", quoted(line)))?;
            name
        };
        if !taken.insert(name.clone()) {
            return Err(format!("{} está repetido", quoted(name.as_bytes())));
        }
        if bulk.others.contains(&name) {
            return Err(format!("{} ya existe", quoted(name.as_bytes())));
        }
        if name != old {
            pairs.push((from.clone(), from.with_file_name(&name)));
        }
    }
    Ok(pairs)
}

impl State {
    /// Opens the editor with the names, without their extensions if `stem`.
    pub(super) fn begin_bulk(&mut self, paths: Vec<PathBuf>, stem: bool) {
        let pane = self.pane();
        let mut text = Vec::new();
        let mut suffixes = Vec::new();
        let chosen: HashSet<&OsStr> = paths.iter().filter_map(|p| p.file_name()).collect();
        let entries = pane.listing.iter().flat_map(|l| &l.entries);
        let others = entries
            .map(|e| &e.name)
            .filter(|name| !chosen.contains(name.as_os_str()))
            .cloned()
            .collect();
        for path in &paths {
            let name = path.file_name().unwrap_or_default().as_bytes();
            if name.contains(&b'\n') || name.contains(&b'\r') {
                return self.warn(format!(
                    "{} lleva un salto de línea: renómbralo aparte con cw",
                    quoted(name)
                ));
            }
            let dir = pane
                .find(OsStr::from_bytes(name))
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
            return self.info("renombrado cancelado: no se ha tocado nada");
        };
        match read(&bulk, &text) {
            Ok(pairs) if pairs.is_empty() => self.info("nada que renombrar"),
            Ok(pairs) => {
                let dir = pairs[0].0.parent().unwrap_or(Path::new("/"));
                let title = format!(
                    "Renombrar {} en {}",
                    files(pairs.len()),
                    self.display_path(dir)
                );
                let request = Request::RenameMany(pairs);
                self.submit(title, "renombrad", After::Record, request);
            }
            Err(why) => {
                self.mode = Mode::Confirm(Question::EditAgain { why, bulk, text });
            }
        }
    }
}
