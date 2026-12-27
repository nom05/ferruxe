//! `config.toml`, themes and the saved state.

mod icons;
mod reader;
pub mod state;
mod syntax;
mod theme;

use std::collections::BTreeMap;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::claude::mind::Effort;
use crate::claude::open::template;
use crate::confine::Limit;
use crate::i18n::{Lang, Text, failure};
use crate::input::{self, Keymap};
use crate::ops::explain;
pub use icons::{CLASSES, IconRule, IconSet};
use reader::Reader;
pub use theme::{Rgb, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Miller,
    Dual,
    /// Only the active pane; set with `Ctrl-w o`, not from the configuration.
    Single,
}

/// How images are drawn in the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Images {
    /// What the environment says that the terminal knows.
    Auto,
    Kitty,
    Iterm2,
    Sixel,
    /// Half blocks, anywhere.
    Blocks,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    Relative,
    Absolute,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icons {
    Nerd,
    Ascii,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Name,
    Size,
    Perms,
    Mtime,
}

/// Where the window of Claude goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Place {
    /// At the right if there is room to spare.
    #[default]
    Auto,
    /// At the right if it fits.
    Panel,
    Float,
}

/// One of the `[[open]]` or `[[preview]]` rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// What it is called in the menu of `:file`.
    pub name: Option<String>,
    pub patterns: Vec<String>,
    pub run: String,
    pub background: bool,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub view: View,
    pub miller: [u16; 3],
    pub number: Number,
    pub scrolloff: usize,
    pub theme: String,
    /// `None` is the one of the environment.
    pub language: Option<Lang>,
    pub icons: Icons,
    pub columns: Vec<Column>,
    pub time_format: String,
    pub images: Images,
    /// Whether hidden files are shown. `None` leaves it to the session.
    pub dotfiles: Option<bool>,
    pub trash: bool,
    /// Enter zip and tar files as folders.
    pub archives: bool,
    pub undo_levels: usize,
    pub timeoutlen: u64,
    /// Whether what is typed may reach a shell, and one may be opened.
    pub shell: bool,
    /// The directory that is not left.
    pub confine: Option<Limit>,
    /// Where to open Claude Code: a script that gets it as its arguments.
    pub claude_open: Option<String>,
    /// Which one Claude Code uses, as its `--model` takes it.
    pub claude_model: Option<String>,
    /// How hard it thinks, as its `--effort` takes it.
    pub claude_effort: Option<Effort>,
    pub claude_window: Place,
    /// Shows the window of Claude and hides it, whoever has the focus.
    pub claude_toggle: input::Key,
    /// Neovim, or a program that launches it. It goes before `editor` if it is
    /// installed.
    pub nvim: Option<String>,
    /// `None` means `$VISUAL`, `$EDITOR` or `vi`.
    pub editor: Option<String>,
    pub marks: BTreeMap<char, PathBuf>,
    pub normal: Keymap,
    pub visual: Keymap,
    pub commands: BTreeMap<String, String>,
    pub open: Vec<Rule>,
    pub preview: Vec<Rule>,
    pub icon_rules: Vec<IconRule>,
    /// The same, compiled.
    pub icon_set: IconSet,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            view: View::Miller,
            miller: [2, 6, 4],
            number: Number::Relative,
            scrolloff: 4,
            theme: Theme::DEFAULT_NAME.into(),
            language: None,
            icons: Icons::Nerd,
            columns: vec![Column::Name, Column::Size, Column::Perms, Column::Mtime],
            time_format: "%Y/%m/%d %H:%M".into(),
            images: Images::Auto,
            dotfiles: None,
            trash: true,
            archives: true,
            undo_levels: 100,
            timeoutlen: 500,
            shell: false,
            confine: None,
            claude_open: None,
            claude_model: None,
            claude_effort: None,
            claude_window: Place::Auto,
            claude_toggle: input::Key {
                alt: true,
                ..input::Key::char('c')
            },
            nvim: None,
            editor: None,
            marks: BTreeMap::new(),
            normal: Keymap::factory_normal(),
            visual: Keymap::factory_visual(),
            commands: BTreeMap::new(),
            open: Vec::new(),
            preview: Vec::new(),
            icon_rules: Vec::new(),
            icon_set: IconSet::default(),
        }
    }
}

