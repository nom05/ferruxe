//! What survives between sessions: tabs, histories, marks and registers.

use crate::i18n::failure;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::claude::mind::Pick;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub active_tab: usize,
    /// The user knows what Claude sees and agrees.
    pub claude: bool,
    /// The model and the effort that were last picked for it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub claude_model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub claude_effort: String,
    pub marks: BTreeMap<char, Mark>,
    pub registers: BTreeMap<char, Vec<Held>>,
    pub tabs: Vec<TabState>,
    /// The command line, oldest first.
    pub commands: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    #[serde(with = "path")]
    pub dir: PathBuf,
    #[serde(with = "path")]
    pub file: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    #[serde(with = "path")]
    pub path: PathBuf,
    #[serde(with = "path")]
    pub name: PathBuf,
    pub trashed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabState {
    pub view: String,
    pub active_pane: usize,
    pub miller_preview: bool,
    pub quick_preview: bool,
    pub panes: Vec<PaneState>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneState {
    #[serde(with = "path")]
    pub dir: PathBuf,
    /// Name of the file under the cursor.
    #[serde(with = "path")]
    pub cursor: PathBuf,
    pub sort: String,
    pub reverse: bool,
    pub hidden: bool,
    pub history_at: usize,
    #[serde(with = "paths")]
    pub history: Vec<PathBuf>,
}

/// TOML text is UTF-8 and paths are bytes: what is not UTF-8, and `%`, is
/// written as `%XX`.
pub fn encode(path: &Path) -> String {
    let mut out = String::new();
    for chunk in path.as_os_str().as_bytes().utf8_chunks() {
        out.push_str(&chunk.valid().replace('%', "%25"));
        for byte in chunk.invalid() {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn decode(text: &str) -> PathBuf {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(escaped.unwrap_or(bytes[i]));
        i += if escaped.is_some() { 3 } else { 1 };
    }
    PathBuf::from(OsString::from_vec(out))
}

pub(crate) mod path {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(path: &Path, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&encode(path))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PathBuf, D::Error> {
        Ok(decode(&String::deserialize(d)?))
    }
}

mod paths {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(paths: &[PathBuf], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(paths.iter().map(|p| encode(p)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PathBuf>, D::Error> {
        Ok(Vec::<String>::deserialize(d)?
            .iter()
            .map(|s| decode(s))
            .collect())
    }
}

/// A missing file is an empty state. A damaged one is an error, and is kept
/// aside when a new state is saved.
pub fn load(file: &Path) -> io::Result<State> {
    match super::read_text(file) {
        Ok(text) => toml::from_str(&text).map_err(|_| failure("state-content")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(e),
    }
}

/// Held from reading the file until it is written: several threads of this
/// program change it, each one its part.
static CHANGING: Mutex<()> = Mutex::new(());

/// Writes a temporary file and renames it, so that a reader or another
/// instance only ever sees a whole file. Marks that another instance saved
/// are kept unless this session set the same letter.
pub fn save(file: &Path, state: &State) -> io::Result<()> {
    let dir = file
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    fs::create_dir_all(dir)?;
    let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut merged = state.clone();
    match load(file) {
        Ok(old) => {
            merged.claude |= old.claude;
            // Written when it is picked: the last one is there already.
            if !old.claude_model.is_empty() {
                merged.claude_model = old.claude_model;
                merged.claude_effort = old.claude_effort;
            }
            if merged.commands.is_empty() {
                merged.commands = old.commands;
            }
            for (name, mark) in old.marks {
                merged.marks.entry(name).or_insert(mark);
            }
        }
        Err(_) => {
            let _ = fs::rename(file, file.with_extension("toml.bad"));
        }
    }
    write(file, &merged)
}

/// Remembers at once that the user agrees with what Claude sees. The rest
/// waits for the end of the session.
pub fn agree(file: &Path) -> io::Result<()> {
    change(file, |state| state.claude = true)
}

/// Remembers at once what was picked for Claude Code.
pub fn remember(file: &Path, pick: Pick) -> io::Result<()> {
    change(file, |state| {
        state.claude_model = pick.model.name().into();
        state.claude_effort = pick.effort.name().into();
    })
}

fn change(file: &Path, what: impl FnOnce(&mut State)) -> io::Result<()> {
    let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut state = load(file)?;
    what(&mut state);
    write(file, &state)
}

fn write(file: &Path, state: &State) -> io::Result<()> {
    let dir = file
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    fs::create_dir_all(dir)?;
    let text = toml::to_string(state).map_err(io::Error::other)?;
    let temporary = dir.join(format!(".state.{}.tmp", std::process::id()));
    let write = || -> io::Result<()> {
        let mut out = File::create(&temporary)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        fs::rename(&temporary, file)
    };
    write().inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn state_round_trips_with_any_path() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a/state.toml");
        assert_eq!(load(&file).unwrap(), State::default());
        let odd = PathBuf::from(OsStr::from_bytes(b"/x/%41\xff\n\"ni\xc3\xb1o"));
        let mut state = State {
            active_tab: 1,
            tabs: vec![TabState {
                panes: vec![PaneState {
                    dir: odd.clone(),
                    history: vec![odd.clone()],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            registers: BTreeMap::from([(
                '"',
                vec![Held {
                    path: odd.clone(),
                    name: "n".into(),
                    trashed: true,
                }],
            )]),
            ..Default::default()
        };
        state.marks.insert(
            'a',
            Mark {
                dir: odd,
                file: "f".into(),
            },
        );
        save(&file, &state).unwrap();
        assert_eq!(load(&file).unwrap(), state);

        // Another instance keeps our mark and leaves no temporary behind.
        save(&file, &State::default()).unwrap();
        assert!(load(&file).unwrap().marks.contains_key(&'a'));
        assert_eq!(fs::read_dir(tmp.path().join("a")).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_state_is_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("state.toml");
        fs::write(&file, "tabs = 3 =").unwrap();
        assert_eq!(
            crate::ops::explain(&load(&file).unwrap_err()),
            "state-content".into()
        );
        save(&file, &State::default()).unwrap();
        assert!(load(&file).is_ok());
        assert!(tmp.path().join("state.toml.bad").exists());
    }

    #[test]
    fn k45_what_is_picked_outlives_other_sessions() {
        use crate::claude::mind::{Effort, Model};
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("state.toml");
        let pick = |model, effort| Pick { model, effort };
        let read = || {
            let state = load(&file).unwrap();
            Pick::read(&state.claude_model, &state.claude_effort)
        };
        // Nothing picked, nothing written.
        save(&file, &State::default()).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("claude_"));
        assert_eq!(read(), None);
        // At the same time, each one its part.
        std::thread::scope(|s| {
            s.spawn(|| agree(&file).unwrap());
            s.spawn(|| remember(&file, pick(Model::Opus, Effort::Low)).unwrap());
        });
        assert!(load(&file).unwrap().claude);
        assert_eq!(read(), Some(pick(Model::Opus, Effort::Low)));
        // A session that began before does not bring back what it had.
        let old = State {
            claude_model: "haiku".into(),
            claude_effort: "max".into(),
            ..State::default()
        };
        save(&file, &old).unwrap();
        assert_eq!(read(), Some(pick(Model::Opus, Effort::Low)));
        // Of another version, or by hand.
        assert_eq!(Pick::read("fable", "low"), None);
        assert_eq!(
            Pick::read("own", "x"),
            Some(pick(Model::Own, Effort::Medium))
        );
    }
}
