//! What Claude may ask for. Pure: it reads the words and touches nothing.

use std::path::{Component, PathBuf};

use serde_json::{Map, Value};

use super::find::{MAX_FOUND, Search, Type};
use super::manual;
use crate::config::state::decode;
use crate::text::{sanitize, truncate_end};

/// The longest that a `wait` waits, in seconds. Claude Code sends to the
/// background the calls that take two minutes.
pub const MAX_WAIT: u64 = 90;
/// Paths of a list, or to mark.
pub const MAX_PATHS: usize = 10_000;
/// Cells of the title of a list.
pub const MAX_TITLE: usize = 60;

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    State,
    /// For the state to be other than that of a revision.
    Wait {
        revision: u64,
        seconds: u64,
    },
    Go(PathBuf),
    Mark(Vec<PathBuf>),
    Find(Search),
    Manual {
        chapter: Option<String>,
        /// Which of the languages of the manual, if it was said.
        lang: Option<usize>,
    },
    Practice,
    ShowList {
        /// Fit to be drawn.
        title: String,
        paths: Vec<PathBuf>,
    },
}

/// A path as `state` gives them.
fn path(text: &str) -> Result<PathBuf, String> {
    let path = decode(text);
    let why = if !path.is_absolute() {
        "is not absolute"
    } else if path.components().any(|c| c == Component::ParentDir) {
        "has `..`"
    } else if path.as_os_str().as_encoded_bytes().contains(&0) {
        "has a zero byte"
    } else {
        // `/x/` and `/x` are the same place.
        return Ok(path.components().collect());
    };
    Err(format!("The path {} {why}.", Value::from(text)))
}

/// In one line, and without anything that acts on the terminal.
fn title(text: &str) -> Result<String, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = sanitize(&words.join(" ")).into_owned();
    if line.is_empty() {
        return Err("The title is empty.".into());
    }
    Ok(truncate_end(&line, MAX_TITLE).into_owned())
}

/// The arguments of a call. Those that nobody reads are an error: a word
/// misspelt must not pass for one that is missing.
struct Args<'a> {
    map: Map<String, Value>,
    tool: &'a str,
}

impl Args<'_> {
    fn required<T>(&mut self, name: &str, value: Option<T>) -> Result<T, String> {
        value.ok_or_else(|| format!("{} needs `{name}`.", self.tool))
    }

    fn number(&mut self, name: &str) -> Result<Option<u64>, String> {
        match self.map.remove(name) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => match value.as_u64() {
                Some(n) => Ok(Some(n)),
                None => Err(format!("`{name}` must be a whole number, not negative.")),
            },
        }
    }

    fn text(&mut self, name: &str) -> Result<Option<String>, String> {
        match self.map.remove(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(format!("`{name}` must be a string.")),
        }
    }

    fn flag(&mut self, name: &str, usual: bool) -> Result<bool, String> {
        match self.map.remove(name) {
            None | Some(Value::Null) => Ok(usual),
            Some(Value::Bool(flag)) => Ok(flag),
            Some(_) => Err(format!("`{name}` must be true or false.")),
        }
    }

    fn one_of<T: Copy>(
        &mut self,
        name: &str,
        choices: impl Iterator<Item = (&'static str, T)> + Clone,
    ) -> Result<Option<T>, String> {
        let Some(text) = self.text(name)? else {
            return Ok(None);
        };
        match choices.clone().find(|(known, _)| *known == text) {
            Some((_, value)) => Ok(Some(value)),
            None => {
                let known: Vec<&str> = choices.map(|(known, _)| known).collect();
                Err(format!("`{name}` must be one of: {}.", known.join(", ")))
            }
        }
    }

    fn paths(&mut self) -> Result<Vec<PathBuf>, String> {
        let given = match self.map.remove("paths") {
            Some(Value::Array(given)) => given,
            None => return self.required("paths", None),
            Some(_) => return Err("`paths` must be an array.".into()),
        };
        if given.len() > MAX_PATHS {
            return Err(format!("{MAX_PATHS} paths at most."));
        }
        let mut paths = Vec::with_capacity(given.len());
        for value in &given {
            let text = value.as_str().ok_or("Each path must be a string.")?;
            paths.push(path(text)?);
        }
        Ok(paths)
    }

    fn finish(self) -> Result<(), String> {
        match self.map.keys().next() {
            None => Ok(()),
            Some(name) => Err(format!("{} has no argument `{name}`.", self.tool)),
        }
    }
}

impl Request {
    pub fn parse(tool: &str, args: Value) -> Result<Self, String> {
        let map = match args {
            Value::Object(map) => map,
            Value::Null => Map::new(),
            _ => return Err("The arguments must be an object.".into()),
        };
        let mut args = Args { map, tool };
        let request = match tool {
            "state" => Self::State,
            "wait" => {
                let revision = args.number("revision")?;
                let seconds = args.number("seconds")?.unwrap_or(MAX_WAIT);
                Self::Wait {
                    revision: args.required("revision", revision)?,
                    seconds: seconds.min(MAX_WAIT),
                }
            }
            "go" => {
                let to = args.text("path")?;
                Self::Go(path(&args.required("path", to)?)?)
            }
            "find" => {
                let dir = args.text("directory")?;
                let most = args.number("limit")?.unwrap_or(MAX_FOUND as u64);
                Self::Find(Search {
                    dir: path(&args.required("directory", dir)?)?,
                    pattern: args.text("pattern")?,
                    kind: args.one_of("type", Type::ALL.into_iter())?,
                    min_size: args.number("min_size")?,
                    max_size: args.number("max_size")?,
                    after: args.text("modified_after")?,
                    before: args.text("modified_before")?,
                    recursive: args.flag("recursive", true)?,
                    hidden: args.flag("hidden", false)?,
                    most: usize::try_from(most).map_or(MAX_FOUND, |n| n.min(MAX_FOUND)),
                })
            }
            "manual" => Self::Manual {
                chapter: args.text("chapter")?,
                lang: args.one_of("language", (0..).zip(manual::LANGS).map(|(i, l)| (l, i)))?,
            },
            "practice" => Self::Practice,
            "mark" => Self::Mark(args.paths()?),
            "show_list" => {
                let given = args.text("title")?;
                let title = title(&args.required("title", given)?)?;
                let paths = args.paths()?;
                if paths.is_empty() {
                    return Err("There are no paths.".into());
                }
                Self::ShowList { title, paths }
            }
            _ => return Err(format!("There is no tool `{tool}`.")),
        };
        args.finish()?;
        Ok(request)
    }
}