/// What a problem takes along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// One value, that keeps its default.
    Value,
    /// It is not TOML, and nobody knows what is missing.
    Syntax,
    /// The whole file.
    Unread,
    /// The limit. Nothing can go on as if it had not been set.
    Limit,
}

/// A problem in a configuration file. The rest of the file still counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub line: Option<usize>,
    pub message: Text,
    pub kind: Trouble,
}

/// Where things live, from the environment.
#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
    pub config: PathBuf,
    /// `config` comes from `--config`: whoever names a file counts on it.
    pub asked: bool,
    pub state: PathBuf,
    /// The language of the environment.
    pub lang: Lang,
}

impl Paths {
    pub fn from_env(config: Option<PathBuf>) -> Self {
        // The base directory specification says to ignore relative values.
        let var = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let home = var("HOME").unwrap_or_else(|| "/".into());
        let base = |name: &str, default: &str| {
            var(name)
                .unwrap_or_else(|| home.join(default))
                .join("ferruxe")
        };
        Self {
            asked: config.is_some(),
            config: config
                .unwrap_or_else(|| base("XDG_CONFIG_HOME", ".config").join("config.toml")),
            state: base("XDG_STATE_HOME", ".local/state").join("state.toml"),
            home,
            lang: Lang::from_env(|name| std::env::var(name).ok()),
        }
    }

    pub fn config_dir(&self) -> &Path {
        self.config.parent().unwrap_or(Path::new("/"))
    }

    /// Where what Claude needs is written.
    pub fn claude_dir(&self) -> PathBuf {
        self.state.with_file_name("claude")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir().join("themes")
    }
}

/// Configuration, theme and what was wrong with them.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub config: Config,
    pub theme: Theme,
    /// The one to use: that of the file, or else that of the environment.
    pub lang: Lang,
    pub diagnostics: Vec<Diagnostic>,
}

impl Loaded {
    /// Why the program does not open with this, if it does not.
    pub fn refusal(&self, paths: &Paths) -> Option<Text> {
        let place = |d: &Diagnostic| {
            let line = d.line.map(|l| format!(":{l}")).unwrap_or_default();
            Text::new("error-at")
                .with("path", format!("{}{line}", d.file.to_string_lossy()))
                .with("why", d.message.clone())
        };
        let limit = |d: &&Diagnostic| d.kind == Trouble::Limit;
        if let Some(wrong) = self.diagnostics.iter().find(limit) {
            return Some(place(wrong));
        }
        // Those of a theme are in another file, and that one was not named.
        let wrong = self.diagnostics.iter().find(|d| {
            paths.asked
                && d.file == paths.config
                && matches!(d.kind, Trouble::Syntax | Trouble::Unread)
        })?;
        Some(Text::new("config-asked").with("what", place(wrong)))
    }
}

/// The text of a file. That it is not text is said by the library in English.
fn read_text(file: &Path) -> io::Result<String> {
    std::fs::read_to_string(file).map_err(|e| match e.kind() {
        io::ErrorKind::InvalidData => failure("error-not-text"),
        _ => e,
    })
}

/// Reads the files. Blocks: call it before drawing or from a worker.
pub fn load(paths: &Paths) -> Loaded {
    let mut diagnostics = Vec::new();
    let config = match read_text(&paths.config) {
        Ok(text) => {
            let (config, found) = parse(&text, &paths.config, &paths.home);
            diagnostics = found;
            config
        }
        Err(e) => {
            // Without a file there is nothing to say, unless somebody named it
            // or it is a link that leads nowhere.
            if e.kind() != io::ErrorKind::NotFound
                || paths.asked
                || std::fs::symlink_metadata(&paths.config).is_ok()
            {
                diagnostics.push(Diagnostic {
                    file: paths.config.clone(),
                    line: None,
                    message: explain(&e),
                    kind: Trouble::Unread,
                });
            }
            Config::default()
        }
    };
    let theme = load_theme(&config.theme, paths, &mut diagnostics);
    Loaded {
        lang: config.language.unwrap_or(paths.lang),
        config,
        theme,
        diagnostics,
    }
}

