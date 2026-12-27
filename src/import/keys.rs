//! Bindings and user commands.

use super::{Kind, Reader};
use crate::i18n::Text;
use crate::input::macros::{self, Context};
use crate::input::{BindingKind, Command, Key, Keymap, ex, keys_to_string, parse_keys};

/// The right side with names of keys in lower case and single spaces.
fn normalized(rhs: &str) -> String {
    let mut out = String::new();
    let mut named = false;
    for c in rhs.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        named = c == '<' || (named && c != '>');
        out.push(if named { c.to_ascii_lowercase() } else { c });
    }
    out
}

/// The command of ferruxe that does what these keys of vifm do.
fn equivalent(rhs: &str) -> Option<Command> {
    use Command as C;
    let rhs = normalized(rhs);
    // Copying a path, with whatever clipboard program.
    if rhs.starts_with(":!echo")
        && ["wl-copy", "xclip", "xsel", "clip"]
            .iter()
            .any(|p| rhs.contains(p))
    {
        if rhs.contains("%c:p") {
            return Some(C::YankPath);
        }
        return rhs.contains("%d").then_some(C::YankDir);
    }
    let line = rhs.strip_suffix("<cr>").unwrap_or(&rhs);
    Some(match line {
        ":shell" => C::Shell,
        ":sort" => C::SortMenu,
        ":view" | ":view<cr>gv" => C::TogglePreview,
        "cw<c-a>" => C::RenameStart,
        "cw<c-u>" => C::RenameEmpty,
        "cw" => C::RenameEnd,
        ":file &<cr>l" => C::OpenBackground,
        ":sync" => C::SyncOther,
        ":sync %c" => C::SyncOtherToCursor,
        ":sync %c<cr><tab>" => C::SyncOtherAndFocus,
        "<c-w>x" => C::SwapPanes,
        ":tabnew" | ":tabnew<cr>:view!" => C::TabNew,
        ":tabprevious" | ":tabprevious<cr>:view!" => C::TabPrevious,
        ":tabnext" | ":tabnext<cr>:view!" => C::TabNext,
        ":q" => C::TabClose,
        "<c-w>5<" => C::SplitLeft,
        "<c-w>5>" => C::SplitRight,
        ":set nomillerview" => C::ViewDual,
        ":set millerview" => C::ViewMiller,
        ":set wrap!" => C::ToggleWrap,
        ":copy" => C::CopyToOther,
        ":move" => C::MoveToOther,
        ":edit" => C::EditFile,
        ":delete" => C::TrashFile,
        ":!less %f" => C::ViewFile,
        ":mkdir<space>" => C::MakeDir,
        ":!$terminal &" | ":!$TERMINAL &" | ":!xterm &" => C::Terminal,
        ":write | edit $MYVIFMRC | restart full" => C::EditConfig,
        _ => return None,
    })
}

/// The factory keys of a command.
fn factory_keys(map: &Keymap, command: Command) -> Option<Vec<Key>> {
    let bound = map
        .iter()
        .filter(|(_, b)| b.kind == BindingKind::Command(command));
    bound.map(|(k, _)| k.to_vec()).min_by_key(Vec::len)
}

/// Whether a command line of ferruxe can be read and run.
fn understood(line: &str, user: &[&str]) -> bool {
    ex::parse(line, user).is_ok()
}

