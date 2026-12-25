//! The macros of the command line. A file name is only ever a name: it never
//! becomes part of the text that a shell reads. Each value travels in an
//! environment variable and the script refers to it, so even where quoting
//! rules are misjudged the worst that can happen is a name split in two.
//! Places where a shell evaluates the value of a variable again are refused.

use super::ex;
use crate::i18n::Text;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// What the macros stand for. Selections are names in their directory.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub dir: PathBuf,
    pub other_dir: PathBuf,
    pub current: Option<OsString>,
    pub selection: Vec<OsString>,
    pub other_current: Option<OsString>,
    pub other_selection: Vec<OsString>,
    pub args: String,
    /// `%a` is words for a program, as the names of `%f`, and never code.
    pub args_are_data: bool,
}

/// What to do with what the command prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Output {
    #[default]
    Show,
    Menu,
    /// Lines are file names, shown as a list.
    Files,
    Ignore,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expanded {
    pub script: OsString,
    pub env: Vec<(String, OsString)>,
    pub output: Output,
}

/// Programs that run the text after `-c` as a shell script.
const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "dash", "ksh", "fish", "script"];
/// Programs whose `-c` or `-e` is code of another language.
const INTERPRETERS: [&str; 10] = [
    "python", "python3", "perl", "ruby", "node", "lua", "vi", "vim", "nvim", "lvim",
];
/// Programs that hand their arguments to a shell, often far from here.
const EVALUATORS: [&str; 6] = ["ssh", "su", "watch", "parallel", "tmux", "trap"];
/// Programs that run the program named after them: typed words may not be it.
const LAUNCHERS: [&str; 6] = ["sudo", "doas", "nice", "setsid", "stdbuf", "xargs"];

enum Token {
    Files(Vec<OsString>),
    Args,
    Percent,
    Flag(Output),
}

/// Reads the macro after a `%`. Gives what it stands for and how many
/// characters it takes. `quoting` adds `./` to what looks like an option.
fn read_macro(rest: &[char], context: &Context, quoting: bool) -> Result<(Token, usize), Text> {
    let Some(&letter) = rest.first() else {
        return Err("macro-lone-percent".into());
    };
    let here = |names: &[OsString]| names.to_vec();
    let there = |names: &[OsString]| {
        let full = |n: &OsString| context.other_dir.join(n).into_os_string();
        names.iter().map(full).collect::<Vec<_>>()
    };
    let one = |name: &Option<OsString>| name.iter().cloned().collect::<Vec<_>>();
    let mut values = match letter {
        'c' => one(&context.current),
        'C' => there(&one(&context.other_current)),
        'f' => here(&context.selection),
        'F' => there(&context.other_selection),
        'd' => vec![context.dir.clone().into_os_string()],
        'D' => vec![context.other_dir.clone().into_os_string()],
        'a' => return Ok((Token::Args, 1)),
        '%' => return Ok((Token::Percent, 1)),
        'm' => return Ok((Token::Flag(Output::Menu), 1)),
        'u' => return Ok((Token::Flag(Output::Files), 1)),
        'i' => return Ok((Token::Flag(Output::Ignore), 1)),
        other => return Err(Text::new("macro-unknown").with("c", other)),
    };
    let mut used = 1;
    while rest.get(used) == Some(&':') {
        let Some(&modifier @ ('p' | 'h' | 't' | 'r' | 'e')) = rest.get(used + 1) else {
            break;
        };
        for value in &mut values {
            *value = modify(value, modifier, &context.dir);
        }
        used += 2;
    }
    if quoting {
        values.iter_mut().for_each(not_an_option);
    }
    Ok((Token::Files(values), used))
}

/// A value that looks like an option goes as a path, as in vifm.
fn not_an_option(value: &mut OsString) {
    if value.as_bytes().starts_with(b"-") {
        let mut safe = OsString::from("./");
        safe.push(&*value);
        *value = safe;
    }
}

