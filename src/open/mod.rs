//! Which programs open or show a file. Reads the file: call it from a worker.

pub mod editor;

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use globset::GlobBuilder;

use crate::config::Rule;
use crate::preview::is_binary;

/// Enough to recognise a type.
const HEAD: u64 = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    Rule(Rule),
    Editor,
    /// `xdg-open`.
    System,
}

/// The start of a regular file. `None` for anything else.
fn head(path: &Path) -> Option<Vec<u8>> {
    // Non-blocking, so that a FIFO cannot hold us.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut data = Vec::new();
    file.take(HEAD).read_to_end(&mut data).ok()?;
    Some(data)
}

/// The MIME types of a file, by its content and by its name.
pub fn types(path: &Path) -> Vec<String> {
    let mut types = Vec::new();
    let data = head(path);
    if let Some(kind) = data.as_deref().and_then(infer::get) {
        types.push(kind.mime_type().to_string());
    }
    types.extend(mime_guess::from_path(path).iter().map(|m| m.to_string()));
    if data.is_some_and(|d| !is_binary(&d)) && !types.iter().any(|t| t.starts_with("text/")) {
        types.push("text/plain".into());
    }
    types
}

/// A pattern with a `/` inside is a MIME type; with a `/` at the end it is a
/// glob for directories; any other is a glob for the names of files.
pub fn matches(patterns: &[String], name: &OsStr, is_dir: bool, types: &[String]) -> bool {
    let glob = |pattern: &str, text: &[u8]| {
        GlobBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .is_ok_and(|g| {
                g.compile_matcher()
                    .is_match(Path::new(OsStr::from_bytes(text)))
            })
    };
    patterns.iter().any(|pattern| {
        if let Some(pattern) = pattern.strip_suffix('/') {
            is_dir && glob(pattern, name.as_bytes())
        } else if pattern == "*[^/]" {
            // How vifm writes «any file».
            !is_dir
        } else if pattern.contains('/') {
            types.iter().any(|t| glob(pattern, t.as_bytes()))
        } else {
            !is_dir && glob(pattern, name.as_bytes())
        }
    })
}

/// Whether the program that a command starts with is installed.
pub fn program_exists(run: &str, search: &OsStr) -> bool {
    let run = run.trim_start().trim_start_matches('!');
    let word = run
        .split_whitespace()
        .find(|w| !w.contains('='))
        .unwrap_or_default()
        .trim_matches(['"', '\'']);
    // Only the shell knows what a variable holds.
    if word.contains('$') {
        return true;
    }
    let runs = |path: PathBuf| {
        fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if let Some(rest) = word.strip_prefix("~/") {
        return std::env::var_os("HOME").is_some_and(|h| runs(Path::new(&h).join(rest)));
    }
    if word.contains('/') {
        return runs(word.into());
    }
    !word.is_empty() && std::env::split_paths(search).any(|dir| runs(dir.join(word)))
}

/// The whole path of a program.
pub fn find_program(name: &str, search: &OsStr) -> Option<PathBuf> {
    let mut places = std::env::split_paths(search).map(|dir| dir.join(name));
    places.find(|path| {
        let runs = |meta: fs::Metadata| meta.is_file() && meta.permissions().mode() & 0o111 != 0;
        path.is_absolute() && fs::metadata(path).is_ok_and(runs)
    })
}

pub fn search_path() -> OsString {
    std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into())
}

/// The rules for a file whose programs exist, in their order.
pub fn rules_for<'a>(
    path: &Path,
    is_dir: bool,
    rules: &'a [Rule],
    search: &OsStr,
) -> impl Iterator<Item = &'a Rule> {
    let types = if rules.is_empty() || is_dir {
        Vec::new()
    } else {
        types(path)
    };
    let name = path.file_name().unwrap_or_default().to_owned();
    let search = search.to_owned();
    rules.iter().filter(move |rule| {
        matches(&rule.patterns, &name, is_dir, &types) && program_exists(&rule.run, &search)
    })
}

/// Everything that can open a file, the one to use first. After the rules,
/// the editor for text and the system for the rest.
pub fn choices(path: &Path, rules: &[Rule], search: &OsStr) -> Vec<Launch> {
    let is_dir = path.is_dir();
    let mut choices: Vec<Launch> = rules_for(path, is_dir, rules, search)
        .map(|r| Launch::Rule(r.clone()))
        .collect();
    if is_dir || !choices.is_empty() {
        choices.push(Launch::System);
    } else if head(path).is_some_and(|d| !is_binary(&d)) {
        choices.extend([Launch::Editor, Launch::System]);
    } else {
        choices.extend([Launch::System, Launch::Editor]);
    }
    choices
}
