//! Programs that share a terminal among others: which one ferruxe is in, and
//! the words that ask it for something. The panes are of the multiplexer, and
//! so is moving among them: ferruxe only asks for new ones.

pub mod side;
pub mod travel;

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::i18n::Text;
use crate::open::find_program;

/// GNU screen is not one of them: in it, everything is as if there were none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Multiplexer {
    Tuios,
    Zellij,
    Tmux,
}

/// Where something new goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// To the right, with half of the room.
    Beside,
    /// In a tab of the multiplexer, whatever it calls them.
    Tab,
}

/// What an environment says at once.
#[derive(Debug, PartialEq, Eq)]
enum Glance {
    Known(Option<Multiplexer>),
    /// Only tmux knows which terminal this pane of it has.
    AskTmux(OsString),
}

impl Multiplexer {
    /// The first of these that is installed is used, if the user does not
    /// choose.
    pub const ALL: [Self; 3] = [Self::Tuios, Self::Zellij, Self::Tmux];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Tuios => "tuios",
            Self::Zellij => "zellij",
            Self::Tmux => "tmux",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == name)
    }

    /// The variable where a pane finds its own name.
    pub const fn pane_variable(self) -> &'static str {
        match self {
            Self::Tuios => "TUIOS_PANE_ID",
            Self::Zellij => "ZELLIJ_PANE_ID",
            Self::Tmux => "TMUX_PANE",
        }
    }
}

/// One may be inside of another, that leaves its variables too. The inner one
/// is the one that has the terminal of ferruxe.
fn glance(env: impl Fn(&str) -> Option<OsString>, tty: Option<&OsStr>) -> Glance {
    let env = |name| env(name).filter(|value| !value.is_empty());
    if tty.is_some() && env("TUIOS_PANE_TTY").as_deref() == tty {
        return Glance::Known(Some(Multiplexer::Tuios));
    }
    match env("TMUX_PANE").filter(|_| tty.is_some() && env("TMUX").is_some()) {
        Some(pane) => Glance::AskTmux(pane),
        None => Glance::Known(env("ZELLIJ").map(|_| Multiplexer::Zellij)),
    }
}

/// The terminal of ferruxe.
fn terminal() -> Option<OsString> {
    let input = crate::term::input().ok()?;
    let name = rustix::termios::ttyname(&input, Vec::new()).ok()?;
    Some(OsString::from_vec(name.into_bytes()))
}

fn has_terminal(pane: &OsStr, tty: Option<&OsStr>) -> bool {
    let output = Command::new("tmux")
        .args(["display-message", "-p", "-t"])
        .arg(pane)
        .arg("#{pane_tty}")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    output.is_ok_and(|o| tty.is_some_and(|tty| o.stdout.trim_ascii_end() == tty.as_bytes()))
}

/// Which one ferruxe is in. It is looked at when it is first needed, and it
/// does not change.
#[derive(Debug, Default)]
pub struct Around(OnceLock<Option<Multiplexer>>);

impl Around {
    /// If it can be known without asking anybody.
    pub fn at_once(&self) -> Option<Option<Multiplexer>> {
        if let Some(known) = self.0.get() {
            return Some(*known);
        }
        match glance(|name| std::env::var_os(name), terminal().as_deref()) {
            Glance::Known(one) => Some(*self.0.get_or_init(|| one)),
            Glance::AskTmux(_) => None,
        }
    }

    /// Blocks: call it from a worker.
    pub fn find(&self) -> Option<Multiplexer> {
        *self.0.get_or_init(|| {
            let tty = terminal();
            let env = |name: &str| std::env::var_os(name);
            match glance(env, tty.as_deref()) {
                Glance::Known(one) => one,
                Glance::AskTmux(pane) if has_terminal(&pane, tty.as_deref()) => {
                    Some(Multiplexer::Tmux)
                }
                // Those variables come from one that is further out.
                Glance::AskTmux(_) => match glance(|n| env(n).filter(|_| n != "TMUX"), None) {
                    Glance::Known(one) => one,
                    Glance::AskTmux(_) => None,
                },
            }
        })
    }
}

/// Which one to go on in: this, or the first that is installed.
pub fn choose(
    wanted: Option<Multiplexer>,
    around: Option<Multiplexer>,
    search: &OsStr,
) -> Result<Multiplexer, Text> {
    if let Some(one) = around {
        return Err(Text::new("multiplexer-inside").with("name", one.name()));
    }
    let is_there = |one: &Multiplexer| find_program(one.name(), search).is_some();
    match wanted {
        Some(one) if is_there(&one) => Ok(one),
        Some(one) => Err(Text::new("multiplexer-missing").with("name", one.name())),
        None => {
            let first = Multiplexer::ALL.into_iter().find(is_there);
            first.ok_or_else(|| "multiplexer-none".into())
        }
    }
}

