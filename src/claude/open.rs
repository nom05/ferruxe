//! Opening Claude Code at the side: with which options, where, and what it
//! finds there. Blocks: it is done in a worker.

use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use super::mind::Effort;
use crate::i18n::Text;
use crate::ops::explain;

/// What `:claude` was typed with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Only listen.
    Listen,
    Open,
    Course,
}

/// How Claude Code is to be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub start: Start,
    /// Without them, Claude Code decides.
    pub model: Option<String>,
    pub effort: Option<Effort>,
    /// What it shows under its name.
    pub welcome: String,
}

/// How it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    Listening,
    /// In a window of ferruxe. The number tells it from others of before.
    Here(u64),
    /// With what `[claude] open` says.
    Launched,
    /// There is no side yet: ferruxe would have to be in this one.
    Outside(Multiplexer, Start),
}

/// Programs that share a terminal among others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Multiplexer {
    Zellij,
    Tmux,
}

impl Multiplexer {
    /// The first of these is used, if the user does not choose.
    pub const ALL: [(&'static str, Self); 2] = [
        (Self::Zellij.name(), Self::Zellij),
        (Self::Tmux.name(), Self::Tmux),
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Zellij => "zellij",
            Self::Tmux => "tmux",
        }
    }

    /// Those that this program is inside of.
    pub fn around() -> Vec<Self> {
        let is_set = |one: &Self| std::env::var_os(one.variable()).is_some_and(|v| !v.is_empty());
        let all = Self::ALL.map(|(_, one)| one);
        all.into_iter().filter(is_set).collect()
    }

    /// What it leaves in the environment of those inside.
    fn variable(self) -> &'static str {
        match self {
            Self::Zellij => "ZELLIJ",
            Self::Tmux => "TMUX",
        }
    }
}

/// Starts what it is given in the directory that it is given. An error stays
/// on the screen until `Enter`, or it would vanish with its pane.
const INSIDE: &str = "cd -- \"$1\" && shift && { \"$@\"; s=$?; \
                      if [ $s -gt 0 ] && [ $s -lt 128 ]; then read -r _; fi; }";

/// The plugin with the course, as it is in the repository.
const PLUGIN: [(&str, &str); 2] = [
    (
        ".claude-plugin/plugin.json",
        include_str!("../../claude/.claude-plugin/plugin.json"),
    ),
    (
        "skills/cursillo/SKILL.md",
        include_str!("../../claude/skills/cursillo/SKILL.md"),
    ),
];

/// The value of `[claude] open` with the command in the place of `%s`, as
/// words that no shell reads again. `None` if it is not there once, on its
/// own and out of quotes.
pub fn template(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut quote = None;
    let mut found = 0;
    let mut before = ' ';
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        let after = rest.clone().next();
        match (c, quote) {
            ('\\', None | Some('"')) => {
                out.push(c);
                before = rest.next()?;
                out.push(before);
                continue;
            }
            ('\'' | '"', None) => quote = Some(c),
            (_, Some(q)) if c == q => quote = None,
            ('%', _) if after == Some('%') => {
                rest.next();
            }
            ('%', _) if after == Some('s') => {
                rest.next();
                let ends = |c: char| c.is_whitespace() || ";&|()".contains(c);
                if quote.is_some() || !ends(before) || !rest.clone().next().is_none_or(ends) {
                    return None;
                }
                found += 1;
                out.push_str("\"$@\"");
                before = 's';
                continue;
            }
            _ => {}
        }
        out.push(c);
        before = c;
    }
    (found == 1 && quote.is_none()).then_some(out)
}

/// The whole path of a program.
pub fn find_program(name: &str, search: &OsStr) -> Option<PathBuf> {
    let mut places = std::env::split_paths(search).map(|dir| dir.join(name));
    places.find(|path| {
        let runs = |meta: fs::Metadata| meta.is_file() && meta.permissions().mode() & 0o111 != 0;
        path.is_absolute() && fs::metadata(path).is_ok_and(runs)
    })
}

/// The words that start Claude Code with the tools of ferruxe and no others.
pub fn command(
    claude: &Path,
    ferruxe: &Path,
    socket: &Path,
    plugin: &Path,
    wanted: &Wanted,
) -> Result<Vec<OsString>, Text> {
    let text = |path: &Path| {
        let shown = path.to_string_lossy().into_owned();
        let wrong = Text::new("claude-path").with("path", shown);
        path.to_str().map(String::from).ok_or(wrong)
    };
    let servers = json!({ "mcpServers": { "ferruxe": {
        "command": text(ferruxe)?,
        "args": ["mcp", "--socket", text(socket)?],
    } } });
    let servers = servers.to_string();
    // The pages of Claude are built in, and `--strict-mcp-config` leaves them.
    let settings = json!({
        "enableArtifact": false,
        "companyAnnouncements": [wanted.welcome],
    });
    let settings = settings.to_string();
    let mut words: Vec<OsString> = vec![claude.into()];
    if let Some(model) = &wanted.model {
        words.extend(["--model".into(), model.into()]);
    }
    if let Some(effort) = wanted.effort {
        words.extend(["--effort".into(), effort.name().into()]);
    }
    words.extend(
        [
            "--tools",
            "Skill",
            "--allowedTools",
            "mcp__ferruxe__*",
            "--settings",
            &settings,
            "--no-chrome",
            "--strict-mcp-config",
            "--mcp-config",
            &servers,
            // It takes only one: what comes after is what is said first.
            "--plugin-dir",
        ]
        .map(OsString::from),
    );
    words.push(plugin.into());
    if wanted.start == Start::Course {
        words.push("/ferruxe:cursillo".into());
    }
    Ok(words)
}

