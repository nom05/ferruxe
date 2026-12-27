//! Which editor opens the files: one that is Neovim, or any other.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Those that are Neovim without having to say so.
const NVIMS: [&str; 2] = ["nvim", "lvim"];

/// What a shell is told to become.
pub fn exec(program: &OsStr) -> OsString {
    let mut script = OsString::from("exec ");
    script.push(program);
    script.push(" \"$@\"");
    script
}

/// Asks a shell whether a program is installed: only a shell knows which word
/// of an order is its program. What it has built in is not one.
fn is_there(program: &OsStr) -> OsString {
    let mut script = OsString::from("(set -- ");
    script.push(program);
    script.push("; p=$(command -v \"$1\") && [ -f \"$p\" ] && [ -x \"$p\" ]) >/dev/null 2>&1");
    script
}

/// The program of an order, without its options.
pub fn first_word(order: &OsStr) -> &OsStr {
    let words = order.as_bytes().split(u8::is_ascii_whitespace);
    let first = words.into_iter().find(|word| !word.is_empty());
    let word = first.unwrap_or_default();
    let quoted = word.len() > 1 && word[0] == word[word.len() - 1] && b"'\"".contains(&word[0]);
    OsStr::from_bytes(if quoted {
        &word[1..word.len() - 1]
    } else {
        word
    })
}

/// The one that opens the files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    pub order: OsString,
    /// It listens to others, as Neovim does.
    pub is_nvim: bool,
}

/// Those there are to choose from.
#[derive(Debug, Clone)]
pub struct Editors {
    /// The user says that it is Neovim, whatever its name.
    pub nvim: Option<OsString>,
    /// If that one is not installed.
    pub other: OsString,
}

impl Editors {
    /// Blocks: call it from a worker.
    pub fn choose(self) -> Editor {
        if let Some(order) = self.nvim {
            let mut command = Command::new("/bin/sh");
            // An order with a mistake makes the shell complain.
            command
                .arg("-c")
                .arg(is_there(&order))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if command.status().is_ok_and(|status| status.success()) {
                let is_nvim = true;
                return Editor { order, is_nvim };
            }
        }
        let name = Path::new(first_word(&self.other)).file_name();
        Editor {
            is_nvim: name.is_some_and(|name| NVIMS.iter().any(|nvim| name == *nvim)),
            order: self.other,
        }
    }

    /// The same choice, for a shell that becomes the editor.
    pub fn script(&self) -> OsString {
        let other = exec(&self.other);
        let Some(nvim) = &self.nvim else {
            return other;
        };
        let mut script = OsString::from("if ");
        script.push(is_there(nvim));
        script.push("; then ");
        script.push(exec(nvim));
        script.push("; else ");
        script.push(other);
        script.push("; fi");
        script
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x06_the_program_of_an_editor() {
        for (editor, program) in [
            ("nvim", "nvim"),
            ("  /opt/x/nvim -u NONE", "/opt/x/nvim"),
            ("'nvim' -p", "nvim"),
            ("vim -c nvim", "vim"),
            ("", ""),
        ] {
            assert_eq!(first_word(OsStr::new(editor)), program, "{editor}");
        }
    }

    #[test]
    fn x21_which_ones_are_nvim() {
        let choose = |nvim: Option<&str>, other: &str| {
            let nvim = nvim.map(OsString::from);
            let other = other.into();
            let chosen = Editors { nvim, other }.choose();
            (chosen.order.into_string().unwrap(), chosen.is_nvim)
        };
        for (other, is_nvim) in [
            ("nvim", true),
            ("/usr/bin/lvim -x", true),
            ("vim", false),
            ("nvim-qt", false),
            ("env nvim", false),
            ("", false),
        ] {
            assert_eq!(choose(None, other), (other.into(), is_nvim));
            // Not installed, a file that is not a program, a directory and
            // what only the shell has.
            for missing in ["/no/existe", "/etc/passwd", "/usr", "export", "", "'"] {
                assert_eq!(choose(Some(missing), other), (other.into(), is_nvim));
            }
            for there in ["sh", "/bin/sh -x", "'/bin/sh'", "env A=b nvim"] {
                assert_eq!(choose(Some(there), other), (there.into(), true));
            }
        }
    }
}