fn load_theme(name: &str, paths: &Paths, diagnostics: &mut Vec<Diagnostic>) -> Theme {
    let file = paths.themes_dir().join(format!("{name}.toml"));
    match read_text(&file) {
        Ok(text) => {
            let (theme, found) = Theme::parse(&text, &file);
            diagnostics.extend(found);
            theme
        }
        Err(_) if name == Theme::DEFAULT_NAME => Theme::default(),
        Err(e) => {
            diagnostics.push(Diagnostic {
                file,
                line: None,
                message: Text::new("config-theme").with("why", explain(&e)),
                kind: Trouble::Value,
            });
            Theme::default()
        }
    }
}

pub fn expand_home(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(path),
    }
}

/// Where a line sets `confine`, or tries to.
fn mentions_confine(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let code = line.split('#').next().unwrap_or_default();
        let begins = code.trim_start().trim_start_matches(['"', '\'']);
        let sets = code.match_indices("confine").any(|(i, word)| {
            let rest = code[i + word.len()..].trim_start_matches(['"', '\'']);
            rest.trim_start().starts_with('=')
        });
        if sets || begins.starts_with("confine") {
            found.push(start..start + line.len());
        }
        start += line.len();
    }
    found
}

/// Every value that is wrong keeps its default and leaves a diagnostic.
/// `confine` is the only one that is looked for on the disk.
pub fn parse(text: &str, file: &Path, home: &Path) -> (Config, Vec<Diagnostic>) {
    let mut config = Config::default();
    // The first key of each binding of the user.
    let mut bound = Vec::new();
    let mut r = Reader::new(text, file);
    let root = r.parse();
    // The errors so far are of syntax: they may have taken the limit along.
    let broken: Vec<Diagnostic> = r.diagnostics().to_vec();
    for (key, value) in r.table(&root) {
        match key.get_ref().as_ref() {
            "ui" => {
                for (key, value) in r.expect_table(key, value) {
                    read_ui(&mut config, &mut r, key, value);
                }
            }
            "behavior" => {
                for (key, value) in r.expect_table(key, value) {
                    read_behavior(&mut config, &mut r, key, value);
                }
            }
            "claude" => {
                for (key, value) in r.expect_table(key, value) {
                    read_claude(&mut config, &mut r, key, value);
                }
            }
            "marks" => {
                for (key, value) in r.expect_table(key, value) {
                    let mut name = key.get_ref().chars();
                    match (name.next(), name.next()) {
                        (Some(c), None) if c.is_ascii_alphabetic() => {
                            if let Some(path) = r.string(key, value) {
                                let path = expand_home(&path, home);
                                if path.is_absolute() {
                                    config.marks.insert(c, path);
                                } else {
                                    r.error(value.span(), "config-mark-path");
                                }
                            }
                        }
                        _ => r.error(key.span(), "config-mark-letter"),
                    }
                }
            }
            "keys" => {
                for (mode, table) in r.expect_table(key, value) {
                    let map = match mode.get_ref().as_ref() {
                        "normal" => &mut config.normal,
                        "visual" => &mut config.visual,
                        _ => {
                            r.unknown(mode, &["normal", "visual"]);
                            continue;
                        }
                    };
                    for (lhs, rhs) in r.expect_table(mode, table) {
                        if let Ok(keys) = input::parse_keys(lhs.get_ref())
                            && let Some(first) = keys.first()
                        {
                            bound.push((*first, lhs.get_ref().to_string(), lhs.span()));
                        }
                        if let Some(text) = r.string(lhs, rhs)
                            && let Err(e) = map.bind_user(lhs.get_ref(), &text)
                        {
                            r.error(
                                lhs.span(),
                                Text::new("config-key")
                                    .with("keys", lhs.get_ref().as_ref())
                                    .with("why", Text::from(e)),
                            );
                        }
                    }
                }
            }
            "commands" => {
                for (key, value) in r.expect_table(key, value) {
                    if let Some(text) = r.string(key, value) {
                        config.commands.insert(key.get_ref().to_string(), text);
                    }
                }
            }
            "open" => config.open = read_rules(&mut r, key, value),
            "preview" => config.preview = read_rules(&mut r, key, value),
            "icon" => {
                config.icon_rules = read_icons(&mut r, key, value);
                let (set, wrong) = IconSet::new(&config.icon_rules);
                config.icon_set = set;
                for message in wrong {
                    r.error(value.span(), message);
                }
            }
            _ => r.unknown(
                key,
                &[
                    "ui", "behavior", "marks", "keys", "commands", "open", "preview", "icon",
                    "claude",
                ],
            ),
        }
    }
    for (first, keys, span) in bound {
        if first == config.claude_toggle {
            r.error(span, Text::new("config-claude-taken").with("keys", keys));
        }
    }
    if let Some(first) = broken.first()
        && !r.diagnostics().iter().any(|d| d.kind == Trouble::Limit)
    {
        let line = |at: usize| text[..at].matches('\n').count() + 1;
        let lost = mentions_confine(text).into_iter().find(|span| {
            let twice = broken.iter().any(|d| d.line == Some(line(span.start)));
            config.confine.is_none() || twice
        });
        if let Some(span) = lost {
            let why = Text::new("config-confine-broken").with("why", first.message.clone());
            r.limit(span, Text::new("config-confine").with("why", why));
        }
    }
    (config, r.finish())
}

