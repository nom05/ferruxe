use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use crate::i18n::Text;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub dirs: Vec<OsString>,
    pub config: Option<PathBuf>,
    pub cwd_file: Option<PathBuf>,
    pub choose_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Import {
    /// The vifmrc; the usual one when not given.
    pub source: Option<PathBuf>,
    pub write: bool,
    pub config: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Run(Options),
    Import(Import),
    Help,
    Version,
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Invocation, Text> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    let mut only_dirs = false;
    let mut write = false;
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        if only_dirs || !text.starts_with('-') || text == "-" {
            options.dirs.push(arg);
            continue;
        }
        let (name, inline) = match text.split_once('=') {
            // The value is only taken from here when it is valid UTF-8.
            Some((name, value)) if arg.to_str().is_some() => (name, Some(value)),
            _ => (text.as_str(), None),
        };
        let slot = match name {
            "--" => {
                only_dirs = true;
                continue;
            }
            "-h" | "--help" => return Ok(Invocation::Help),
            "-V" | "--version" => return Ok(Invocation::Version),
            "--write" => {
                write = true;
                continue;
            }
            "--config" => &mut options.config,
            "--cwd-file" => &mut options.cwd_file,
            "--choose-file" => &mut options.choose_file,
            _ => return Err(Text::new("cli-unknown").with("text", text.as_str())),
        };
        let value = match inline {
            Some(value) => OsString::from(value),
            None => args
                .next()
                .ok_or_else(|| Text::new("cli-needs-file").with("name", name))?,
        };
        *slot = Some(PathBuf::from(value));
    }
    if options.dirs.first().is_some_and(|d| d == "import-vifmrc") {
        if options.dirs.len() > 2 {
            return Err("cli-import-one".into());
        }
        if options.cwd_file.is_some() || options.choose_file.is_some() {
            return Err("cli-import-options".into());
        }
        return Ok(Invocation::Import(Import {
            source: options.dirs.get(1).map(PathBuf::from),
            write,
            config: options.config,
        }));
    }
    if write {
        return Err("cli-write".into());
    }
    if options.dirs.len() > 2 {
        return Err("cli-two-dirs".into());
    }
    Ok(Invocation::Run(options))
}

/// An absolute path without `.` or `..`, solved on the text as `cd` does, so
/// that links keep their path.
pub fn absolute(path: &Path, cwd: &Path) -> PathBuf {
    let mut out = PathBuf::from("/");
    for part in cwd.join(path).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Invocation, Text> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn options_and_directories() {
        let Ok(Invocation::Run(o)) = run(&["a", "--config=c", "--cwd-file", "w", "--", "-b"])
        else {
            panic!();
        };
        assert_eq!(o.dirs, ["a", "-b"]);
        assert_eq!(o.config, Some("c".into()));
        assert_eq!(o.cwd_file, Some("w".into()));
        assert_eq!(run(&["--version"]), Ok(Invocation::Version));
        assert!(run(&["--nada"]).is_err());
        assert!(run(&["--config"]).is_err());
        assert!(run(&["a", "b", "c"]).is_err());
    }

    #[test]
    fn paths_are_solved_as_text() {
        let cwd = Path::new("/a/b");
        assert_eq!(absolute(Path::new("../c/./d"), cwd), Path::new("/a/c/d"));
        assert_eq!(absolute(Path::new("/x/"), cwd), Path::new("/x"));
        assert_eq!(absolute(Path::new("../../.."), cwd), Path::new("/"));
    }
}
