//! The macros of the command line. A file name is only ever a name: it never
//! becomes part of the text that a shell reads. Each value travels in an
//! environment variable and the script refers to it, so even where quoting
//! rules are misjudged the worst that can happen is a name split in two.
//! Places where a shell evaluates the value of a variable again are refused.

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

enum Token {
    Files(Vec<OsString>),
    Args,
    Percent,
    Flag(Output),
}

/// Reads the macro after a `%`. Gives what it stands for and how many
/// characters it takes. `quoting` adds `./` to what looks like an option.
fn read_macro(rest: &[char], context: &Context, quoting: bool) -> Result<(Token, usize), String> {
    let Some(&letter) = rest.first() else {
        return Err("un «%» suelto: usa %% para escribirlo".into());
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
        other => return Err(format!("la macro %{other} no existe: %% escribe un «%»")),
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
        for value in &mut values {
            if value.as_bytes().starts_with(b"-") {
                let mut safe = OsString::from("./");
                safe.push(&*value);
                *value = safe;
            }
        }
    }
    Ok((Token::Files(values), used))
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
pub fn words(token: &str, context: &Context) -> Result<Vec<OsString>, String> {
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
            Token::Flag(_) => return Err("%m, %u y %i son para órdenes de shell".into()),
            Token::Files(values) => {
                if at == 0 && used + 1 == chars.len() {
                    return Ok(values);
                }
                match values.as_slice() {
                    [] => {}
                    [value] => out.push(value),
                    _ => return Err("varios ficheros no caben en una sola palabra".into()),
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
pub fn shell(template: &str, context: &Context) -> Result<Expanded, String> {
    let mut env = Vec::new();
    let Scanned {
        script,
        output,
        used,
        fed,
    } = scan(template, context, &mut env)?;
    if used && fed {
        return Err("no se expanden macros si una tubería alimenta a un intérprete".into());
    }
    let evaluates = template
        .split(|c: char| !c.is_alphanumeric() && c != '[' && c != '_')
        .any(|w| matches!(w, "eval" | "let" | "[["));
    if used && (evaluates || template.contains("((")) {
        return Err("no se expanden macros junto a eval, let, [[ o ((: evalúan los nombres".into());
    }
    // The shell deletes these pairs before reading anything, so they can hide
    // a program name or split a `$(` that the scan would miss.
    if used && template.contains("\\\n") {
        return Err("no se expanden macros en una orden con líneas partidas con \\".into());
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
) -> Result<Scanned, String> {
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

/// Whether a command with these words takes what arrives on its standard input
/// as the program to run. A variable may name a shell.
fn reads_its_program(words: &[(String, bool)]) -> bool {
    const BEFORE: [&str; 12] = [
        "{", "!", "if", "then", "else", "do", "while", "exec", "command", "nohup", "env", "time",
    ];
    let mut words = words.iter().map(|(w, _)| w.as_str()).skip_while(|w| {
        BEFORE.contains(w) || w.starts_with('-') || (w.contains('=') && !w.starts_with('$'))
    });
    let Some(program) = words.next() else {
        return false;
    };
    let name = program.rsplit('/').next().unwrap_or(program);
    // Editors take their input as text to edit.
    let shell = name != "script" && SHELLS.contains(&name);
    let interpreter =
        INTERPRETERS.contains(&name) && !name.ends_with("vi") && !name.ends_with("vim");
    let variable = program.starts_with('$')
        && !["$EDITOR", "$VISUAL", "$PAGER"].contains(&program.trim_end_matches('}'));
    if !(shell || interpreter || variable) {
        return false;
    }
    let code: &[char] = if shell { &['c'] } else { &['c', 'e', 'm'] };
    let mut named = false;
    for word in words {
        if word == "-" || (shell && word.starts_with('-') && word.contains('s')) {
            return true;
        }
        if word.starts_with('-') && !word.starts_with("--") && word.contains(code) {
            return false;
        }
        let option = word.starts_with('-') || word.starts_with('+');
        if !option && !named {
            return false;
        }
        named = matches!(word, "-o" | "+o");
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
            // What it leaves in the word is not known here.
            self.word.push('$');
        }
    }

    /// Whether the command being read has one of these programs. A variable
    /// may hold any of them.
    fn runs(&self, names: &[&str]) -> bool {
        self.words.iter().any(|(w, _)| {
            let name = w.rsplit('/').next().unwrap_or(w);
            names.contains(&name) || (names == SHELLS && w.starts_with('$'))
        })
    }

    /// What the argument being read is for the command: whatever has been
    /// written of it, the words before decide.
    fn argument(&self) -> Argument {
        // After the last flag that introduces code, only a quoted word is sure
        // to be there when the shell runs, and so to be that code.
        let introduces = |letters: &[char], attached: bool| {
            let flag = |w: &str| w.starts_with('-') && !w.starts_with("--") && w.contains(letters);
            if flag(&self.word) {
                return true;
            }
            let Some(at) = self.words.iter().rposition(|(w, _)| flag(w)) else {
                return false;
            };
            // `perl -e'…'` carries its code with it.
            if attached && self.words[at].1 {
                return false;
            }
            let sure = |i: usize| {
                let (word, quoted) = &self.words[i];
                let option = word.starts_with('-') || word.starts_with('+');
                let named = matches!(self.words[i - 1].0.as_str(), "-o" | "+o");
                *quoted && !option && !named && word != "$@"
            };
            !(at + 1..self.words.len()).any(sure)
        };
        if self.runs(&SHELLS) && introduces(&['c'], false) {
            Argument::Script
        } else if self.runs(&INTERPRETERS) && introduces(&['c', 'e'], true) {
            Argument::Code
        } else {
            Argument::Data
        }
    }

    fn run(&mut self) -> Result<(), String> {
        while let Some(c) = self.peek(0) {
            if c == '%' {
                self.expand()?;
                continue;
            }
            match (self.frame(), c) {
                (_, '\\') => {
                    if let Some(next) = self.peek(1) {
                        self.word.push(next);
                    }
                    // `\%` is left for the macro to be read.
                    self.keep(if self.peek(1) == Some('%') { 1 } else { 2 });
                }
                (_, '$') => self.dollar(),
                (_, '`') => {
                    self.tainted.get_or_insert("entre ` `: usa $( )");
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
                            return Err("no se expanden macros en un comentario".into());
                        }
                        self.keep(1);
                    }
                }
                (Frame::Plain(_), '<') if self.peek(1) == Some('<') => {
                    self.tainted.get_or_insert("junto a <<");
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
                    self.word.push(c);
                    if self.word == "case" && self.frames.len() > 1 {
                        self.tainted.get_or_insert("junto a case dentro de $( )");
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
                if self.peek(2 + name) != Some('}') {
                    self.tainted.get_or_insert("junto a ${ }");
                }
                self.word.push('$');
                self.keep(2);
            }
            Some('\'') => {
                self.tainted.get_or_insert("junto a $' '");
                self.keep(1);
            }
            Some('[' | '(') => {
                self.tainted.get_or_insert("en una cuenta aritmética");
                self.keep(2);
            }
            _ => {
                self.word.push('$');
                self.keep(1);
            }
        }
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
    fn inner(&mut self, text: &str) -> Result<OsString, String> {
        let inner = scan(text, self.context, self.env)?;
        if inner.output != Output::Show {
            self.output = inner.output;
        }
        self.used |= inner.used;
        self.fed |= inner.fed;
        Ok(inner.script)
    }

    fn single(&mut self) -> Result<(), String> {
        let Some((text, end)) = self.quoted('\'') else {
            return Err("falta cerrar una comilla".into());
        };
        let argument = self.argument();
        if argument == Argument::Code && Self::has_macro(&text) {
            return Err(
                "no se expanden macros dentro de un programa: pásalas como argumento".into(),
            );
        }
        if argument == Argument::Script {
            let script = self.inner(&text)?;
            self.out.push("'");
            self.out.push(script);
            self.out.push("'");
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
                    at += 1;
                }
            }
            self.out.push("'");
        }
        self.word.push_str(&text);
        self.quote = true;
        self.at = end + 1;
        Ok(())
    }

    /// `sh -c "…"`: the outer shell takes one level of escapes before the
    /// inner one reads it.
    fn double_script(&mut self) -> Result<(), String> {
        let argument = self.argument();
        let Some((text, end)) = self.quoted('"') else {
            return Err("falta cerrar una comilla".into());
        };
        if !Self::has_macro(&text) {
            while self.at <= end {
                self.keep(1);
            }
            return Ok(());
        }
        if argument == Argument::Code {
            return Err(
                "no se expanden macros dentro de un programa: pásalas como argumento".into(),
            );
        }
        let mut plain = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' if chars.peek().is_some_and(|n| "\"\\$`".contains(*n)) => {
                    plain.extend(chars.next());
                }
                '$' | '`' => {
                    return Err("con \"…\" y $ no se pueden expandir macros: usa '…'".into());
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

    /// The macro at the cursor, which is on its `%`. In single quotes the
    /// caller has closed them.
    fn expand(&mut self) -> Result<(), String> {
        let (token, used) = read_macro(&self.chars[self.at + 1..], self.context, true)?;
        let values = match token {
            Token::Percent => {
                self.out.push("%");
                self.at += 2;
                return Ok(());
            }
            Token::Flag(output) => {
                self.output = output;
                self.at += 2;
                return Ok(());
            }
            // What the user typed after the command is code of theirs.
            Token::Args => {
                self.out.push(&self.context.args);
                self.at += 2;
                return Ok(());
            }
            Token::Files(values) => values,
        };
        if let Some(why) = self.tainted {
            return Err(format!("no se puede expandir una macro {why}"));
        }
        if self.outer.iter().any(|o| o.code) {
            return Err("una macro no puede formar parte del programa que se ejecuta".into());
        }
        if self.runs(&EVALUATORS) {
            return Err(
                "ese programa vuelve a interpretar sus argumentos: no admite macros".into(),
            );
        }
        if self.frame() != Frame::Double && self.argument() != Argument::Data {
            return Err("una macro no puede formar parte del programa que se ejecuta".into());
        }
        // `name[…]=` evaluates what is between the brackets.
        if self.frame() != Frame::Double && self.word.len() > 1 && self.word.ends_with('[') {
            return Err("no se expanden macros como índice".into());
        }
        let quoted = self.frame() == Frame::Double;
        for (i, value) in values.into_iter().enumerate() {
            let name = format!("FERRUXE_{}", self.env.len() + 1);
            if i > 0 {
                self.out.push(if quoted { "\" \"" } else { " " });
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
        self.word.push('%');
        self.at += used + 1;
        Ok(())
    }
}
