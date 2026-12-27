//! The command line: editing, history, completion and what each command does.

use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

use regex::bytes::{Regex, RegexBuilder};

use super::files::{Extent, LIMIT};
use super::operate::{After, first_renamed};
use super::{Effect, Goal, Mark, Mode, Question, Source, State, UNNAMED};
use crate::claude::open::Start;
use crate::config::View;
use crate::confine::Refused;
use crate::fs::{Filter, Listing, Member, Sort, SortKey};
use crate::i18n::Text;
use crate::input::ex::{self, Address, COMMANDS, Range, Statement};
use crate::input::macros::{self, Output};
use crate::input::{Command, Key, KeyCode, LineEdit, LineOutcome, Operator};
use crate::multiplexer::Multiplexer;
use crate::ops::{Mode as Transfer, ModeChange, Request, outermost, told_apart};

/// How many commands are remembered.
const HISTORY: usize = 200;
/// A user command that calls itself stops here.
const DEPTH: usize = 10;

/// A shell command for the rest of the program to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub script: OsString,
    pub env: Vec<(String, OsString)>,
    pub dir: PathBuf,
    /// Wait for a key when it ends.
    pub pause: bool,
    pub background: bool,
    pub output: Output,
}

/// Who wrote an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    /// The user, now or earlier.
    Typed,
    /// The configuration.
    Config,
}

/// What an order asks of a shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// An interactive shell or a new terminal.
    Open,
    /// A command, written by whom.
    Script(Origin),
}

/// The command line while it is being typed.
#[derive(Debug, Clone, Default)]
pub struct CommandMode {
    pub line: LineEdit,
    /// Something in the line does not come from the keys of a binding.
    typed: bool,
    /// What had been typed, and where in the history it has gone.
    recall: Option<(String, usize)>,
    pub completion: Option<Completion>,
    /// The listing that a completion waits for.
    pub(super) listing: Option<(u64, Partial)>,
}

#[derive(Debug, Clone)]
pub struct Completion {
    /// What goes before the word being completed.
    head: String,
    /// Each word, and what to say about it.
    pub choices: Vec<(String, String)>,
    pub at: usize,
}

#[derive(Debug, Clone)]
pub(super) struct Partial {
    head: String,
    /// Directory part, as typed.
    parent: String,
    stem: String,
    only_dirs: bool,
}

/// A statement waiting for those before it.
#[derive(Debug, Clone)]
pub(super) struct Queued {
    statement: Statement,
    /// Who wrote what the statement carries: its script or its arguments.
    origin: Origin,
    /// What `%a` stands for in a shell command of a definition, if not yet
    /// put in its place.
    args: Option<String>,
    depth: usize,
}

/// Lexically, as `cd` of a shell: `a/b/..` is `a`.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn smartcase(pattern: &str) -> Result<Regex, Text> {
    RegexBuilder::new(pattern)
        .case_insensitive(!pattern.chars().any(char::is_uppercase))
        .build()
        .map_err(|_| Text::new("bad-regex").with("text", pattern))
}

/// `/regex/`, or else a glob that must match the whole name.
fn pattern(text: &str) -> Result<Regex, Text> {
    if let Some(inner) = text.strip_prefix('/').and_then(|t| t.strip_suffix('/')) {
        return smartcase(inner);
    }
    let mut out = String::from("^");
    let mut class = false;
    for c in text.chars() {
        match c {
            '[' => class = true,
            ']' => class = false,
            '*' if !class => out.push_str(".*"),
            '?' if !class => out.push('.'),
            c if !class => out.push_str(&regex::escape(c.encode_utf8(&mut [0; 4]))),
            _ => {}
        }
        if class || c == '[' || c == ']' {
            out.push(c);
        }
    }
    out.push('$');
    smartcase(&out)
}

/// Whether a definition of the configuration is made of our commands.
fn is_ours(definition: &str) -> bool {
    let first = definition.split_whitespace().next().unwrap_or_default();
    definition.starts_with(':') || COMMANDS.iter().any(|(command, ..)| *command == first)
}

/// Replaces `%a`, leaving `%%` alone.
fn substitute_args(text: &str, args: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('%', Some('a')) => {
                chars.next();
                out.push_str(args);
            }
            ('%', Some('%')) => {
                chars.next();
                out.push_str("%%");
            }
            _ => out.push(c),
        }
    }
    out
}

fn escape(word: &str) -> String {
    let mut out = String::new();
    for c in word.chars() {
        if " \t\\'\"|".contains(c) {
            out.push('\\');
        }
        if c == '%' {
            out.push('%');
        }
        out.push(c);
    }
    out
}

impl State {
    /// The one place that decides what may reach a shell.
    pub(super) fn may(&self, reach: Reach) -> bool {
        self.config.shell || reach == Reach::Script(Origin::Config)
    }

    // --- Editing ---------------------------------------------------------