fn read_icons<'a>(
    r: &mut Reader<'a>,
    key: &reader::Key,
    value: &reader::Value<'a>,
) -> Vec<IconRule> {
    let mut rules = Vec::new();
    for item in r.array(key, value) {
        let mut rule = IconRule {
            patterns: Vec::new(),
            class: None,
            icon: String::new(),
        };
        for (key, value) in r.expect_table(key, item) {
            match key.get_ref().as_ref() {
                "match" => {
                    for item in r.array(key, value) {
                        rule.patterns.extend(r.string(key, item));
                    }
                }
                "type" => match r.string(key, value) {
                    Some(class) if CLASSES.contains(&class.as_str()) => rule.class = Some(class),
                    _ => r.error(value.span(), "config-icon-type"),
                },
                "icon" => {
                    let icon = r.string(key, value).unwrap_or_default();
                    // The lists keep one column for it.
                    if icon.chars().count() == 1 && crate::text::width(&icon) == 1 {
                        rule.icon = icon;
                    } else {
                        r.error(value.span(), "config-icon");
                    }
                }
                _ => r.unknown(key, &["match", "type", "icon"]),
            }
        }
        if !rule.icon.is_empty() && (rule.class.is_some() || !rule.patterns.is_empty()) {
            rules.push(rule);
        }
    }
    rules
}