fn modify(value: &OsStr, modifier: char, dir: &Path) -> OsString {
    let path = Path::new(value);
    match modifier {
        'p' => dir.join(path).into_os_string(),
        'h' => match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.into(),
            Some(_) => ".".into(),
            None => value.into(),
        },
        't' => path.file_name().unwrap_or(value).into(),
        'r' => match path.extension() {
            Some(extension) => {
                let bytes = value.as_bytes();
                let end = bytes.len() - extension.len() - 1;
                OsString::from_vec(bytes[..end].to_vec())
            }
            None => value.into(),
        },
        _ => path.extension().map(OsString::from).unwrap_or_default(),
    }
}

/// The arguments of one of our own commands: no shell reads them.
pub fn words(token: &str, context: &Context) -> Result<Vec<OsString>, Text> {
    let chars: Vec<char> = token.chars().collect();
    let mut out = OsString::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '%' {
            out.push(chars[at].encode_utf8(&mut [0; 4]));
            at += 1;
            continue;
        }
        let (token, used) = read_macro(&chars[at + 1..], context, false)?;
        match token {
            Token::Percent => out.push("%"),
            Token::Args => out.push(&context.args),
            Token::Flag(_) => return Err("macro-shell-only".into()),
            Token::Files(values) => {
                if at == 0 && used + 1 == chars.len() {
                    return Ok(values);
                }
                match values.as_slice() {
                    [] => {}
                    [value] => out.push(value),
                    _ => return Err("macro-many-in-word".into()),
                }
            }
        }
        at += used + 1;
    }
    Ok(vec![out])
}

/// How the script treats the text at some point.
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    /// Top level, or inside `$( )` with this many parentheses open.
    Plain(u32),
    Double,
}

/// What a quoted argument will be to the program that gets it.
#[derive(Clone, Copy, PartialEq)]
enum Argument {
    Data,
    Script,
    Code,
}

/// A command interrupted by a `$( )`.
struct Outer {
    words: Vec<(String, bool)>,
    word: String,
    quote: bool,
    redirect: bool,
    piped: bool,
    /// The substitution is part of a program.
    code: bool,
}

struct Scanner<'a> {
    chars: Vec<char>,
    at: usize,
    context: &'a Context,
    out: OsString,
    env: &'a mut Vec<(String, OsString)>,
    output: Output,
    frames: Vec<Frame>,
    /// Arguments of the command being read, and whether each had quotes.
    words: Vec<(String, bool)>,
    word: String,
    /// The word being read has quotes, so it is an argument even if empty.
    quote: bool,
    /// The word being read is where a redirection goes.
    redirect: bool,
    /// The commands around each `$( )` being read.
    outer: Vec<Outer>,
    /// Whether the command being read is fed by a pipe.
    piped: bool,
    /// Whether some command takes its program from a pipe.
    fed: bool,
    /// Why no macro can be expanded from here on.
    tainted: Option<&'static str>,
    used: bool,
}

/// What a script calls for itself when it has a macro of files.
pub fn shell(template: &str, context: &Context) -> Result<Expanded, Text> {
    let template = &if context.args_are_data {
        // It stays, and each word is expanded where it is.
        template.to_string()
    } else {
        with_args(template, &context.args)
    };
    let mut env = Vec::new();
    let Scanned {
        script,
        output,
        used,
        fed,
    } = scan(template, context, &mut env)?;
    if used && fed {
        return Err("macro-piped".into());
    }
    let evaluates = template
        .split(|c: char| !c.is_alphanumeric() && c != '[' && c != '_')
        .any(|w| matches!(w, "eval" | "let" | "[["));
    if used && (evaluates || template.contains("((")) {
        return Err("macro-eval".into());
    }
    // The shell deletes these pairs before reading anything, so they can hide
    // a program name or split a `$(` that the scan would miss.
    if used && template.contains("\\\n") {
        return Err("macro-split-line".into());
    }
    Ok(Expanded {
        script,
        env,
        output,
    })
}

struct Scanned {
    script: OsString,
    output: Output,
    /// It has macros of files.
    used: bool,
    /// It pipes into an interpreter that reads its program from there.
    fed: bool,
}