impl Reader<'_> {
    pub(super) fn binding(&mut self, rest: &str, visual: bool) {
        let Some((lhs, rhs)) = rest.split_once([' ', '\t']) else {
            self.missing("import-key-no-action");
            return;
        };
        let rhs = rhs.trim();
        let map = if visual {
            Keymap::factory_visual()
        } else {
            Keymap::factory_normal()
        };
        let Ok(keys) = parse_keys(lhs) else {
            self.missing("import-key-unknown");
            return;
        };
        let lhs = keys_to_string(&keys);
        let emit = |reader: &mut Self, rhs: String| {
            let table = if visual {
                &mut reader.visual
            } else {
                &mut reader.normal
            };
            table.insert(lhs.clone(), rhs);
        };
        if rhs.eq_ignore_ascii_case("<nop>") {
            emit(self, rhs.to_string());
            return;
        }
        // A command of vifm that was a fuzzy finder.
        let finder = self
            .finders
            .iter()
            .any(|name| normalized(rhs).strip_suffix("<cr>") == Some(&format!(":{name}")));
        let command = if finder {
            Some(Command::FuzzyFind)
        } else {
            equivalent(rhs)
        };
        if let Some(command) = command {
            if map.get(&keys).map(|b| &b.kind) == Some(&BindingKind::Command(command)) {
                self.note(Kind::Factory, "import-key-same");
                return;
            }
            // Without a key of its own in this mode, the line is tried as is.
            if let Some(keys) = factory_keys(&map, command) {
                emit(self, keys_to_string(&keys));
                return;
            }
        }
        let normal = normalized(rhs);
        match normal.strip_prefix(':') {
            Some(line) => {
                let line = line.strip_suffix("<cr>").unwrap_or(line);
                let user: Vec<&str> = self.commands.keys().map(String::as_str).collect();
                let typed = parse_keys(line).is_ok_and(|k| k.len() == line.chars().count());
                if typed && understood(line, &user) {
                    emit(self, format!(":{line}"));
                } else {
                    self.missing("import-key-command");
                }
            }
            None => match parse_keys(rhs) {
                Ok(_) => emit(self, rhs.to_string()),
                Err(_) => self.missing("import-key-keys"),
            },
        }
    }

    /// Says how to allow a binding that opens a shell, which ferruxe does
    /// not do unless the user asks for it.
    pub(super) fn opens_a_shell(&mut self, rest: &str) {
        let Some((_, rhs)) = rest.split_once([' ', '\t']) else {
            return;
        };
        let rhs = rhs.trim();
        let opens = |c| matches!(c, Command::Shell | Command::Terminal | Command::TerminalTab);
        let keys = parse_keys(rhs).ok();
        let by_keys = keys.and_then(|k| {
            let map = Keymap::factory_normal();
            map.get(&k).map(|b| b.kind.clone())
        });
        let by_line = normalized(rhs).strip_prefix(':').is_some_and(|line| {
            let line = line.strip_suffix("<cr>").unwrap_or(line);
            ex::parse(line, &[]).is_ok_and(|statements| {
                statements
                    .iter()
                    .any(|s| matches!(s, ex::Statement::Builtin(l) if l.name == "shell"))
            })
        });
        if equivalent(rhs).is_some_and(opens)
            || matches!(by_keys, Some(BindingKind::Command(c)) if opens(c))
            || by_line
        {
            self.note(Kind::Changed, "import-shell-off");
        }
    }

    pub(super) fn user_command(&mut self, rest: &str, bang: bool) {
        let Some((name, definition)) = rest.split_once([' ', '\t']) else {
            self.missing("import-command-empty");
            return;
        };
        let definition = definition.trim();
        if definition.contains("term(") && definition.contains("fzf") {
            self.finders.push(name.to_string());
            self.note(Kind::Factory, "import-command-finder");
            return;
        }
        if let Err(why) = runnable(definition) {
            self.missing(why);
            return;
        }
        if let Some((_, line, text)) = self.commands.remove(name) {
            let reason = if bang {
                "import-command-replaced"
            } else {
                "import-command-twice"
            };
            self.notes.push(super::Note {
                line,
                kind: Kind::Missing,
                text,
                reason: reason.into(),
            });
        }
        let value = (definition.to_string(), self.line, self.text.clone());
        self.commands.insert(name.to_string(), value);
    }
}

/// Whether ferruxe could run the definition of a command as it is.
fn runnable(definition: &str) -> Result<(), Text> {
    let first = definition.split_whitespace().next().unwrap_or_default();
    if definition.starts_with(':') || ex::COMMANDS.iter().any(|(c, ..)| *c == first) {
        return match ex::parse(definition, &[]) {
            Ok(_) => Ok(()),
            Err(e) => Err(Text::new("import-command-wrong").with("why", e)),
        };
    }
    let script = definition.trim_start_matches('!').trim();
    check_macros(script)
}

/// Whether the macros of a shell command are ones that ferruxe expands there.
pub(super) fn check_macros(script: &str) -> Result<(), Text> {
    let context = Context {
        dir: "/d".into(),
        other_dir: "/o".into(),
        current: Some("f".into()),
        selection: vec!["f".into()],
        other_current: Some("g".into()),
        other_selection: vec!["g".into()],
        args: "a".into(),
        args_are_data: false,
    };
    macros::shell(script, &context).map(|_| ())
}