/// Whether what is under way is lost with the connection, and there is where
/// to go. `ssh` is what `$SSH_CONNECTION` says.
pub fn is_fragile(
    ssh: Option<&OsStr>,
    around: impl FnOnce() -> Option<Multiplexer>,
    search: &OsStr,
) -> bool {
    ssh.is_some_and(|ssh| !ssh.is_empty()) && choose(None, around(), search).is_ok()
}

fn words(text: &str) -> Vec<OsString> {
    text.split(' ').map(OsString::from).collect()
}

/// A word for tmux: at the end of one, `;` separates commands.
pub(crate) fn for_tmux(word: &OsStr) -> OsString {
    match word.as_bytes().strip_suffix(b";") {
        Some(start) => OsString::from_vec([start, b"\\;"].concat()),
        None => word.to_os_string(),
    }
}

/// What a new pane is to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// For a tab. It is ours, or the name of a program.
    pub name: String,
    /// What a shell does with `args`, that are only words for it. Without this,
    /// they are the program.
    pub script: Option<OsString>,
    pub args: Vec<OsString>,
}

/// Undoes `encoded`. The `x` keeps the newlines at the end.
const DECODE: &str = "for w do w=$(printf '%bx' \"$w\"); set -- \"$@\" \"${w%x}\"; shift; done; cd -- \"$1\"; shift; ";

/// As `%b` of `printf` reads it, in ASCII.
fn encoded(word: &OsStr) -> OsString {
    let mut out = String::new();
    for &byte in word.as_bytes() {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b' '..=b'~' => out.push(char::from(byte)),
            _ => out.push_str(&format!("\\0{byte:03o}")),
        }
    }
    out.into()
}

impl Program {
    /// Its words, and the directory to ask for. The `PATH` is that of ferruxe:
    /// the multiplexer may have started another day.
    fn words(
        &self,
        one: Multiplexer,
        dir: &Path,
        path: Option<&OsStr>,
    ) -> (Vec<OsString>, OsString) {
        let mut out: Vec<OsString> = Vec::new();
        let is_text = |word: &OsStr| word.to_str().is_some();
        if let Some(path) = path.filter(|path| one == Multiplexer::Tmux || is_text(path)) {
            let mut set = OsString::from("PATH=");
            set.push(path);
            out.extend(["/usr/bin/env".into(), set]);
        }
        let goes_as_it_is = match one {
            // It carries out what a `#( )` in the directory says.
            Multiplexer::Tmux => !dir.as_os_str().as_bytes().contains(&b'#'),
            // They only take text.
            Multiplexer::Tuios | Multiplexer::Zellij => {
                is_text(dir.as_os_str()) && self.args.iter().all(|word| is_text(word))
            }
        };
        let sh = |script: OsString| ["/bin/sh".into(), "-c".into(), script, "ferruxe".into()];
        if goes_as_it_is {
            out.extend(self.script.clone().map(sh).into_iter().flatten());
            out.extend(self.args.iter().cloned());
            return (out, dir.into());
        }
        let mut script = OsString::from(DECODE);
        script.push(self.script.as_deref().unwrap_or(OsStr::new("exec \"$@\"")));
        out.extend(sh(script));
        out.push(encoded(dir.as_os_str()));
        out.extend(self.args.iter().map(|word| encoded(word)));
        (out, "/".into())
    }
}

/// The words that open a pane. `pane` is the one of ferruxe, for tmux.
pub fn open(
    one: Multiplexer,
    spot: Spot,
    program: &Program,
    dir: &Path,
    pane: Option<&OsStr>,
    path: Option<&OsStr>,
) -> Vec<OsString> {
    let name = &program.name;
    let (run, dir) = program.words(one, dir, path);
    let mut out = match (one, spot) {
        (Multiplexer::Tuios, Spot::Beside) => words("tuios split-window right"),
        (Multiplexer::Tuios, Spot::Tab) => {
            words(&format!("tuios new-window {name} --workspace new"))
        }
        (Multiplexer::Zellij, Spot::Beside) => {
            words("zellij run --direction right --close-on-exit")
        }
        (Multiplexer::Zellij, Spot::Tab) => words(&format!(
            "zellij action new-tab --name {name} --close-on-exit"
        )),
        (Multiplexer::Tmux, Spot::Beside) => {
            let mut out = words("tmux split-window -h");
            out.extend(pane.into_iter().flat_map(|pane| ["-t".into(), pane.into()]));
            out
        }
        (Multiplexer::Tmux, Spot::Tab) => words(&format!("tmux new-window -n {name}")),
    };
    if one == Multiplexer::Tmux {
        out.extend(["-c".into(), dir]);
        // A word alone would be read by a shell.
        let env = (run.len() == 1).then(|| OsString::from("/usr/bin/env"));
        out.extend(env.iter().chain(&run).map(|word| for_tmux(word)));
    } else {
        out.extend(["--cwd".into(), dir, "--".into()]);
        out.extend(run);
    }
    out
}