fn scan(
    template: &str,
    context: &Context,
    env: &mut Vec<(String, OsString)>,
) -> Result<Scanned, Text> {
    let mut scanner = Scanner {
        chars: template.chars().collect(),
        at: 0,
        context,
        out: OsString::new(),
        env,
        output: Output::Show,
        frames: vec![Frame::Plain(0)],
        words: Vec::new(),
        word: String::new(),
        quote: false,
        redirect: false,
        outer: Vec::new(),
        piped: false,
        fed: false,
        tainted: None,
        used: false,
    };
    scanner.run()?;
    scanner.end_command();
    Ok(Scanned {
        script: scanner.out,
        output: scanner.output,
        used: scanner.used,
        fed: scanner.fed,
    })
}

/// Closes what a word keeps of an expansion, which starts with its `$`.
const END: char = '\0';

/// What a word keeps of a `$( )` without quotes, before its `END`.
const SPLIT: &str = "$(";

/// Words that go before the program that a command runs.
fn goes_before(word: &str) -> bool {
    const BEFORE: [&str; 14] = [
        "{", "!", "if", "then", "elif", "else", "do", "while", "until", "exec", "command", "nohup",
        "env", "time",
    ];
    BEFORE.contains(&word)
        || word.starts_with('-')
        || (word.contains('=') && !word.starts_with('$'))
}

/// Whether the word may be any flag: the value of a variable, or what a
/// command prints.
fn is_opaque((word, quoted): &(String, bool)) -> bool {
    word.contains(SPLIT) || (!quoted && word.contains('$'))
}