fn read_ui<'a>(
    config: &mut Config,
    r: &mut Reader<'a>,
    key: &reader::Key,
    value: &reader::Value<'a>,
) {
    match key.get_ref().as_ref() {
        "view" => r.choice(
            &mut config.view,
            key,
            value,
            &[("miller", View::Miller), ("dual", View::Dual)],
        ),
        "miller" => {
            let parts: Vec<u16> = r
                .array(key, value)
                .iter()
                .filter_map(|v| r.integer(key, v, 1, 1000))
                .map(|n| n as u16)
                .collect();
            match <[u16; 3]>::try_from(parts) {
                Ok(parts) => config.miller = parts,
                Err(_) => r.error(value.span(), "config-miller"),
            }
        }
        "number" => r.choice(
            &mut config.number,
            key,
            value,
            &[
                ("relative", Number::Relative),
                ("absolute", Number::Absolute),
                ("none", Number::None),
            ],
        ),
        "images" => r.choice(
            &mut config.images,
            key,
            value,
            &[
                ("auto", Images::Auto),
                ("kitty", Images::Kitty),
                ("iterm2", Images::Iterm2),
                ("sixel", Images::Sixel),
                ("blocks", Images::Blocks),
                ("none", Images::None),
            ],
        ),
        "dotfiles" => config.dotfiles = r.boolean(key, value).or(config.dotfiles),
        "scrolloff" => {
            if let Some(n) = r.integer(key, value, 0, 1000) {
                config.scrolloff = n as usize;
            }
        }
        "theme" => {
            if let Some(name) = r.string(key, value) {
                if name.is_empty() || name.contains('/') {
                    r.error(value.span(), "config-theme-name");
                } else {
                    config.theme = name;
                }
            }
        }
        "language" => {
            let mut choices = vec![("auto", None)];
            choices.extend(Lang::ALL.map(|l| (l.code(), Some(l))));
            r.choice(&mut config.language, key, value, &choices);
        }
        "icons" => r.choice(
            &mut config.icons,
            key,
            value,
            &[
                ("nerd", Icons::Nerd),
                ("ascii", Icons::Ascii),
                ("none", Icons::None),
            ],
        ),
        "columns" => {
            let mut columns = Vec::new();
            for item in r.array(key, value) {
                let mut column = Column::Name;
                let before = r.errors();
                r.choice(
                    &mut column,
                    key,
                    item,
                    &[
                        ("name", Column::Name),
                        ("size", Column::Size),
                        ("perms", Column::Perms),
                        ("mtime", Column::Mtime),
                    ],
                );
                if r.errors() == before && !columns.contains(&column) {
                    columns.push(column);
                }
            }
            if !columns.contains(&Column::Name) {
                columns.insert(0, Column::Name);
            }
            config.columns = columns;
        }
        "time_format" => {
            if let Some(format) = r.string(key, value) {
                match jiff::fmt::strtime::format(&format, &jiff::ZonedDateTime::default()) {
                    Ok(_) => config.time_format = format,
                    Err(_) => r.error(
                        value.span(),
                        Text::new("config-time").with("format", format),
                    ),
                }
            }
        }
        _ => r.unknown(
            key,
            &[
                "view",
                "miller",
                "number",
                "scrolloff",
                "images",
                "dotfiles",
                "theme",
                "icons",
                "columns",
                "time_format",
                "language",
            ],
        ),
    }
}

/// Whether it may be the name of a model, that only Claude Code knows. It
/// must not be taken for one of its options.
fn is_model(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._:/@[]".contains(c))
}

fn read_claude(config: &mut Config, r: &mut Reader, key: &reader::Key, value: &reader::Value) {
    match key.get_ref().as_ref() {
        "open" => {
            if let Some(text) = r.string(key, value) {
                config.claude_open = template(&text);
                if config.claude_open.is_none() {
                    r.error(value.span(), "config-claude-open");
                }
            }
        }
        // It chose where to open Claude Code, that has its own window now.
        "multiplexer" => r.error(key.span(), "config-claude-multiplexer"),
        "model" => {
            if let Some(name) = r.string(key, value) {
                config.claude_model = is_model(&name).then_some(name);
                if config.claude_model.is_none() {
                    r.error(value.span(), "config-claude-model");
                }
            }
        }
        "effort" => {
            let choices = Effort::ALL.map(|effort| (effort.name(), Some(effort)));
            r.choice(&mut config.claude_effort, key, value, &choices);
        }
        "window" => {
            let choices = [
                ("auto", Place::Auto),
                ("panel", Place::Panel),
                ("float", Place::Float),
            ];
            r.choice(&mut config.claude_window, key, value, &choices);
        }
        "toggle" => {
            if let Some(text) = r.string(key, value) {
                match toggle(&text) {
                    Some(key) => config.claude_toggle = key,
                    None => r.error(value.span(), "config-claude-toggle"),
                }
            }
        }
        _ => r.unknown(key, &["open", "model", "effort", "window", "toggle"]),
    }
}