    pub(super) fn open_command_line(&mut self, count: Option<usize>) {
        let text = if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
            "'<,'>".to_string()
        } else {
            match count {
                Some(n) if n > 1 => format!(".,.+{}", n - 1),
                _ => String::new(),
            }
        };
        self.mode = Mode::Command(CommandMode {
            line: LineEdit::new(text),
            ..CommandMode::default()
        });
    }

    /// `replayed` is true for the keys of a binding.
    pub(super) fn command_key(&mut self, key: Key, replayed: bool) {
        let Mode::Command(mode) = &mut self.mode else {
            return;
        };
        // The history and the completion bring text of their own.
        let brought = matches!(
            (key.code, key.ctrl),
            (KeyCode::Up | KeyCode::Down | KeyCode::Tab, _) | (KeyCode::Char('p' | 'n'), true)
        );
        mode.typed |= !replayed || brought;
        match (key.code, key.ctrl) {
            (KeyCode::Up, _) | (KeyCode::Char('p'), true) => return self.recall(true),
            (KeyCode::Down, _) | (KeyCode::Char('n'), true) => return self.recall(false),
            (KeyCode::Tab, _) => return self.complete(key.shift),
            _ => {}
        }
        mode.completion = None;
        mode.listing = None;
        match mode.line.feed(key) {
            LineOutcome::Changed => mode.recall = None,
            LineOutcome::Cancel => self.mode = Mode::Normal,
            LineOutcome::Accept => {
                let text = mode.line.text().to_string();
                let origin = if mode.typed {
                    Origin::Typed
                } else {
                    Origin::Config
                };
                self.mode = Mode::Normal;
                if !text.trim().is_empty() {
                    self.commands.retain(|old| old != &text);
                    self.commands.push(text.clone());
                    let extra = self.commands.len().saturating_sub(HISTORY);
                    self.commands.drain(..extra);
                }
                self.execute(&text, origin);
            }
            LineOutcome::Moved | LineOutcome::Ignored => {}
        }
    }

    /// Moves through the commands that begin with what was typed.
    fn recall(&mut self, older: bool) {
        let Mode::Command(mode) = &mut self.mode else {
            return;
        };
        mode.completion = None;
        let (typed, at) = mode
            .recall
            .clone()
            .unwrap_or_else(|| (mode.line.text().to_string(), self.commands.len()));
        let fits = |i: &usize| self.commands[*i].starts_with(&typed);
        let found = if older {
            (0..at).rev().find(fits)
        } else {
            (at + 1..self.commands.len()).find(fits)
        };
        match found {
            Some(i) => {
                mode.line = LineEdit::new(self.commands[i].clone());
                mode.recall = Some((typed, i));
            }
            None if !older => {
                mode.line = LineEdit::new(typed);
                mode.recall = None;
            }
            None => {}
        }
    }

    // --- Completion ------------------------------------------------------

    fn complete(&mut self, back: bool) {
        let Mode::Command(mode) = &mut self.mode else {
            return;
        };
        if let Some(completion) = &mut mode.completion {
            let n = completion.choices.len();
            completion.at = (completion.at + if back { n - 1 } else { 1 }) % n;
            let word = &completion.choices[completion.at].0;
            mode.line = LineEdit::new(format!("{}{word}", completion.head));
            return;
        }
        if !mode.line.after_cursor().is_empty() {
            return;
        }
        let text = mode.line.text().to_string();
        // The start of the last word, escaped blanks apart.
        let mut start = 0;
        let mut escaped = false;
        for (i, c) in text.char_indices() {
            if !escaped && c == ' ' {
                start = i + 1;
            }
            escaped = !escaped && c == '\\';
        }
        let (head, word) = text.split_at(start);
        let name_at = text
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(text.len());
        if start <= name_at {
            let (head, word) = text.split_at(name_at);
            let catalog = self.lang.catalog();
            let mine = self.config.commands.iter();
            let shell = self.may(Reach::Open);
            let choices = COMMANDS
                .iter()
                .filter(|(name, ..)| shell || *name != "shell")
                .map(|(name, _, what)| (name.to_string(), catalog.get(what)))
                .chain(mine.map(|(name, what)| (name.clone(), what.clone())))
                .filter(|(name, _)| name.starts_with(word))
                .collect();
            return self.offer(head.into(), choices);
        }
        let command = text[name_at..]
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or_default();
        let fixed: Vec<&str> = match command {
            "set" => vec![
                "wrap",
                "nowrap",
                "millerview",
                "nomillerview",
                "dotfiles",
                "nodotfiles",
                "scrolloff=",
            ],
            "sort" => SortKey::offered(self.pane().is_list())
                .iter()
                .map(|k| k.id())
                .collect(),
            "trash" => vec!["empty"],
            "claude" => vec!["cours", "course", "curso", "off", "on"],
            "focus" => vec!["other", "left", "right"],
            "multiplexer" => Multiplexer::ALL.map(Multiplexer::name).to_vec(),
            _ => Vec::new(),
        };
        if !fixed.is_empty() {
            let choices = fixed
                .iter()
                .filter(|c| c.starts_with(word))
                .map(|c| (c.to_string(), String::new()))
                .collect();
            return self.offer(head.into(), choices);
        }
        let plain = ex::arguments(word)
            .ok()
            .and_then(|w| w.into_iter().next())
            .unwrap_or_default();
        let (parent, stem) = match plain.rfind('/') {
            Some(i) => plain.split_at(i + 1),
            None => ("", plain.as_str()),
        };
        let dir = self.path_of(Path::new(if parent.is_empty() { "." } else { parent }));
        let partial = Partial {
            head: head.into(),
            parent: parent.into(),
            stem: stem.into(),
            only_dirs: matches!(command, "cd" | "mkdir" | "tabnew"),
        };
        let id = self.fresh_id();
        if let Mode::Command(mode) = &mut self.mode {
            mode.listing = Some((id, partial));
        }
        let limit = self.config.confine.clone();
        self.effects.push(Effect::Offer { id, dir, limit });
    }

    fn offer(&mut self, head: String, choices: Vec<(String, String)>) {
        let Mode::Command(mode) = &mut self.mode else {
            return;
        };
        let Some((word, _)) = choices.first() else {
            return;
        };
        mode.line = LineEdit::new(format!("{head}{word}"));
        // With one choice the next Tab completes what follows it.
        if choices.len() > 1 {
            mode.completion = Some(Completion {
                head,
                choices,
                at: 0,
            });
        }
    }

    /// Whether this listing was for a completion, which it then feeds.
    pub(super) fn completed(
        &mut self,
        id: u64,
        result: &Result<std::sync::Arc<Listing>, Refused>,
    ) -> bool {
        let Mode::Command(mode) = &mut self.mode else {
            return false;
        };
        let Some((_, partial)) = mode.listing.take_if(|(wanted, _)| *wanted == id) else {
            return false;
        };
        let Ok(listing) = result else {
            return true;
        };
        let hidden = partial.stem.starts_with('.');
        let choices = listing
            .entries
            .iter()
            .filter(|e| !partial.only_dirs || e.is_dir())
            .filter(|e| hidden || !e.is_hidden())
            // A name that is not text cannot be written in the line.
            .filter_map(|e| Some((e.name.to_str()?, e.is_dir())))
            .filter(|(name, _)| name.starts_with(&partial.stem))
            .filter(|(name, _)| !name.chars().any(char::is_control))
            .map(|(name, dir)| {
                let slash = if dir { "/" } else { "" };
                let word = escape(&format!("{}{name}", partial.parent));
                (format!("{word}{slash}"), String::new())
            })
            .collect();
        self.offer(partial.head, choices);
        true
    }

    // --- Running ---------------------------------------------------------

    fn user_names(&self) -> Vec<&str> {
        self.config.commands.keys().map(String::as_str).collect()
    }

    /// Whether the line asks for a shell that it may not have. Nothing of
    /// such a line runs, so the commands of the configuration are looked into.
    fn forbidden(&self, statements: &[Statement], origin: Origin, depth: usize) -> bool {
        statements.iter().any(|statement| match statement {
            Statement::Shell { .. } => !self.may(Reach::Script(origin)),
            Statement::Builtin(line) => line.name == "shell" && !self.may(Reach::Open),
            Statement::User { name, .. } if depth < DEPTH => self
                .config
                .commands
                .get(name)
                .filter(|definition| is_ours(definition))
                .and_then(|definition| ex::parse(definition, &self.user_names()).ok())
                .is_some_and(|inner| self.forbidden(&inner, Origin::Config, depth + 1)),
            _ => false,
        })
    }

    pub(super) fn execute(&mut self, line: &str, origin: Origin) {
        match ex::parse(line, &self.user_names()) {
            Ok(statements) if self.forbidden(&statements, origin, 0) => self.warn("shell-off"),
            Ok(statements) => {
                self.script = statements
                    .into_iter()
                    .map(|statement| Queued {
                        statement,
                        origin,
                        args: None,
                        depth: 0,
                    })
                    .collect();
                self.script_job = None;
                self.advance();
            }
            Err(message) => self.warn(message),
        }
    }

    /// Runs what can run of a line: a statement waits for the copy or the
    /// directory that the one before it asked for.
    pub(super) fn advance(&mut self) {
        while self.script_job.is_none() && !self.pane().is_navigating() {
            let Some(queued) = self.script.pop_front() else {
                return;
            };
            let before = self.next_id;
            if let Err(message) = self.statement(queued) {
                self.script.clear();
                self.warn(message);
                return;
            }
            if !self.script.is_empty() {
                let operation = self.operations.keys().copied().find(|id| *id > before);
                // Or a file that is looked at before it is opened.
                self.script_job = operation.or(self.awaited.filter(|id| *id > before));
            }
        }
    }

    fn statement(&mut self, queued: Queued) -> Result<(), Text> {
        match queued.statement {
            Statement::Goto(address) => {
                let at = self.address(address)?;
                self.pane_mut().cursor = at;
                Ok(())
            }
            Statement::Builtin(line) => self.builtin(line),
            Statement::Shell {
                range,
                script,
                pause,
                background,
            } => {
                // `%a` of a definition is only left here when it is data.
                let args = match &queued.args {
                    Some(args) => (args.as_str(), Origin::Typed),
                    None => ("", Origin::Config),
                };
                self.run_shell(&script, range, args, queued.origin, pause, background)
            }
            Statement::User { range, name, args } => {
                if queued.depth >= DEPTH {
                    return Err(Text::new("command-loops").with("name", name));
                }
                self.user_command(&name, range, (&args, queued.origin), queued.depth + 1)
            }
        }
    }

    /// A definition with `:`, or beginning with one of our commands, is ours;
    /// any other is for the shell, as in vifm.
    fn user_command(
        &mut self,
        name: &str,
        range: Option<Range>,
        (args, origin): (&str, Origin),
        depth: usize,
    ) -> Result<(), Text> {
        let definition = self
            .config
            .commands
            .get(name)
            .cloned()
            .ok_or_else(|| Text::new("command-gone").with("name", name))?;
        if is_ours(&definition) {
            // Without a shell, the definition is read before what was typed
            // goes in: typed words add no command to it.
            let data = origin == Origin::Typed && !self.may(Reach::Script(origin));
            let statements = if data {
                ex::parse(&definition, &self.user_names())?
            } else {
                ex::parse(&substitute_args(&definition, args), &self.user_names())?
            };
            for mut statement in statements.into_iter().rev() {
                // Who wrote what this one carries, and the words still to go in.
                let (mut by, mut words) = (Origin::Config, None);
                match &mut statement {
                    Statement::Builtin(line) => {
                        if data {
                            line.args = substitute_args(&line.args, args);
                        }
                        // The range typed goes to the commands that take one.
                        line.range = line.range.or(range);
                    }
                    Statement::User { args: inner, .. }
                        if data && inner.replace("%%", "").contains("%a") =>
                    {
                        *inner = substitute_args(inner, args);
                        by = Origin::Typed;
                    }
                    Statement::Shell { .. } if data => words = Some(args.to_string()),
                    _ => {}
                }
                self.script.push_front(Queued {
                    statement,
                    origin: by,
                    args: words,
                    depth,
                });
            }
            return Ok(());
        }
        let shell = definition.strip_prefix('!').unwrap_or(&definition);
        let pause = definition.starts_with('!') && shell.starts_with('!');
        let mut script = shell.trim_start_matches('!').trim();
        let background = script.ends_with('&') && !script.ends_with("&&");
        if background {
            script = script[..script.len() - 1].trim_end();
        }
        self.run_shell(
            script,
            range,
            (args, origin),
            Origin::Config,
            pause,
            background,
        )
    }

    /// The files as a command run from the directory of the pane finds them.
    fn names_from(dir: &Path, paths: impl IntoIterator<Item = PathBuf>) -> Vec<OsString> {
        let name = |path: PathBuf| path.strip_prefix(dir).unwrap_or(&path).into();
        paths.into_iter().map(name).collect()
    }

    fn macro_context(&mut self, range: Option<Range>, args: &str) -> Result<macros::Context, Text> {
        let selection = match range {
            Some(range) => self.lines(range)?,
            None => self.picked(),
        };
        let tab = self.current_tab();
        let (pane, other) = (&tab.panes[tab.active], &tab.panes[1 - tab.active]);
        let marked: Vec<OsString> = other
            .marked_entries()
            .map(|e| other.label(e).into_owned())
            .collect();
        let other_current = other.current().map(|e| other.label(e).into_owned());
        Ok(macros::Context {
            dir: pane.dir().to_path_buf(),
            other_dir: other.dir().to_path_buf(),
            current: pane.current().map(|e| pane.label(e).into_owned()),
            selection: Self::names_from(pane.dir(), selection),
            other_selection: if marked.is_empty() {
                other_current.iter().cloned().collect()
            } else {
                marked
            },
            other_current,
            args: args.into(),
            args_are_data: false,
        })
    }

    fn run_shell(
        &mut self,
        script: &str,
        range: Option<Range>,
        (args, typed_by): (&str, Origin),
        origin: Origin,
        pause: bool,
        background: bool,
    ) -> Result<(), Text> {
        if !self.may(Reach::Script(origin)) {
            return Err("shell-off".into());
        }
        if self.pane().is_archive() {
            return Err("archives-no-commands".into());
        }
        let mut context = self.macro_context(range, args)?;
        context.args_are_data = !self.may(Reach::Script(typed_by));
        let expanded = macros::shell(script, &context).map_err(|why| {
            // If only the typed words are in the way, say how to get past it.
            if context.args_are_data && ex::arguments(&context.args).is_ok() {
                let without = macros::Context {
                    args: String::new(),
                    args_are_data: false,
                    ..context.clone()
                };
                if macros::shell(script, &without).is_ok() {
                    return Text::new("macro-typed");
                }
            }
            why
        })?;
        self.effects.push(Effect::Run(Run {
            script: expanded.script,
            env: expanded.env,
            dir: context.dir,
            pause,
            background,
            output: expanded.output,
        }));
        Ok(())
    }

    // --- Ranges ----------------------------------------------------------

    fn address(&self, address: Address) -> Result<usize, Text> {
        let pane = self.pane();
        let last = pane.len().saturating_sub(1);
        let (base, offset) = match address {
            Address::Number(n, o) => (n.saturating_sub(1), o),
            Address::Current(o) => (pane.cursor, o),
            Address::Last(o) => (last, o),
            Address::Mark(name, o) => {
                let visual = pane.last_visual.as_ref().and_then(|(a, c)| {
                    let (a, c) = (pane.position(a)?, pane.position(c)?);
                    Some((a.min(c), a.max(c)))
                });
                let at = match name {
                    '<' => visual.map(|v| v.0),
                    '>' => visual.map(|v| v.1),
                    _ => self
                        .mark(name)
                        .filter(|m| pane.is_list() || m.dir == pane.dir())
                        .and_then(|m| pane.position(&m.dir.join(m.file.as_deref()?))),
                };
                (
                    at.ok_or_else(|| Text::new("mark-not-here").with("name", name))?,
                    o,
                )
            }
        };
        Ok(base.saturating_add_signed(offset).min(last))
    }

    /// The files of a range.
    fn lines(&mut self, range: Range) -> Result<Vec<PathBuf>, Text> {
        let (a, b) = (self.address(range.from)?, self.address(range.to)?);
        let pane = self.pane_mut();
        pane.cursor = a.min(b);
        Ok((a.min(b)..=a.max(b)).filter_map(|i| pane.path(i)).collect())
    }

    /// The marked files, or the one under the cursor.
    fn picked(&self) -> Vec<PathBuf> {
        let pane = self.pane();
        let marked: Vec<PathBuf> = pane.marked_entries().map(|e| pane.path_of(e)).collect();
        if marked.is_empty() {
            pane.current_path().into_iter().collect()
        } else {
            marked
        }
    }

    /// What a command that changes files works on.
    fn targets(&mut self, range: Option<Range>) -> Result<Vec<PathBuf>, Text> {
        let paths = match range {
            Some(range) => self.lines(range)?,
            None => {
                let pane = self.pane();
                if pane.marked_entries().count() < pane.marked.len() {
                    return Err("marked-hidden".into());
                }
                self.picked()
            }
        };
        if paths.is_empty() {
            return Err("no-file".into());
        }
        self.pane_mut().marked.clear();
        Ok(paths)
    }

    // --- Our commands ----------------------------------------------------

    fn path_of(&self, path: &Path) -> PathBuf {
        let text = path.as_os_str().as_bytes();
        let path = match text.strip_prefix(b"~") {
            Some(b"") => self.home.clone(),
            Some(rest) if rest.starts_with(b"/") => {
                self.home.join(std::ffi::OsStr::from_bytes(&rest[1..]))
            }
            _ => path.to_path_buf(),
        };
        normalize(&self.pane().dir().join(path))
    }

    /// The words of the arguments, with their macros.
    fn words(&mut self, args: &str, range: Option<Range>) -> Result<Vec<OsString>, Text> {
        let mut out = Vec::new();
        let words = ex::arguments(args)?;
        if words.iter().any(|w| w.contains('%')) {
            let context = self.macro_context(range, "")?;
            for word in words {
                out.extend(macros::words(&word, &context)?);
            }
        } else {
            out.extend(words.into_iter().map(OsString::from));
        }
        Ok(out)
    }

    fn list(&mut self, title: impl Into<Text>, lines: Vec<String>, paths: Vec<Option<PathBuf>>) {
        if lines.is_empty() {
            self.info(Text::new("list-empty").with("title", title.into()));
        } else {
            self.mode = Mode::List {
                title: self.catalog().text(&title.into()),
                lines,
                paths,
                cursor: 0,
            };
        }
    }

    fn builtin(&mut self, line: ex::Line) -> Result<(), Text> {
        let ex::Line {
            range,
            name,
            bang,
            args,
        } = line;
        // Some take their argument as it is written.
        let raw = matches!(name, "filter" | "search" | "select" | "unselect" | "set");
        let words = if raw {
            Vec::new()
        } else {
            self.words(&args, range)?
        };
        let word = words.first().map(PathBuf::from);
        let text = word.as_ref().map(|w| w.to_string_lossy().into_owned());
        let tab = self.current_tab();
        let other = tab.panes[1 - tab.active].dir().to_path_buf();
        let into_other = tab.panes[1 - tab.active].is_archive() && word.is_none();
        let into_list = tab.panes[1 - tab.active].is_list() && word.is_none();
        let changes = matches!(
            name,
            "mkdir" | "touch" | "move" | "delete" | "rename" | "chmod" | "edit"
        );
        if (changes && self.refuse_in_archive()) || (name == "copy" && into_other) {
            if name == "copy" {
                self.refuse_archive();
            }
            return Ok(());
        }
        if matches!(name, "copy" | "move") && into_list {
            return Err("list-not-a-dir".into());
        }
        match name {
            "cd" => {
                let place: Source = match text.as_deref() {
                    None => self.home.clone().into(),
                    Some("-") => self
                        .pane()
                        .history
                        .peek(1, true)
                        .map(|(_, place)| place)
                        .ok_or("no-previous-dir")?,
                    Some(_) => self.path_of(word.as_deref().expect("has text")).into(),
                };
                self.navigate(place, Goal::Remembered);
            }
            "pwd" => {
                let dir = self.pane().dir().to_string_lossy().into_owned();
                self.info(Text::raw(dir));
            }
            "mkdir" | "touch" => {
                let parents = name == "mkdir" && words.first().is_some_and(|w| w == "-p");
                let paths: Vec<PathBuf> = words
                    .iter()
                    .skip(usize::from(parents))
                    .map(|w| self.path_of(Path::new(w)))
                    .collect();
                if paths.is_empty() {
                    return Err(Text::new("needs-name").with("name", name));
                }
                let title = match paths.as_slice() {
                    [path] => Text::new("job-create").with("path", self.display_path(path)),
                    _ => Text::new("job-create-many").with("n", paths.len()),
                };
                let pane = self.pane();
                // A new file would not be in the list. One that is gets a date.
                let new = name == "mkdir" || paths.iter().any(|p| pane.position(p).is_none());
                if pane.is_list() && new {
                    return Err("list-not-a-dir".into());
                }
                let request = if name == "touch" {
                    Request::Touch(paths)
                } else {
                    Request::MakeDir { paths, parents }
                };
                self.submit(title, "", After::Record, request);
            }
            "copy" | "move" => {
                let dest = match &word {
                    Some(word) if words.len() == 1 => self.path_of(word),
                    Some(_) => return Err(Text::new("one-target").with("name", name)),
                    None => other,
                };
                let paths = outermost(self.targets(range)?);
                let (mode, title, done) = if name == "copy" {
                    (Transfer::Copy, "job-copy", "done-copy")
                } else {
                    (Transfer::Move, "job-move", "done-move")
                };
                let title = Text::new(title)
                    .with("n", paths.len())
                    .with("place", self.display_path(&dest));
                let name = |path: &Path| path.file_name().unwrap_or_default().to_os_string();
                let into = |from: &PathBuf| (from.clone(), dest.join(name(from)));
                let pairs: Vec<_> = paths.iter().map(into).collect();
                let apart = told_apart(&pairs, mode == Transfer::Move);
                let repeated = apart.as_ref().and_then(|to| first_renamed(&pairs, to));
                let to = apart.unwrap_or_else(|| pairs.into_iter().map(|(_, to)| to).collect());
                let files = paths.into_iter().zip(to.iter().map(|to| name(to)));
                let request = Request::Into {
                    files: files.collect(),
                    dest,
                    mode,
                };
                self.submit_apart(repeated, title, done, request);
            }
            "delete" => {
                let register = match text.as_deref() {
                    None => None,
                    Some(t) => Some(
                        t.chars()
                            .next()
                            .filter(|c| t.len() == 1 && c.is_ascii_alphabetic())
                            .ok_or("register-letter")?,
                    ),
                };
                let paths = outermost(self.targets(range)?);
                let operator = if bang {
                    Operator::DeleteForever
                } else {
                    Operator::Delete
                };
                self.apply(operator, register, paths);
            }
            "rename" => match word {
                // In the editor, even if it is only one, as vifm does.
                None => {
                    let paths = self.targets(range)?;
                    self.begin_bulk(paths, false);
                }
                Some(new) => {
                    let paths = self.targets(range)?;
                    let [from] = paths.as_slice() else {
                        return Err("rename-many-editor".into());
                    };
                    let bytes = new.as_os_str().as_bytes();
                    if words.len() > 1 || bytes.contains(&b'/') || new == Path::new("..") {
                        return Err("rename-bad".into());
                    }
                    let to = from.with_file_name(&new);
                    let title = Text::new("job-rename").with("path", self.display_path(from));
                    let from = from.clone();
                    self.submit(title, "", After::Record, Request::Rename { from, to });
                }
            },
            "chmod" => {
                let change = text.as_deref().ok_or("usage-chmod")?;
                let change = ModeChange::parse(change)
                    .ok_or_else(|| Text::new("bad-mode").with("text", change))?;
                let paths = self.targets(range)?;
                let title = Text::new("job-chmod").with("n", paths.len());
                self.submit(title, "", After::Forget, Request::Chmod { paths, change });
            }
            "sort" => match text.as_deref() {
                None => self.command(Command::SortMenu, None, None),
                Some(t) => {
                    let (reverse, id) = match t.strip_prefix('-') {
                        Some(id) => (true, id),
                        None => (false, t.trim_start_matches('+')),
                    };
                    let key = SortKey::from_id(id)
                        .ok_or_else(|| Text::new("bad-sort").with("text", id))?;
                    let in_list = self.pane().is_list();
                    if !SortKey::offered(in_list).contains(&key) {
                        return Err("list-only".into());
                    }
                    self.pane_mut().sort = Sort { key, reverse };
                    self.refresh(self.tab, self.current_tab().active);
                }
            },
            "filter" => {
                // As in vifm: what matches is hidden, and `!` keeps it.
                let filter = if bang {
                    Filter::new(&args)
                } else {
                    Filter::excluding(&args)
                };
                self.pane_mut().update_filter(|p| p.filter = filter);
            }
            "search" => {
                if !args.is_empty() {
                    self.search = Some(smartcase(&args)?);
                }
                let at = self.search_from(false, 1)?;
                self.pane_mut().cursor = at;
            }
            "select" | "unselect" => {
                let select = name == "select";
                let found: Vec<PathBuf> = if args.is_empty() {
                    match range {
                        Some(range) => self.lines(range)?,
                        None if select => self.pane().current_path().into_iter().collect(),
                        None => self.pane().marked.iter().cloned().collect(),
                    }
                } else {
                    let wanted = pattern(&args)?;
                    let pane = self.pane();
                    (0..pane.len())
                        .filter_map(|i| pane.entry(i))
                        .filter(|e| wanted.is_match(pane.label(e).as_bytes()))
                        .map(|e| pane.path_of(e))
                        .collect()
                };
                let pane = self.pane_mut();
                for path in found {
                    if select {
                        pane.marked.insert(path);
                    } else {
                        pane.marked.remove(&path);
                    }
                }
            }
            "sync" => match word {
                None => self.command(Command::SyncOther, None, None),
                Some(path) => {
                    let path = self.path_of(&path);
                    let pane = self.pane();
                    let file = pane
                        .current()
                        .filter(|e| !e.is_dir() && pane.path_of(e) == path);
                    match file {
                        Some(e) => {
                            let dir = pane.dir_of(e).to_path_buf();
                            self.sync(dir, Goal::File(path));
                        }
                        None => self.sync(path, Goal::Remembered),
                    }
                }
            },
            "focus" => match text.as_deref() {
                Some("left") => self.focus(0),
                Some("right") => self.focus(1),
                None | Some("other") => self.focus(1 - self.current_tab().active),
                Some(t) => return Err(Text::new("bad-focus").with("text", t)),
            },
            "mark" => {
                let letter = text
                    .as_deref()
                    .filter(|t| t.len() == 1)
                    .and_then(|t| t.chars().next())
                    .filter(char::is_ascii_alphabetic)
                    .ok_or("usage-mark")?;
                let pane = self.pane();
                let mark = match words.get(1) {
                    Some(dir) => Mark {
                        dir: self.path_of(Path::new(dir)),
                        file: words.get(2).cloned(),
                    },
                    None => Mark {
                        dir: pane.current_dir().to_path_buf(),
                        file: pane.current().map(|e| e.name.clone()),
                    },
                };
                self.marks.insert(letter, mark);
                self.info(Text::new("mark-set").with("name", letter));
            }
            "marks" => {
                let (lines, paths) = self
                    .marks()
                    .into_iter()
                    .map(|(letter, mark)| {
                        let path = match &mark.file {
                            Some(file) => mark.dir.join(file),
                            None => mark.dir.clone(),
                        };
                        let line = format!("{letter}  {}", self.display_path(&path));
                        (line, Some(path))
                    })
                    .unzip();
                self.list("list-marks", lines, paths);
            }
            "registers" => {
                let mut lines = Vec::new();
                let mut paths = Vec::new();
                for (register, held) in &self.registers {
                    for h in held {
                        lines.push(format!("{register}  {}", self.display_path(&h.path)));
                        paths.push(Some(h.path.clone()));
                    }
                }
                self.list("list-registers", lines, paths);
            }
            "messages" => {
                let lines: Vec<String> = self.messages.iter().cloned().collect();
                let paths = vec![None; lines.len()];
                self.list("list-messages", lines, paths);
            }
            "undolist" => {
                let catalog = self.catalog();
                let titles = self.done.iter().rev().map(|j| &j.title);
                let lines: Vec<String> = titles.map(|t| catalog.text(t)).collect();
                let paths = vec![None; lines.len()];
                self.list("list-undo", lines, paths);
            }
            "help" => {
                let catalog = self.catalog();
                let mut lines: Vec<String> = COMMANDS
                    .iter()
                    .map(|(name, _, what)| format!(":{name:<10} {}", catalog.get(what)))
                    .collect();
                for (name, what) in &self.config.commands {
                    lines.push(format!(":{name:<10} {}", crate::text::sanitize(what)));
                }
                let paths = vec![None; lines.len()];
                self.list("list-commands", lines, paths);
            }
            "tabnew" => {
                let dir = word.map(|w| self.path_of(&w));
                self.command(Command::TabNew, None, None);
                if let Some(dir) = dir {
                    self.navigate(dir, Goal::Remembered);
                }
            }
            "tabclose" => self.command(Command::TabClose, None, None),
            "view" => {
                let tab = self.tab_mut();
                match tab.view {
                    View::Miller => tab.miller_preview = bang || !tab.miller_preview,
                    View::Dual | View::Single => tab.quick_preview = bang || !tab.quick_preview,
                }
            }
            "shell" => self.command(Command::Shell, None, None),
            "edit" => {
                let paths = if words.is_empty() {
                    self.targets(range)?
                } else {
                    words.iter().map(|w| self.path_of(Path::new(w))).collect()
                };
                self.open(Effect::EditAll(paths));
            }
            "file" if self.pane().is_archive() => {
                return Err("open-inside-with-enter".into());
            }
            "file" => self.ask_programs(super::Purpose::Menu),
            "compare" if words.is_empty() => self.compare_dirs(bang)?,
            "compare" => {
                return Err("compare-no-args".into());
            }
            "trash" => match text.as_deref() {
                None => {
                    let dir = self.trash_dir.join("files");
                    self.navigate(dir, Goal::Remembered);
                }
                Some("empty") => self.ask_to_empty_trash()?,
                Some(t) => return Err(Text::new("trash-unknown").with("text", t)),
            },
            "empty" if words.is_empty() => self.ask_to_empty_trash()?,
            "empty" => return Err("empty-no-args".into()),
            "claude" => {
                let start = match text.as_deref() {
                    None => Start::Open,
                    Some("curso" | "course" | "cours") => Start::Course,
                    Some("on") => Start::Listen,
                    Some("off") => {
                        self.stop_claude();
                        return Ok(());
                    }
                    Some(_) => return Err("claude-usage".into()),
                };
                if words.len() > 1 {
                    return Err("claude-usage".into());
                }
                self.start_claude(start);
            }
            "multiplexer" => {
                if self.choosing {
                    return Err("multiplexer-choosing".into());
                }
                let one = match text.as_deref() {
                    None => None,
                    Some(name) => Some(
                        Multiplexer::from_name(name)
                            .filter(|_| words.len() == 1)
                            .ok_or("multiplexer-usage")?,
                    ),
                };
                self.effects.push(Effect::FindMultiplexer(one));
            }
            "jobs" => self.focus_jobs(),
            "back" => self.history(1, true),
            "forward" => self.history(1, false),
            "set" => {
                for option in args.split_whitespace() {
                    self.set(option)?;
                }
            }
            "reload" => {
                self.effects.push(Effect::ReloadConfig);
                self.refresh(self.tab, self.current_tab().active);
            }
            "q" if self.tabs.len() > 1 => {
                self.tabs.remove(self.tab);
                self.tab = self.tab.min(self.tabs.len() - 1);
            }
            "q" | "qa" => self.quit(!bang),
            "wq" | "x" => self.quit(true),
            other => return Err(Text::new("does-nothing-yet").with("name", other)),
        }
        Ok(())
    }

    fn ask_to_empty_trash(&mut self) -> Result<(), Text> {
        if !self.operations.is_empty() {
            return Err("busy-wait".into());
        }
        let near = self.pane().dir().to_path_buf();
        self.mode = Mode::Confirm(Question::EmptyTrash { near });
        Ok(())
    }

    fn set(&mut self, option: &str) -> Result<(), Text> {
        let (name, value) = match option.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (option, None),
        };
        let number = || {
            value
                .and_then(|v| v.parse::<u64>().ok())
                .ok_or_else(|| Text::new("needs-number").with("name", name))
        };
        match name {
            "wrap" => self.wrap = true,
            "nowrap" => self.wrap = false,
            "wrap!" | "invwrap" => self.wrap = !self.wrap,
            "millerview" => self.tab_mut().view = View::Miller,
            "nomillerview" => self.tab_mut().view = View::Dual,
            // Of the active pane, like `za`.
            "dotfiles" | "nodotfiles" | "dotfiles!" | "invdotfiles" if self.pane().is_list() => {
                return Err("list-shows-hidden".into());
            }
            "dotfiles" => self.pane_mut().update_filter(|p| p.show_hidden = true),
            "nodotfiles" => self.pane_mut().update_filter(|p| p.show_hidden = false),
            "dotfiles!" | "invdotfiles" => {
                self.pane_mut()
                    .update_filter(|p| p.show_hidden = !p.show_hidden);
            }
            "scrolloff" => self.config.scrolloff = number()?.min(999) as usize,
            "timeoutlen" => self.config.timeoutlen = number()?,
            "undolevels" => self.config.undo_levels = number()?.min(10_000) as usize,
            _ => return Err(Text::new("unknown-option").with("name", option)),
        }
        Ok(())
    }

    /// The next file that matches the last `:search`, going round.
    pub(super) fn search_from(&self, reverse: bool, n: usize) -> Result<usize, Text> {
        let pattern = self.search.as_ref().ok_or("no-search")?;
        let pane = self.pane();
        let len = pane.len();
        let matches: Vec<usize> = (1..=len)
            .map(|step| {
                if reverse {
                    (pane.cursor + len - step % len) % len
                } else {
                    (pane.cursor + step) % len
                }
            })
            .filter(|&i| {
                pane.entry(i)
                    .is_some_and(|e| pattern.is_match(pane.label(e).as_bytes()))
            })
            .collect();
        match matches.len() {
            0 => Err(Text::new("search-not-found").with("text", pattern.as_str())),
            found => Ok(matches[(n.max(1) - 1) % found]),
        }
    }

    // --- Windows of lines ------------------------------------------------

    pub(super) fn list_key(&mut self, key: Key) {
        let half = usize::from(self.size.1 / 2).max(1);
        let Mode::List {
            lines,
            paths,
            cursor,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let last = lines.len().saturating_sub(1);
        match (key.code, key.ctrl) {
            (KeyCode::Char('d'), true) => *cursor = (*cursor + half).min(last),
            (KeyCode::Char('u'), true) => *cursor = cursor.saturating_sub(half),
            (KeyCode::Char('c'), true) | (KeyCode::Char('q') | KeyCode::Esc, _) => {
                self.mode = Mode::Normal;
            }
            (KeyCode::Char('j') | KeyCode::Down, _) => *cursor = (*cursor + 1).min(last),
            (KeyCode::Char('k') | KeyCode::Up, _) => *cursor = cursor.saturating_sub(1),
            (KeyCode::Char('g') | KeyCode::Home, _) => *cursor = 0,
            (KeyCode::Char('G') | KeyCode::End, _) => *cursor = last,
            (KeyCode::Enter | KeyCode::Char('l'), _) => {
                if let Some(Some(path)) = paths.get(*cursor) {
                    let path = path.clone();
                    self.mode = Mode::Normal;
                    self.go_to(&path);
                }
            }
            _ => {}
        }
    }

    /// The directory of a file, with the cursor on it.
    pub(super) fn go_to(&mut self, path: &Path) {
        match (path.parent(), path.file_name()) {
            (Some(parent), Some(_)) => {
                self.navigate(parent.to_path_buf(), Goal::File(path.to_path_buf()));
            }
            _ => self.navigate(path.to_path_buf(), Goal::Remembered),
        }
    }

    /// What a command printed, when it was asked for.
    pub(super) fn command_output(
        &mut self,
        title: String,
        dir: &Path,
        output: Output,
        mut lines: Vec<Vec<u8>>,
        cut: bool,
    ) {
        if !matches!(self.mode, Mode::Normal) {
            return self.warn(Text::new("output-late").with("title", title));
        }
        if output == Output::Files {
            lines.retain(|line| !line.is_empty());
            let title = Text::raw(title);
            if lines.is_empty() {
                return self.warn(Text::new("list-no-files").with("what", title));
            }
            let total = lines.len();
            lines.truncate(LIMIT);
            let extent = match total > LIMIT {
                _ if cut => Extent::Cut,
                true => Extent::Of {
                    total,
                    unfinished: false,
                },
                false => Extent::Whole,
            };
            let path = |line: &Vec<u8>| normalize(&dir.join(std::ffi::OsStr::from_bytes(line)));
            let members = lines.iter().map(|line| Member::new(path(line), None));
            let members = members.collect();
            let pane = self.current_tab().active;
            return self.open_list(pane, title, extent, dir.to_path_buf(), members, true);
        }
        let paths = vec![None; lines.len()];
        let lines = lines
            .iter()
            .map(|line| {
                let text = String::from_utf8_lossy(line).replace('\t', "    ");
                crate::text::sanitize(&text).into_owned()
            })
            .collect();
        self.list(Text::raw(title), lines, paths);
    }

    /// The trash is gone: what the registers had there is too.
    /// Except what is in a trash that was spared.
    pub(super) fn forget_trashed(&mut self, spared: &[PathBuf]) {
        for held in self.registers.values_mut() {
            held.retain(|h| !h.trashed || spared.iter().any(|t| h.path.starts_with(t)));
        }
        self.registers
            .retain(|name, held| *name == UNNAMED || !held.is_empty());
    }
}