/// The word if its expansions are empty. A macro that has a value is a `%`.
fn bare(word: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in word.chars() {
        match c {
            '$' => inside = true,
            END => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Whether the word so far is `name=`, what follows being the value.
fn assigns(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    })
}

/// The name of the program that a word would run.
fn program(word: &str) -> String {
    let word = bare(word);
    word.rsplit('/').next().unwrap_or(&word).to_string()
}

fn is_option(word: &str) -> bool {
    bare(word).starts_with(['-', '+'])
}

/// Whether the word may be gone when the program starts.
fn may_vanish((word, quoted): &(String, bool)) -> bool {
    !quoted && word.starts_with('$') && bare(word).is_empty()
}

/// Whether the word may be a flag that introduces code. What a variable or a
/// file name adds to a flag is not known.
fn is_code_flag(word: &str, letters: &[char]) -> bool {
    let known = bare(word);
    known.starts_with('-')
        && !known.starts_with("--")
        && (known.contains(letters) || known.contains('%') || word.contains('$'))
}

/// Whether the next word belongs to this option, as in `-o errexit`.
fn takes_a_name(word: &str) -> bool {
    is_option(word) && bare(word).contains(['o', 'O'])
}

/// The template with what was typed after the command, which is code of the
/// user, in the place of `%a`.
fn with_args(template: &str, args: &str) -> String {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('%', Some('a')) => {
                chars.next();
                out.push_str(&args.replace('%', "%%"));
            }
            ('%', Some(&next)) => {
                chars.next();
                out.extend(['%', next]);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Whether a command with these words takes what arrives on its standard input
/// as the program to run. A variable may name a shell.
fn reads_its_program(words: &[(String, bool)]) -> bool {
    let skipped = words.iter().take_while(|(w, _)| goes_before(w));
    let [first, words @ ..] = &words[skipped.count()..] else {
        return false;
    };
    // Without a variable that is empty, the program is the next word.
    if may_vanish(first) && reads_its_program(words) {
        return true;
    }
    let first = first.0.as_str();
    let name = program(first);
    let name = name.as_str();
    // Editors take their input as text to edit.
    let shell = name != "script" && SHELLS.contains(&name);
    let interpreter =
        INTERPRETERS.contains(&name) && !name.ends_with("vi") && !name.ends_with("vim");
    let variable = first.contains('$')
        && !["$EDITOR", "$VISUAL", "$PAGER"].contains(&first.trim_end_matches(END));
    if !(shell || interpreter || variable) {
        return false;
    }
    let code: &[char] = if shell { &['c'] } else { &['c', 'e', 'm'] };
    let mut named = false;
    for word in words {
        let known = bare(&word.0);
        if known == "-" || (shell && known.starts_with('-') && known.contains('s')) {
            return true;
        }
        // Here the flag must be sure: without it the program is piped.
        if word.0.starts_with('-') && !known.starts_with("--") && known.contains(code) {
            return false;
        }
        if may_vanish(word) {
            continue;
        }
        let option = is_option(&word.0);
        if !option && !named {
            return false;
        }
        named = takes_a_name(&word.0);
    }
    true
}

impl Scanner<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn keep(&mut self, n: usize) {
        for _ in 0..n {
            if let Some(c) = self.peek(0) {
                self.out.push(c.encode_utf8(&mut [0; 4]));
                self.at += 1;
            }
        }
    }

    fn frame(&self) -> Frame {
        *self.frames.last().expect("the top level stays")
    }

    fn end_word(&mut self) {
        let word = std::mem::take(&mut self.word);
        let quoted = std::mem::take(&mut self.quote);
        // Where a redirection goes is not an argument.
        if (!word.is_empty() || quoted) && !std::mem::take(&mut self.redirect) {
            self.words.push((word, quoted));
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        // An empty command, as before a line break, keeps the pipe waiting.
        if !self.words.is_empty() {
            self.fed |= self.piped && reads_its_program(&self.words);
            self.piped = false;
        }
        self.words.clear();
        self.redirect = false;
    }

    fn open_substitution(&mut self) {
        let code = self.argument() != Argument::Data;
        self.outer.push(Outer {
            words: std::mem::take(&mut self.words),
            word: std::mem::take(&mut self.word),
            quote: std::mem::take(&mut self.quote),
            redirect: std::mem::take(&mut self.redirect),
            piped: std::mem::take(&mut self.piped),
            code,
        });
        self.frames.push(Frame::Plain(0));
    }

    fn close_substitution(&mut self) {
        self.end_command();
        self.frames.pop();
        if let Some(outer) = self.outer.pop() {
            self.words = outer.words;
            self.word = outer.word;
            self.quote = outer.quote;
            self.redirect = outer.redirect;
            self.piped = outer.piped;
            // What it leaves in the word is not known here. Without quotes it
            // may be several words.
            let quoted = self.frame() == Frame::Double;
            self.word.push_str(if quoted { "$" } else { SPLIT });
            self.word.push(END);
        }
    }

    /// Whether the command being read has one of these programs. A variable
    /// may hold any of them.
    fn runs(&self, names: &[&str]) -> bool {
        self.words.iter().any(|(w, _)| {
            names.contains(&program(w).as_str()) || (names == SHELLS && w.starts_with('$'))
        })
    }

    /// What the argument being read is for the command: whatever has been
    /// written of it, the words before decide.
    fn argument(&self) -> Argument {
        if self.runs(&SHELLS) && self.introduced(&SHELLS, &['c'], false) {
            Argument::Script
        } else if self.runs(&INTERPRETERS) && self.introduced(&INTERPRETERS, &['c', 'e'], true) {
            Argument::Code
        } else {
            Argument::Data
        }
    }

    /// Whether a flag with one of these letters makes code of the argument
    /// being read. `attached` is for `perl -e'…'`.
    fn introduced(&self, names: &[&str], letters: &[char], attached: bool) -> bool {
        // From a program known by its name, a variable may be such a flag.
        let known = self
            .words
            .iter()
            .position(|(w, _)| names.contains(&program(w).as_str()));
        let mut pending = false;
        // The program is already there, so what follows is data.
        let mut settled = false;
        let mut named = false;
        for (i, word) in self.words.iter().enumerate() {
            let (text, quoted) = word;
            let after = known.is_some_and(|k| i > k);
            let option = is_option(text);
            if known == Some(i) {
                (pending, settled) = (false, false);
            } else if is_code_flag(text, letters) {
                pending = true;
                settled = attached && *quoted;
            } else if after && !settled && is_opaque(word) {
                pending = true;
            } else if pending {
                // Only a quoted word is sure to be there when the shell runs.
                settled |= *quoted && !option && !named && text != "$@\0";
            } else if after {
                // The file of a script.
                settled |= !option && !named && !bare(text).is_empty();
            }
            named = takes_a_name(text);
        }
        let word = (self.word.clone(), self.quote);
        is_code_flag(&word.0, letters)
            || (known.is_some() && !settled && is_opaque(&word))
            || (pending && !settled)
    }

    /// Whether the program of the command being read is what another prints:
    /// it may be a shell with its flags.
    fn runs_what_is_printed(&self) -> bool {
        let reading = (self.word.clone(), self.quote);
        self.words
            .iter()
            .chain([&reading])
            .skip_while(|(w, _)| goes_before(w))
            .find(|w| !may_vanish(w) || w.0.contains(SPLIT))
            .is_some_and(|(w, _)| w.contains(SPLIT))
    }

    fn run(&mut self) -> Result<(), Text> {
        while let Some(c) = self.peek(0) {
            if c == '%' {
                self.expand()?;
                continue;
            }
            match (self.frame(), c) {
                // Before a macro it would escape the quotes put around it.
                (frame, '\\') if self.peek(1) == Some('%') => {
                    if frame == Frame::Double {
                        self.out.push("\\\\");
                        self.word.push('\\');
                    }
                    self.at += 1;
                }
                (_, '\\') => {
                    if let Some(next) = self.peek(1) {
                        self.word.push(next);
                    }
                    self.keep(2);
                }
                (_, '$') => self.dollar(),
                (_, '`') => {
                    self.tainted.get_or_insert("macro-backquotes");
                    self.keep(1);
                }
                (Frame::Double, '"') => {
                    self.frames.pop();
                    self.keep(1);
                }
                (Frame::Double, c) => {
                    self.word.push(c);
                    self.keep(1);
                }
                (Frame::Plain(_), '\'') => self.single()?,
                (Frame::Plain(_), '"') => {
                    // Asked before these quotes count for the word.
                    if self.argument() == Argument::Data {
                        self.frames.push(Frame::Double);
                        self.keep(1);
                    } else {
                        self.double_script()?;
                    }
                    self.quote = true;
                }
                (Frame::Plain(_), '#') if self.word.is_empty() && !self.quote => {
                    while let Some(c) = self.peek(0).filter(|&c| c != '\n') {
                        if c == '%' && self.peek(1) != Some('%') {
                            return Err("macro-comment".into());
                        }
                        self.keep(1);
                    }
                }
                (Frame::Plain(_), '<') if self.peek(1) == Some('<') => {
                    self.tainted.get_or_insert("macro-heredoc");
                    self.keep(2);
                }
                (Frame::Plain(depth), '(') => {
                    *self.frames.last_mut().expect("not empty") = Frame::Plain(depth + 1);
                    self.end_command();
                    self.keep(1);
                }
                (Frame::Plain(depth), ')') => {
                    if depth > 0 {
                        *self.frames.last_mut().expect("not empty") = Frame::Plain(depth - 1);
                    } else if self.frames.len() > 1 {
                        self.close_substitution();
                        self.keep(1);
                        continue;
                    }
                    self.end_command();
                    self.keep(1);
                }
                (Frame::Plain(_), '|') => {
                    self.end_command();
                    let or = self.peek(1) == Some('|');
                    self.piped = !or;
                    self.keep(if or { 2 } else { 1 });
                }
                (Frame::Plain(_), '&') if self.peek(1) == Some('>') => {
                    self.end_word();
                    self.keep(1);
                }
                (Frame::Plain(_), ';' | '&' | '\n') => {
                    self.end_command();
                    self.keep(1);
                }
                (Frame::Plain(_), ' ' | '\t') => {
                    self.end_word();
                    self.keep(1);
                }
                (Frame::Plain(_), '<' | '>') => {
                    // In `2>x` the number belongs to the redirection.
                    if !self.quote && self.word.chars().all(|c| c.is_ascii_digit()) {
                        self.word.clear();
                    }
                    self.end_word();
                    self.redirect = true;
                    // `>&`, `<&` and `>|` separate no commands.
                    let pair = matches!(self.peek(1), Some('&' | '|' | '>'));
                    self.keep(if pair { 2 } else { 1 });
                }
                (Frame::Plain(_), c) => {
                    // `{-c,x}` becomes several words that are not seen here.
                    let alone = self.word.is_empty() && !self.quote;
                    let next = self.peek(1);
                    if c == '{'
                        && next != Some('}')
                        && !(alone && next.is_none_or(char::is_whitespace))
                    {
                        self.tainted.get_or_insert("macro-braces");
                    }
                    self.word.push(c);
                    if self.word == "case" && self.frames.len() > 1 {
                        self.tainted.get_or_insert("macro-case");
                    }
                    self.keep(1);
                }
            }
        }
        Ok(())
    }

    fn dollar(&mut self) {
        match self.peek(1) {
            Some('(') if self.peek(2) != Some('(') => {
                self.open_substitution();
                self.keep(2);
            }
            Some('{') => {
                let name = self.chars[self.at + 2..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || **c == '_')
                    .count();
                if self.peek(2 + name) == Some('}') {
                    self.variable(2, name);
                    self.keep(name + 3);
                } else {
                    self.tainted.get_or_insert("macro-braces");
                    self.variable(2, 0);
                    self.keep(2);
                }
            }
            Some('\'') => {
                self.tainted.get_or_insert("macro-ansi-quotes");
                self.keep(1);
            }
            Some('[' | '(') => {
                self.tainted.get_or_insert("macro-arithmetic");
                self.keep(2);
            }
            Some(c) if c.is_ascii_digit() || "@*#?-!$".contains(c) => {
                self.variable(1, 1);
                self.keep(2);
            }
            _ => {
                let name = self.chars[self.at + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
                    .count();
                self.variable(1, name);
                self.keep(1 + name);
            }
        }
    }

    /// Adds to the word a variable whose name is that far from the cursor.
    fn variable(&mut self, ahead: usize, name: usize) {
        let from = self.at + ahead;
        self.word.push('$');
        self.word.extend(&self.chars[from..from + name]);
        self.word.push(END);
    }

    /// The text up to the closing quote, and where that quote is.
    fn quoted(&self, quote: char) -> Option<(String, usize)> {
        let mut at = self.at + 1;
        while let Some(&c) = self.chars.get(at) {
            if c == quote {
                return Some((self.chars[self.at + 1..at].iter().collect(), at));
            }
            at += if c == '\\' && quote == '"' { 2 } else { 1 };
        }
        None
    }

    fn has_macro(text: &str) -> bool {
        text.replace("%%", "").contains('%')
    }

    /// The text of a script inside a script, expanded as such. It runs as a
    /// child and inherits the variables.
    fn inner(&mut self, text: &str) -> Result<OsString, Text> {
        let inner = scan(text, self.context, self.env)?;
        if inner.output != Output::Show {
            self.output = inner.output;
        }
        self.used |= inner.used;
        self.fed |= inner.fed;
        Ok(inner.script)
    }

    fn single(&mut self) -> Result<(), Text> {
        let Some((text, end)) = self.quoted('\'') else {
            return Err("ex-open-quote".into());
        };
        let argument = self.argument();
        if argument == Argument::Code && Self::has_macro(&text) {
            return Err("macro-in-program".into());
        }
        if argument == Argument::Script {
            let script = self.inner(&text)?;
            self.out.push("'");
            self.out.push(script);
            self.out.push("'");
            self.word.push_str(&text);
        } else {
            self.out.push("'");
            let mut at = self.at + 1;
            while at < end {
                if self.chars[at] == '%' {
                    self.out.push("'");
                    self.at = at;
                    self.expand()?;
                    at = self.at;
                    self.out.push("'");
                } else {
                    self.out.push(self.chars[at].encode_utf8(&mut [0; 4]));
                    self.word.push(self.chars[at]);
                    at += 1;
                }
            }
            self.out.push("'");
        }
        self.quote = true;
        self.at = end + 1;
        Ok(())
    }

    /// `sh -c "…"`: the outer shell takes one level of escapes before the
    /// inner one reads it.
    fn double_script(&mut self) -> Result<(), Text> {
        let argument = self.argument();
        let Some((text, end)) = self.quoted('"') else {
            return Err("ex-open-quote".into());
        };
        if !Self::has_macro(&text) {
            while self.at <= end {
                self.keep(1);
            }
            return Ok(());
        }
        if argument == Argument::Code {
            return Err("macro-in-program".into());
        }
        let mut plain = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' if chars.peek().is_some_and(|n| "\"\\$`".contains(*n)) => {
                    plain.extend(chars.next());
                }
                '$' | '`' => {
                    return Err("macro-double-quotes".into());
                }
                c => plain.push(c),
            }
        }
        let script = self.inner(&plain)?;
        let mut escaped = Vec::new();
        for &b in script.as_bytes() {
            if b"\"\\$`".contains(&b) {
                escaped.push(b'\\');
            }
            escaped.push(b);
        }
        self.out.push("\"");
        self.out.push(OsString::from_vec(escaped));
        self.out.push("\"");
        self.word.push_str(&text);
        self.at = end + 1;
        Ok(())
    }

    /// Whether the word being read is, or is part of, what the shell runs.
    fn at_program(&self) -> bool {
        !self.redirect
            && !assigns(&self.word)
            && self.words.iter().all(|w| {
                goes_before(&w.0) || may_vanish(w) || LAUNCHERS.contains(&program(&w.0).as_str())
            })
    }

    /// What was typed after the command, as values of their own.
    fn typed_words(&self) -> Result<Vec<OsString>, Text> {
        // Glued to `-` or `+`, it says which flag or command of a shell or
        // an editor it is, as in `vim "+grep %a"`.
        let glued = is_option(&self.word)
            && !bare(&self.word).starts_with("--")
            && (self.runs(&SHELLS) || self.runs(&INTERPRETERS));
        if glued || self.at_program() {
            return Err("macro-as-program".into());
        }
        let words = ex::arguments(&self.context.args)?;
        let mut values: Vec<OsString> = words.into_iter().map(OsString::from).collect();
        values.iter_mut().for_each(not_an_option);
        Ok(values)
    }

    /// The macro at the cursor, which is on its `%`. In single quotes the
    /// caller has closed them.
    fn expand(&mut self) -> Result<(), Text> {
        let (token, used) = read_macro(&self.chars[self.at + 1..], self.context, true)?;
        let values = match token {
            Token::Percent => {
                self.out.push("%");
                self.word.push('%');
                self.at += 2;
                return Ok(());
            }
            Token::Flag(output) => {
                self.output = output;
                self.at += 2;
                return Ok(());
            }
            Token::Args if self.context.args_are_data => self.typed_words()?,
            // Already in its place.
            Token::Args => return Err(Text::new("macro-unknown").with("c", 'a')),
            Token::Files(values) => values,
        };
        if let Some(why) = self.tainted {
            return Err(why.into());
        }
        if self.outer.iter().any(|o| o.code) {
            return Err("macro-as-program".into());
        }
        if self.runs_what_is_printed() {
            return Err("macro-as-program".into());
        }
        if self.runs(&EVALUATORS) {
            return Err("macro-evaluator".into());
        }
        if self.frame() != Frame::Double && self.argument() != Argument::Data {
            return Err("macro-as-program".into());
        }
        // `name[…]=` evaluates what is between the brackets.
        if self.frame() != Frame::Double && self.word.len() > 1 && self.word.ends_with('[') {
            return Err("macro-index".into());
        }
        let quoted = self.frame() == Frame::Double;
        for (i, value) in values.into_iter().enumerate() {
            let name = format!("FERRUXE_{}", self.env.len() + 1);
            if i > 0 {
                self.out.push(if quoted { "\" \"" } else { " " });
                self.end_word();
            }
            // An empty value is an argument, but adds nothing to the word.
            self.quote = true;
            if !value.is_empty() {
                self.word.push('%');
            }
            let reference = if quoted {
                format!("${{{name}}}")
            } else {
                format!("\"${{{name}}}\"")
            };
            self.out.push(reference);
            self.env.push((name, value));
        }
        self.used = true;
        self.at += used + 1;
        Ok(())
    }
}