/// The key that shows Claude and hides it. It is taken from Claude Code and
/// from the files, so it cannot be one that writes or that they need.
fn toggle(text: &str) -> Option<input::Key> {
    let keys = input::parse_keys(text).ok()?;
    let [key] = keys[..] else { return None };
    let is_function = matches!(key.code, input::KeyCode::F(_));
    let needed = "cdhijmwz[".chars().map(input::Key::ctrl);
    let is_free = (key.ctrl || key.alt || is_function) && !needed.into_iter().any(|k| k == key);
    is_free.then_some(key)
}

fn read_behavior(config: &mut Config, r: &mut Reader, key: &reader::Key, value: &reader::Value) {
    match key.get_ref().as_ref() {
        "trash" => {
            if let Some(b) = r.boolean(key, value) {
                config.trash = b;
            }
        }
        "undo_levels" => {
            if let Some(n) = r.integer(key, value, 0, 100_000) {
                config.undo_levels = n as usize;
            }
        }
        "timeoutlen" => {
            if let Some(n) = r.integer(key, value, 0, 60_000) {
                config.timeoutlen = n as u64;
            }
        }
        "archives" => {
            if let Some(b) = r.boolean(key, value) {
                config.archives = b;
            }
        }
        "shell" => {
            if let Some(b) = r.boolean(key, value) {
                config.shell = b;
            }
        }
        "confine" => {
            let limit = match value.get_ref().as_str() {
                Some(text) => Limit::read(text),
                None => Err("config-confine-type".into()),
            };
            match limit {
                Ok(limit) => config.confine = Some(limit),
                Err(why) => r.limit(value.span(), Text::new("config-confine").with("why", why)),
            }
        }
        "nvim" => {
            if let Some(s) = r.string(key, value) {
                config.nvim = Some(s).filter(|s| !s.trim().is_empty());
            }
        }
        "editor" => {
            if let Some(s) = r.string(key, value) {
                config.editor = Some(s).filter(|s| !s.trim().is_empty());
            }
        }
        _ => r.unknown(
            key,
            &[
                "trash",
                "undo_levels",
                "timeoutlen",
                "nvim",
                "editor",
                "archives",
                "shell",
                "confine",
            ],
        ),
    }
}