/// The commands that give the focus to a pane, one after another.
pub fn focus(one: Multiplexer, pane: &OsStr) -> Vec<Vec<OsString>> {
    let start = match one {
        Multiplexer::Tuios => vec!["tuios focus-window"],
        Multiplexer::Zellij => vec!["zellij action focus-pane-id"],
        Multiplexer::Tmux => vec!["tmux select-window -t", "tmux select-pane -t"],
    };
    let with = |start| {
        let mut out = words(start);
        out.push(pane.into());
        out
    };
    start.into_iter().map(with).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(words: &[OsString]) -> Vec<&str> {
        words.iter().map(|w| w.to_str().unwrap()).collect()
    }

    fn editor(args: &[&[u8]]) -> Program {
        Program {
            name: "nvim".into(),
            script: Some("exec nvim \"$@\"".into()),
            args: args.iter().map(|a| OsStr::from_bytes(a).into()).collect(),
        }
    }

    fn opened(one: Multiplexer, spot: Spot, program: &Program, dir: &str) -> Vec<OsString> {
        let (pane, path) = (Some(OsStr::new("%7")), Some(OsStr::new("/p:/q r")));
        open(one, spot, program, Path::new(dir), pane, path)
    }

    #[test]
    fn x07_the_inner_one_has_the_terminal() {
        let look = |vars: &[(&str, &str)], tty: Option<&str>| {
            let env = |name: &str| {
                let found = vars.iter().find(|(n, _)| *n == name);
                found.map(|(_, value)| OsString::from(value))
            };
            glance(env, tty.map(OsStr::new))
        };
        let tuios = ("TUIOS_PANE_TTY", "/dev/pts/3");
        let tmux = [("TMUX", "/tmp/x,1,0"), ("TMUX_PANE", "%4")];
        let zellij = ("ZELLIJ", "0");
        let known = |one| Glance::Known(one);
        let ask = || Glance::AskTmux("%4".into());
        assert_eq!(look(&[], Some("/dev/pts/3")), known(None));
        assert_eq!(look(&[("STY", "1.x")], Some("/dev/pts/3")), known(None));
        assert_eq!(
            look(&[tuios], Some("/dev/pts/3")),
            known(Some(Multiplexer::Tuios))
        );
        // Its terminal is that of whatever is inside of it.
        assert_eq!(look(&[tuios], Some("/dev/pts/9")), known(None));
        assert_eq!(look(&[tuios], None), known(None));
        assert_eq!(look(&[tuios, tmux[0], tmux[1]], Some("/dev/pts/9")), ask());
        assert_eq!(
            look(&[tuios, tmux[0], tmux[1]], Some("/dev/pts/3")),
            known(Some(Multiplexer::Tuios))
        );
        assert_eq!(look(&[zellij, tmux[0], tmux[1]], Some("/dev/pts/3")), ask());
        assert_eq!(
            look(&[zellij, tuios], Some("/dev/pts/9")),
            known(Some(Multiplexer::Zellij))
        );
        assert_eq!(look(&[("ZELLIJ", "")], Some("/dev/pts/9")), known(None));
    }

    #[test]
    fn x19_it_is_fragile_only_if_there_is_a_way_out() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (none, some) = (dir.path().join("none"), dir.path().join("some"));
        std::fs::create_dir(&some).unwrap();
        let tmux = some.join("tmux");
        std::fs::write(&tmux, "").unwrap();
        std::fs::set_permissions(&tmux, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ssh = Some(OsStr::new("10.0.0.1 1 10.0.0.2 22"));
        let fragile = |ssh, around, search: &Path| is_fragile(ssh, || around, search.as_os_str());
        assert!(fragile(ssh, None, &some));
        assert!(!fragile(None, None, &some));
        assert!(!fragile(Some(OsStr::new("")), None, &some));
        assert!(!fragile(ssh, Some(Multiplexer::Zellij), &some));
        assert!(!fragile(ssh, None, &none));
        // Without a connection, nobody is asked.
        is_fragile(None, || panic!(), some.as_os_str());
    }

    #[test]
    fn x03_what_each_one_is_asked_for() {
        let program = editor(&[b"/d/a"]);
        let run = [
            "/usr/bin/env",
            "PATH=/p:/q r",
            "/bin/sh",
            "-c",
            "exec nvim \"$@\"",
            "ferruxe",
            "/d/a",
        ];
        for (one, spot, start) in [
            (
                Multiplexer::Tuios,
                Spot::Beside,
                "tuios split-window right --cwd /d --",
            ),
            (
                Multiplexer::Tuios,
                Spot::Tab,
                "tuios new-window nvim --workspace new --cwd /d --",
            ),
            (
                Multiplexer::Zellij,
                Spot::Beside,
                "zellij run --direction right --close-on-exit --cwd /d --",
            ),
            (
                Multiplexer::Zellij,
                Spot::Tab,
                "zellij action new-tab --name nvim --close-on-exit --cwd /d --",
            ),
            (
                Multiplexer::Tmux,
                Spot::Beside,
                "tmux split-window -h -t %7 -c /d",
            ),
            (
                Multiplexer::Tmux,
                Spot::Tab,
                "tmux new-window -n nvim -c /d",
            ),
        ] {
            let mut wanted: Vec<&str> = start.split(' ').collect();
            wanted.extend(run);
            assert_eq!(text(&opened(one, spot, &program, "/d")), wanted);
        }
        let said = |one| {
            focus(one, OsStr::new("7"))
                .iter()
                .map(|w| text(w).join(" "))
                .collect::<Vec<_>>()
        };
        assert_eq!(said(Multiplexer::Tuios), ["tuios focus-window 7"]);
        assert_eq!(said(Multiplexer::Zellij), ["zellij action focus-pane-id 7"]);
        assert_eq!(
            said(Multiplexer::Tmux),
            ["tmux select-window -t 7", "tmux select-pane -t 7"]
        );
    }

    #[test]
    fn x03_tmux_never_gets_a_word_alone() {
        let shell = Program {
            name: "zsh".into(),
            script: None,
            args: vec!["/bin/zsh".into()],
        };
        let words = open(
            Multiplexer::Tmux,
            Spot::Beside,
            &shell,
            Path::new("/d"),
            None,
            None,
        );
        assert_eq!(text(&words)[3..], ["-c", "/d", "/usr/bin/env", "/bin/zsh"]);
    }

    /// The shell gets back what was encoded, byte by byte.
    #[test]
    fn x02_names_come_out_of_the_shell_as_they_were() {
        let dir = tempfile::tempdir().unwrap();
        let names: [&[u8]; 12] = [
            b"a b",
            b"it's \"q\"",
            b"$x `y` %c",
            b"-rf",
            b"fin;",
            b"a\\0101;",
            b"b\xff\xfe",
            b"new\n\n",
            b"#{x}",
            "ñ".as_bytes(),
            b"",
            b"\xe2",
        ];
        for (one, name) in [
            (Multiplexer::Tuios, &b"d\xff"[..]),
            (Multiplexer::Tmux, b"#(x) d"),
        ] {
            let place = dir.path().join(OsStr::from_bytes(name));
            std::fs::create_dir(&place).unwrap();
            let program = Program {
                name: "x".into(),
                script: Some("printf '%s\\0' \"$PWD\" \"$@\"".into()),
                args: names.iter().map(|n| OsStr::from_bytes(n).into()).collect(),
            };
            let (words, cwd) = program.words(one, &place, None);
            assert_eq!(cwd, "/");
            for word in &words {
                assert!(word.to_str().is_some_and(|w| !w.contains('\n')), "{word:?}");
            }
            let mut wanted = place.as_os_str().as_bytes().to_vec();
            wanted.push(0);
            wanted.extend(names.iter().flat_map(|n| [n, &b"\0"[..]].concat()));
            for lang in ["C", "C.UTF-8"] {
                let out = Command::new(&words[0])
                    .args(&words[1..])
                    .env("LC_ALL", lang)
                    .output()
                    .unwrap();
                assert_eq!(out.stdout, wanted, "{one:?} {lang}");
            }
        }
    }

    #[test]
    fn x02_the_end_of_a_word_does_not_end_the_command_of_tmux() {
        let program = editor(&[b"/d/x;", b"/d/\xff"]);
        let words = opened(Multiplexer::Tmux, Spot::Beside, &program, "/d");
        let end: Vec<_> = words[words.len() - 2..]
            .iter()
            .map(|w| w.as_bytes())
            .collect();
        assert_eq!(end, [&b"/d/x\\;"[..], b"/d/\xff"]);
    }
}