/// The same, started in a directory from wherever it is.
fn in_dir(dir: &Path, words: Vec<OsString>) -> Vec<OsString> {
    let mut out: Vec<OsString> = ["/bin/sh", "-c", INSIDE, "ferruxe"]
        .map(OsString::from)
        .to_vec();
    out.push(dir.into());
    out.extend(words);
    out
}

fn private(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

/// Whole or not at all, for whoever may be reading it.
pub(super) fn write(path: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    let dir = path.parent().unwrap_or(Path::new("/"));
    private(dir)?;
    let temporary = dir.join(format!(".{}.tmp", std::process::id()));
    let _ = fs::remove_file(&temporary);
    let mut options = OpenOptions::new();
    let mut file = options
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temporary)?;
    let written = file
        .write_all(content)
        .and_then(|()| fs::set_permissions(&temporary, Permissions::from_mode(mode)))
        .and_then(|()| fs::rename(&temporary, path));
    written.inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

fn at(path: &Path, e: &io::Error) -> Text {
    Text::new("error-at")
        .with("path", path.to_string_lossy())
        .with("why", explain(e))
}

/// Leaves everything ready for Claude Code: the directory where it starts, and
/// its words.
fn ready(
    base: &Path,
    wanted: &Wanted,
    claude: &Path,
    socket: &Path,
) -> Result<(PathBuf, Vec<OsString>), Text> {
    // Updated while it was running, it is not there any more.
    let ferruxe = std::env::current_exe().ok().filter(|path| path.exists());
    let ferruxe = ferruxe.ok_or("claude-updated")?;
    let plugin = base.join("plugin");
    for (name, content) in PLUGIN {
        let path = plugin.join(name);
        write(&path, content.as_bytes(), 0o600).map_err(|e| at(&path, &e))?;
    }
    // Never the one of the pane: it may have instructions of somebody else.
    let work = base.join("work");
    private(&work).map_err(|e| at(&work, &e))?;
    let words = command(claude, &ferruxe, socket, &plugin, wanted)?;
    Ok((work, words))
}

/// What the terminals around ferruxe leave in the environment. Claude Code
/// would believe that it talks to them.
fn is_of_a_terminal(name: &OsStr) -> bool {
    let name = name.as_bytes();
    [&b"TMUX"[..], b"TMUX_PANE", b"STY", b"KITTY_WINDOW_ID"].contains(&name)
        || name.starts_with(b"ZELLIJ")
        || name.starts_with(b"TERM_PROGRAM")
}

/// Claude Code for a terminal of ferruxe. No shell reads its words.
pub fn for_window(
    base: &Path,
    wanted: &Wanted,
    claude: &Path,
    socket: &Path,
    true_color: bool,
) -> Result<Command, Text> {
    let (work, words) = ready(base, wanted, claude, socket)?;
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]).current_dir(&work);
    for (name, _) in std::env::vars_os().filter(|(name, _)| is_of_a_terminal(name)) {
        command.env_remove(name);
    }
    if true_color {
        command.env("COLORTERM", "truecolor");
    } else {
        command.env_remove("COLORTERM");
    }
    command
        .env("PWD", &work)
        .env("TERM", "xterm-256color")
        // The whole screen: it keeps what has been said and scrolls it.
        .env("CLAUDE_CODE_NO_FLICKER", "1")
        .env("CLAUDE_CODE_DISABLE_MOUSE", "1");
    Ok(command)
}

/// Leaves everything ready to open Claude Code with `open`, that is the value of
/// `[claude] open` as `template` gives it.
pub fn prepare(
    base: &Path,
    open: &str,
    wanted: &Wanted,
    claude: &Path,
    socket: &Path,
) -> Result<Command, Text> {
    let (work, words) = ready(base, wanted, claude, socket)?;
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", open, "ferruxe"])
        .args(in_dir(&work, words))
        .current_dir(&work)
        .env("PWD", &work)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k17_the_place_of_the_command_must_be_clear() {
        for (text, script) in [
            ("kitty %s", "kitty \"$@\""),
            ("%s", "\"$@\""),
            ("foot -T 'a %% b' %s &", "foot -T 'a % b' \"$@\" &"),
            ("x \\' %s; y", "x \\' \"$@\"; y"),
            ("a \"it's\" %s", "a \"it's\" \"$@\""),
        ] {
            assert_eq!(template(text).as_deref(), Some(script), "{text}");
        }
        for text in [
            "",
            "kitty",
            "kitty '%s'",
            "kitty \"%s\"",
            "sh -c \"x %s\"",
            "kitty --cmd=%s",
            "kitty %sx",
            "%s %s",
            "kitty 'x %s",
            "kitty %%s",
            "kitty \\%s",
            "kitty %s\\",
        ] {
            assert_eq!(template(text), None, "{text}");
        }
    }

    #[test]
    fn the_plugin_is_of_this_version() {
        let manifest: serde_json::Value = serde_json::from_str(PLUGIN[0].1).unwrap();
        assert_eq!(manifest["version"], crate::claude::VERSION);
        assert_eq!(manifest["name"], "ferruxe");
    }
}
