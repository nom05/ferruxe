//! Opening something at the side of ferruxe. Blocks: it is done in a worker.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use super::{Multiplexer, Program, Spot, open};
use crate::app::ending;
use crate::i18n::Text;
use crate::ops::explain;

/// What a multiplexer says first when it fails, or how it ended.
pub(crate) fn complaint(output: &Output) -> Text {
    let said = [&output.stderr, &output.stdout].map(|out| String::from_utf8_lossy(out));
    let mut lines = said.iter().flat_map(|out| out.lines()).map(str::trim);
    match lines.find(|line| !line.is_empty()) {
        Some(line) => Text::raw(line),
        None => ending(output.status),
    }
}

/// Runs a command of a multiplexer until it ends.
pub(crate) fn ask(words: &[OsString]) -> Result<String, Text> {
    let output = Command::new(&words[0])
        .args(&words[1..])
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| explain(&e))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(complaint(&output))
    }
}

/// The name of a program, for a tab. No multiplexer sees anything else in it.
fn title(program: &OsStr) -> String {
    let name = Path::new(program).file_name().unwrap_or(program);
    let name = name.to_string_lossy();
    let plain = |c: &char| c.is_ascii_alphanumeric() || "._-".contains(*c);
    let name: String = name.chars().filter(plain).take(20).collect();
    let name = name.trim_start_matches('-');
    if name.is_empty() { "ferruxe" } else { name }.into()
}

/// Asks for a pane with a program.
fn launch(one: Multiplexer, spot: Spot, program: &Program, dir: &Path) -> Result<(), Text> {
    let pane = std::env::var_os("TMUX_PANE");
    let path = std::env::var_os("PATH");
    let words = open(one, spot, program, dir, pane.as_deref(), path.as_deref());
    ask(&words).map(drop).map_err(|why| {
        let text = Text::new("beside-failed").with("name", one.name());
        text.with("why", why)
    })
}

/// A shell in a directory.
pub fn shell(one: Multiplexer, spot: Spot, shell: OsString, dir: &Path) -> Result<(), Text> {
    let program = Program {
        name: title(&shell),
        script: None,
        args: vec![shell],
    };
    launch(one, spot, &program, dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x03_the_name_of_a_tab_is_only_a_name() {
        for (program, name) in [
            ("/usr/bin/zsh", "zsh"),
            ("nvim", "nvim"),
            ("/x/#(touch y)", "touchy"),
            ("--session", "session"),
            ("ñ", "ferruxe"),
        ] {
            assert_eq!(title(OsStr::new(program)), name);
        }
    }
}
