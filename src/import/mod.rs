//! Translates a vifmrc. Pure: nothing is run; the caller says what the
//! environment holds and which programs are installed.

mod command;
mod condition;
mod keys;
mod rules;
mod settings;

use crate::i18n::{Catalog, Text};
use std::collections::BTreeMap;
use std::fmt::Write;

pub use command::run;
use condition::Conditions;

/// What happened to a construct that does not appear as such in the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Not translated.
    Missing,
    /// Ferruxe already behaves so.
    Factory,
    /// Translated, with something to know about it.
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub line: usize,
    pub kind: Kind,
    pub text: String,
    pub reason: Text,
}

#[derive(Debug, Default)]
pub struct Import {
    pub toml: String,
    pub notes: Vec<Note>,
}

impl Import {
    /// The notes, for people.
    pub fn report(&self, catalog: &Catalog) -> String {
        let mut out = String::new();
        for (kind, title) in [
            (Kind::Missing, "import-missing"),
            (Kind::Changed, "import-changed"),
            (Kind::Factory, "import-factory"),
        ] {
            let notes: Vec<&Note> = self.notes.iter().filter(|n| n.kind == kind).collect();
            if notes.is_empty() {
                continue;
            }
            let title = Text::new(title).with("n", notes.len());
            let _ = writeln!(out, "{}", catalog.text(&title));
            for note in notes {
                let text = crate::text::sanitize(&note.text);
                let text = crate::text::truncate_end(&text, 60);
                let line = Text::new("import-line")
                    .with("n", note.line)
                    .with("text", text);
                let (line, reason) = (catalog.text(&line), catalog.text(&note.reason));
                let _ = writeln!(out, "  {line}\n      {reason}");
            }
        }
        out
    }
}

#[derive(Default)]
struct Rule {
    name: Option<String>,
    patterns: Vec<String>,
    run: String,
    background: bool,
}

#[derive(Default)]
struct Icon {
    class: Option<&'static str>,
    patterns: Vec<String>,
    icon: String,
}

/// What has been understood so far, and the line being read.
struct Reader<'a> {
    executable: &'a dyn Fn(&str) -> bool,
    notes: Vec<Note>,
    line: usize,
    text: String,
    ui: BTreeMap<&'static str, String>,
    behavior: BTreeMap<&'static str, String>,
    marks: BTreeMap<char, String>,
    normal: BTreeMap<String, String>,
    visual: BTreeMap<String, String>,
    /// Name, definition and the line it is on.
    commands: BTreeMap<String, (String, usize, String)>,
    open: Vec<Rule>,
    preview: Vec<Rule>,
    icons: Vec<Icon>,
    /// Commands that were a fuzzy finder.
    finders: Vec<String>,
    /// `number` and `relativenumber`.
    numbers: (bool, bool),
}