fn read_rules<'a>(r: &mut Reader<'a>, key: &reader::Key, value: &reader::Value<'a>) -> Vec<Rule> {
    let mut rules = Vec::new();
    for item in r.array(key, value) {
        let mut rule = Rule {
            name: None,
            patterns: Vec::new(),
            run: String::new(),
            background: false,
        };
        for (key, value) in r.expect_table(key, item) {
            match key.get_ref().as_ref() {
                "match" => {
                    rule.patterns = r
                        .array(key, value)
                        .iter()
                        .filter_map(|v| r.string(key, v))
                        .collect();
                }
                "run" => rule.run = r.string(key, value).unwrap_or_default(),
                "name" => rule.name = r.string(key, value),
                "background" => rule.background = r.boolean(key, value).unwrap_or(false),
                _ => r.unknown(key, &["match", "run", "background", "name"]),
            }
        }
        if rule.patterns.is_empty() || rule.run.is_empty() {
            r.error(item.span(), "config-rule");
        } else {
            rules.push(rule);
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{BindingKind, parse_keys};

    fn read(text: &str) -> (Config, Vec<String>) {
        let (config, errors) = parse(text, Path::new("c.toml"), Path::new("/home/u"));
        let shown = |d: &Diagnostic| {
            let line = d.line.map_or(String::new(), |l| format!("{l}"));
            let why = Lang::Es.catalog().text(&d.message);
            format!("{}:{line}: {why}", d.file.display())
        };
        (config, errors.iter().map(shown).collect())
    }

    #[test]
    fn k45_the_effort_is_one_of_five() {
        for effort in Effort::ALL {
            let (config, errors) = read(&format!("[claude]\neffort = \"{}\"", effort.name()));
            assert_eq!((config.claude_effort, errors.len()), (Some(effort), 0));
        }
        for wrong in ["\"mucho\"", "\"\"", "3"] {
            let (config, errors) = read(&format!("[claude]\neffort = {wrong}"));
            assert_eq!((config.claude_effort, errors.len()), (None, 1), "{wrong}");
        }
    }

    #[test]
    fn k24_the_model_is_a_name_and_not_an_option() {
        for name in ["haiku", "claude-haiku-5-5", "opus[1m]", "eu.x/y:1"] {
            let (config, errors) = read(&format!("[claude]\nmodel = \"{name}\""));
            assert_eq!(
                (config.claude_model.as_deref(), errors.len()),
                (Some(name), 0)
            );
        }
        for wrong in ["\"\"", "\"--tools\"", "\"haiku sonnet\"", "\"ñ\"", "1"] {
            let (config, errors) = read(&format!("[claude]\nmodel = {wrong}"));
            assert_eq!((config.claude_model, errors.len()), (None, 1), "{wrong}");
        }
    }

    #[test]
    fn the_example_of_the_specification_loads() {
        let spec = include_str!("../../docs/SPEC.md");
        let start = spec.find("```toml\n").unwrap() + 8;
        let end = start + spec[start..].find("```").unwrap();
        let (config, errors) = read(&spec[start..end]);
        assert_eq!(errors, Vec::<String>::new());
        assert_eq!(config.marks[&'D'], Path::new("/home/u/Documentos/"));
        assert_eq!(config.nvim.as_deref(), Some("nvim"));
        assert_eq!(config.editor.as_deref(), Some("vim"));
        assert!(config.open[0].background);
        assert!(matches!(
            config.normal.get(&parse_keys(",o").unwrap()).unwrap().kind,
            BindingKind::Ex(_)
        ));
    }

    #[test]
    fn errors_have_a_line_and_the_rest_still_counts() {
        let (config, errors) = read(
            "[ui]\nscrolloff = 'dos'\nview = \"dual\"\nnumbre = 1\n\n[marks]\nab = \"/\"\n\n[keys.normal]\n\"5x\" = \"j\"\n",
        );
        assert_eq!(config.view, View::Dual);
        assert_eq!(config.scrolloff, 4);
        assert_eq!(errors.len(), 4, "{errors:?}");
        for (error, start) in
            errors
                .iter()
                .zip(["c.toml:2:", "c.toml:4:", "c.toml:7:", "c.toml:10:"])
        {
            assert!(error.starts_with(start), "{error}");
        }
    }

    #[test]
    fn a_syntax_error_does_not_lose_the_rest() {
        let (config, errors) = read(
            "[ui]\nview = \"dual\"\nmiller = [1, 2\nscrolloff = = 3\n\n[behavior]\ntrash = false\n",
        );
        assert_eq!(config.view, View::Dual);
        assert!(!errors.is_empty());
        assert!(errors[0].starts_with("c.toml:"), "{errors:?}");
    }

    #[test]
    fn f06_no_library_speaks_for_itself() {
        let (_, errors) =
            read("ui.time_format = \"%\"\n[[icon]]\nmatch = [\"a[\"]\nicon = \"x\"\n[ui.b\n");
        for why in [
            "«%» no es un formato de fecha de strftime",
            "el patrón «a[» no es válido",
            "falta cerrar un corchete o una llave",
        ] {
            assert!(errors.iter().any(|e| e.ends_with(why)), "{why}: {errors:?}");
        }
    }

    #[test]
    fn themes_fall_back_color_by_color() {
        let (theme, errors) = Theme::parse("text = \"#010203\"\nlink = \"azul\"\n", Path::new("t"));
        assert_eq!(theme.text, Rgb(1, 2, 3));
        assert_eq!(theme.link, Theme::default().link);
        assert_eq!(errors[0].line, Some(2));
    }
}
