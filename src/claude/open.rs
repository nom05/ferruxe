//! Opening Claude Code at the side: with which options, where, and what it
//! finds there. Blocks: it is done in a worker.

use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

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

/// How it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    Listening,
    Launched,
    /// There is nowhere to open it: this script does it from any terminal.
    Script(PathBuf),
}

/// What decides where it is opened.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// `[claude] open`, ready for the shell.
    pub open: Option<String>,
    pub zellij: bool,
    pub tmux: bool,
    pub terminal: Option<OsString>,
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

/// A word for a shell.
fn quoted(word: &OsStr) -> OsString {
    let mut out = vec![b'\''];
    for &byte in word.as_bytes() {
        if byte == b'\'' {
            out.extend(b"'\\''");
        } else {
            out.push(byte);
        }
    }
    out.push(b'\'');
    OsString::from_vec(out)
}

fn joined(words: &[OsString]) -> OsString {
    let words: Vec<OsString> = words.iter().map(|word| quoted(word)).collect();
    words.join(OsStr::new(" "))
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
    start: Start,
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
    let mut words: Vec<OsString> = vec![claude.into()];
    words.extend(
        [
            "--tools",
            "Skill",
            "--allowedTools",
            "mcp__ferruxe__*",
            // Those are built in, and `--strict-mcp-config` leaves them.
            "--settings",
            r#"{"enableArtifact":false}"#,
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
    if start == Start::Course {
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

impl Scene {
    pub fn from_env(open: Option<String>) -> Self {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        Self {
            open,
            zellij: var("ZELLIJ").is_some(),
            tmux: var("TMUX").is_some(),
            terminal: var("TERMINAL"),
        }
    }

    /// What to run and what to call it, or nothing.
    pub fn launcher(&self, words: &[OsString]) -> Option<(String, Vec<OsString>)> {
        let through = |script: OsString| {
            let shell = ["/bin/sh", "-c"].map(OsString::from);
            let mut out = shell.to_vec();
            out.extend([script, "ferruxe".into()]);
            out
        };
        let (name, mut out) = if let Some(open) = &self.open {
            ("[claude] open".into(), through(open.into()))
        } else if self.zellij {
            let run = "zellij run --direction right --close-on-exit --name Claude --";
            (
                "zellij".into(),
                run.split(' ').map(OsString::from).collect(),
            )
        } else if self.tmux {
            let run = "tmux split-window -h";
            ("tmux".into(), run.split(' ').map(OsString::from).collect())
        } else {
            let terminal = self.terminal.as_ref()?;
            // It may have options, as `,t` admits.
            let mut script = OsString::from("exec ");
            script.push(terminal);
            script.push(" -e \"$@\"");
            (terminal.to_string_lossy().into_owned(), through(script))
        };
        out.extend_from_slice(words);
        Some((name, out))
    }
}

/// Something that is running, and what to call it.
pub struct Launcher {
    pub name: String,
    pub command: Command,
}

fn private(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

/// Whole or not at all, for whoever may be reading it.
fn write(path: &Path, content: &[u8], mode: u32) -> io::Result<()> {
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

/// Where the script of this process goes, if there is one.
pub fn script(base: &Path) -> PathBuf {
    base.join(format!("open-{}.sh", std::process::id()))
}

/// Leaves everything ready to open Claude Code: either what to run, or the
/// script to run by hand.
pub fn prepare(
    base: &Path,
    scene: &Scene,
    claude: &Path,
    socket: &Path,
    start: Start,
) -> Result<Result<Launcher, PathBuf>, Text> {
    let at = |path: &Path, e: &io::Error| {
        Text::new("error-at")
            .with("path", path.to_string_lossy())
            .with("why", explain(e))
    };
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
    let words = command(claude, &ferruxe, socket, &plugin, start)?;
    let words = in_dir(&work, words);
    let Some((name, all)) = scene.launcher(&words) else {
        let mut text = OsString::from("#!/bin/sh\nexec ");
        text.push(joined(&words));
        text.push("\n");
        let path = script(base);
        write(&path, text.as_bytes(), 0o700).map_err(|e| at(&path, &e))?;
        return Ok(Err(path));
    };
    let mut command = Command::new(&all[0]);
    command
        .args(&all[1..])
        .current_dir(&work)
        .env("PWD", &work)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    Ok(Ok(Launcher { name, command }))
}

/// How to run the script, to be typed.
pub fn by_hand(script: &Path) -> OsString {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"/._-".contains(b);
    let mut out = OsString::from("sh ");
    if script.as_os_str().as_bytes().iter().all(plain) {
        out.push(script);
    } else {
        out.push(quoted(script.as_os_str()));
    }
    out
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
    fn k17_where_it_is_opened_follows_an_order() {
        let mut scene = Scene {
            open: template("mi-terminal %s"),
            zellij: true,
            tmux: true,
            terminal: Some("foot --app-id x".into()),
        };
        let words = [OsString::from("a b"), "c'd".into()];
        let run = |scene: &Scene| {
            let (_, all) = scene.launcher(&words)?;
            let all: Vec<String> = all.into_iter().map(|w| w.into_string().unwrap()).collect();
            assert_eq!(all[all.len() - 2..], ["a b", "c'd"]);
            Some(all[..all.len() - 2].join(" "))
        };
        let expected = "/bin/sh -c mi-terminal \"$@\" ferruxe";
        assert_eq!(run(&scene).as_deref(), Some(expected));
        scene.open = None;
        let expected = "zellij run --direction right --close-on-exit --name Claude --";
        assert_eq!(run(&scene).as_deref(), Some(expected));
        scene.zellij = false;
        assert_eq!(run(&scene).as_deref(), Some("tmux split-window -h"));
        scene.tmux = false;
        let expected = "/bin/sh -c exec foot --app-id x -e \"$@\" ferruxe";
        assert_eq!(run(&scene).as_deref(), Some(expected));
        scene.terminal = None;
        assert_eq!(run(&scene), None);
    }

    #[test]
    fn k17_words_survive_a_shell() {
        let words = ["", "a b", "it's", "$HOME `x` \\ \"", "-n", "ñ\n*"].map(OsString::from);
        let mut script = OsString::from("printf '%s|' ");
        script.push(joined(&words));
        let out = Command::new("/bin/sh").arg("-c").arg(script).output();
        let out = String::from_utf8(out.unwrap().stdout).unwrap();
        assert_eq!(out, "|a b|it's|$HOME `x` \\ \"|-n|ñ\n*|");
        assert_eq!(by_hand(Path::new("/a/b-1.sh")), "sh /a/b-1.sh");
        assert_eq!(by_hand(Path::new("/a b")), "sh '/a b'");
    }

    #[test]
    fn the_plugin_is_of_this_version() {
        let manifest: serde_json::Value = serde_json::from_str(PLUGIN[0].1).unwrap();
        assert_eq!(manifest["version"], crate::claude::VERSION);
        assert_eq!(manifest["name"], "ferruxe");
    }
}