impl Reader<'_> {
    fn note(&mut self, kind: Kind, reason: impl Into<Text>) {
        self.notes.push(Note {
            line: self.line,
            kind,
            text: self.text.clone(),
            reason: reason.into(),
        });
    }

    fn missing(&mut self, reason: impl Into<Text>) {
        self.note(Kind::Missing, reason);
    }

    fn command(&mut self, line: &str) {
        let line = line.trim_start_matches([':', ' ', '\t']);
        let end = line
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(line.len());
        let (name, rest) = line.split_at(end);
        let bang = rest.starts_with('!');
        let rest = rest.strip_prefix('!').unwrap_or(rest).trim();
        // `name` cut short, down to `least` letters.
        let is = |full: &str, least: usize| name.len() >= least && full.starts_with(name);
        if is("set", 2) {
            self.set(rest);
        } else if is("mark", 2) {
            self.mark(rest);
        } else if is("command", 3) {
            self.user_command(rest, bang);
        } else if is("nnoremap", 2) || is("nmap", 2) || is("noremap", 2) || is("map", 3) {
            self.binding(rest, false);
            self.opens_a_shell(rest);
        } else if is("vnoremap", 2) || is("vmap", 2) {
            self.binding(rest, true);
            self.opens_a_shell(rest);
        } else if is("filetype", 5) || is("filextype", 5) {
            self.association(rest, false);
        } else if is("fileviewer", 5) {
            self.association(rest, true);
        } else if is("colorscheme", 4) {
            self.colorscheme(rest);
        } else {
            self.missing("import-no-command");
        }
    }

    fn mark(&mut self, rest: &str) {
        let mut words = rest.split_whitespace().take_while(|w| !w.starts_with('"'));
        let (name, path, file) = (words.next(), words.next(), words.next());
        let mut letters = name.unwrap_or_default().chars();
        match (letters.next(), letters.next(), path) {
            (Some(c), None, Some(path)) if c.is_ascii_alphabetic() => {
                if !(path.starts_with('/') || path == "~" || path.starts_with("~/")) {
                    self.missing("config-mark-path");
                    return;
                }
                self.marks.insert(c, path.to_string());
                if file.is_some() {
                    self.note(Kind::Changed, "import-mark-file");
                }
            }
            _ => self.missing("import-mark-form"),
        }
    }

    fn colorscheme(&mut self, rest: &str) {
        let known = rest
            .split_whitespace()
            .find(|n| n.eq_ignore_ascii_case(crate::config::Theme::DEFAULT_NAME));
        match known {
            Some(name) => {
                self.ui.insert("theme", quoted(&name.to_ascii_lowercase()));
            }
            None => self.missing("import-no-theme"),
        }
    }

    fn finish(mut self) -> Import {
        match self.numbers {
            (true, true) | (false, true) => {
                self.ui.insert("number", quoted("relative"));
            }
            (true, false) => {
                self.ui.insert("number", quoted("absolute"));
            }
            (false, false) => {}
        }
        let mut toml = String::new();
        let mut table = |name: &str, entries: Vec<(String, String)>| {
            if !entries.is_empty() {
                let _ = writeln!(toml, "\n[{name}]");
                for (key, value) in entries {
                    let _ = writeln!(toml, "{key} = {value}");
                }
            }
        };
        let settings = |map: &BTreeMap<&str, String>| {
            map.iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect()
        };
        let strings = |map: &BTreeMap<String, String>| {
            map.iter().map(|(k, v)| (quoted(k), quoted(v))).collect()
        };
        table("ui", settings(&self.ui));
        table("behavior", settings(&self.behavior));
        table(
            "marks",
            self.marks
                .iter()
                .map(|(k, v)| (k.to_string(), quoted(v)))
                .collect(),
        );
        table("keys.normal", strings(&self.normal));
        table("keys.visual", strings(&self.visual));
        table(
            "commands",
            self.commands
                .iter()
                .map(|(name, (run, ..))| (quoted(name), quoted(run)))
                .collect(),
        );
        for (section, rules) in [("open", &self.open), ("preview", &self.preview)] {
            for rule in rules {
                let _ = writeln!(toml, "\n[[{section}]]");
                if let Some(name) = &rule.name {
                    let _ = writeln!(toml, "name = {}", quoted(name));
                }
                let _ = writeln!(toml, "match = {}", list(&rule.patterns));
                let _ = writeln!(toml, "run = {}", quoted(&rule.run));
                if rule.background {
                    let _ = writeln!(toml, "background = true");
                }
            }
        }
        for icon in &self.icons {
            let _ = writeln!(toml, "\n[[icon]]");
            if let Some(class) = icon.class {
                let _ = writeln!(toml, "type = {}", quoted(class));
            } else {
                let _ = writeln!(toml, "match = {}", list(&icon.patterns));
            }
            let _ = writeln!(toml, "icon = {}", quoted(&icon.icon));
        }
        self.notes.sort_by_key(|n| n.line);
        Import {
            toml,
            notes: self.notes,
        }
    }
}

/// A TOML string.
fn quoted(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}

fn list(items: &[String]) -> String {
    let items: Vec<String> = items.iter().map(|i| quoted(i)).collect();
    format!("[{}]", items.join(", "))
}

/// Lines with their continuations, which start with `\`, and without the
/// comments, even those in between. Each with the number of its first line.
fn logical_lines(text: &str) -> Vec<(usize, String)> {
    let mut lines: Vec<(usize, String)> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('"') {
            continue;
        }
        match (trimmed.strip_prefix('\\'), lines.last_mut()) {
            (Some(more), Some((_, last))) => last.push_str(more),
            _ => lines.push((number + 1, trimmed.to_string())),
        }
    }
    lines
}

pub fn translate(
    text: &str,
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&str) -> bool,
) -> Import {
    let mut reader = Reader {
        executable,
        notes: Vec::new(),
        line: 0,
        text: String::new(),
        ui: BTreeMap::new(),
        behavior: BTreeMap::new(),
        marks: BTreeMap::new(),
        normal: BTreeMap::new(),
        visual: BTreeMap::new(),
        commands: BTreeMap::new(),
        open: Vec::new(),
        preview: Vec::new(),
        icons: Vec::new(),
        finders: Vec::new(),
        numbers: (false, false),
    };
    let mut conditions = Conditions::default();
    for (number, line) in logical_lines(text) {
        reader.line = number;
        reader.text.clone_from(&line);
        let (word, rest) = line.split_once([' ', '\t']).unwrap_or((&line, ""));
        match word {
            "if" => {
                if let Some(why) = conditions.open(rest, env, executable) {
                    reader.missing(why);
                }
            }
            "elseif" | "elsei" => {
                if let Some(why) = conditions.other(Some(rest), env, executable) {
                    reader.missing(why);
                }
            }
            "else" | "el" => {
                conditions.other(None, env, executable);
            }
            "endif" | "en" => conditions.close(),
            _ => match conditions.skipping() {
                Some(why) => reader.missing(why),
                None => reader.command(&line),
            },
        }
    }
    reader.finish()
}
