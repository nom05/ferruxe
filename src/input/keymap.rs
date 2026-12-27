use std::collections::BTreeMap;

use super::action::{CharCommand, Command, Motion, Operator};
use super::key::{Key, KeyCode, KeyParseError, keys_to_string, parse_keys};
use crate::i18n::Text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingKind {
    Command(Command),
    /// Keys to replay with the factory map only.
    Keys(Vec<Key>),
    /// A command line, without its leading colon.
    Ex(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub kind: BindingKind,
    pub description: Text,
}

/// Bindings of one mode, sorted so that the continuations of a prefix are
/// contiguous.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    map: BTreeMap<Vec<Key>, Binding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapError {
    Key(KeyParseError),
    Empty,
    Digit,
}

impl From<KeymapError> for Text {
    fn from(e: KeymapError) -> Self {
        match e {
            KeymapError::Key(e) => e.into(),
            KeymapError::Empty => Self::new("key-empty"),
            KeymapError::Digit => Self::new("key-digit"),
        }
    }
}

impl From<KeyParseError> for KeymapError {
    fn from(e: KeyParseError) -> Self {
        Self::Key(e)
    }
}

impl Keymap {
    pub fn get(&self, keys: &[Key]) -> Option<&Binding> {
        self.map.get(keys)
    }

    /// Bindings strictly longer than `prefix`.
    pub fn continuations<'a>(
        &'a self,
        prefix: &'a [Key],
    ) -> impl Iterator<Item = (&'a [Key], &'a Binding)> + 'a {
        self.map
            .range(prefix.to_vec()..)
            .take_while(move |(k, _)| k.starts_with(prefix))
            .filter(move |(k, _)| k.len() > prefix.len())
            .map(|(k, b)| (k.as_slice(), b))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&[Key], &Binding)> {
        self.map.iter().map(|(k, b)| (k.as_slice(), b))
    }

    /// What to press here for what `keys` do from the factory: the same or, if
    /// they have been changed, others that lead to them. Whether they are the
    /// same is said too: those take a count. `None` if there is no way.
    pub fn leading_to(&self, keys: &str) -> Option<(String, bool)> {
        let wanted = parse_keys(keys).ok()?;
        let factory = Self::factory_normal();
        let mut starts = (1..=wanted.len()).map(|n| &wanted[..n]);
        if starts.all(|start| self.get(start) == factory.get(start)) {
            return Some((keys_to_string(&wanted), true));
        }
        let leads = |b: &Binding| matches!(&b.kind, BindingKind::Keys(k) if *k == wanted);
        let (keys, _) = self.iter().find(|(_, b)| leads(b))?;
        Some((keys_to_string(keys), false))
    }

    /// Adds a user binding. A right side that starts with `:` is a command
    /// line, `<nop>` disables the keys, and anything else is replayed.
    pub fn bind_user(&mut self, lhs: &str, rhs: &str) -> Result<(), KeymapError> {
        let keys = parse_keys(lhs)?;
        match keys.first().and_then(|k| k.plain_char()) {
            Some('1'..='9') => return Err(KeymapError::Digit),
            None if keys.is_empty() => return Err(KeymapError::Empty),
            _ => {}
        }
        if rhs.eq_ignore_ascii_case("<nop>") {
            self.map.remove(&keys);
            return Ok(());
        }
        // A command runs by itself, unless its keys ask for more than that:
        // `:mkdir<space>` leaves the line open to go on typing.
        let command = rhs.strip_prefix(':').map(|ex| {
            match ex
                .len()
                .checked_sub(4)
                .and_then(|at| ex.split_at_checked(at))
            {
                Some((head, tail)) if tail.eq_ignore_ascii_case("<cr>") => head,
                _ => ex,
            }
        });
        let kind = match command {
            Some(ex) if !ex.is_empty() && !has_key_name(ex) => BindingKind::Ex(ex.to_string()),
            _ => BindingKind::Keys(parse_keys(rhs)?),
        };
        self.map.insert(
            keys,
            Binding {
                kind,
                description: Text::raw(rhs),
            },
        );
        Ok(())
    }

    fn add(&mut self, keys: &str, command: Command, description: &'static str) {
        let keys = parse_keys(keys).expect("factory keys are valid");
        debug_assert!(!matches!(
            keys[0].code,
            KeyCode::Char('1'..='9') if !keys[0].ctrl
        ));
        self.map.insert(
            keys,
            Binding {
                kind: BindingKind::Command(command),
                description: Text::new(description),
            },
        );
    }

    fn motions(&mut self) {
        use Command::{Char, Motion as M};
        self.add("j", M(Motion::Down), "key-down");
        self.add("<down>", M(Motion::Down), "key-down");
        self.add("k", M(Motion::Up), "key-up");
        self.add("<up>", M(Motion::Up), "key-up");
        self.add("gg", M(Motion::First), "key-first-n");
        self.add("<home>", M(Motion::First), "key-first");
        self.add("G", M(Motion::Last), "key-last-n");
        self.add("<end>", M(Motion::Last), "key-last");
        self.add("<c-d>", M(Motion::HalfPageDown), "key-half-down");
        self.add("<c-f>", M(Motion::PageDown), "key-page-down");
        self.add("<pagedown>", M(Motion::PageDown), "key-page-down");
        self.add("<c-b>", M(Motion::PageUp), "key-page-up");
        self.add("<pageup>", M(Motion::PageUp), "key-page-up");
        self.add("f", Char(CharCommand::FindForward), "key-find-next");
        self.add("F", Char(CharCommand::FindBackward), "key-find-previous");
        self.add(
            ";",
            M(Motion::RepeatFind { reverse: false }),
            "key-find-again",
        );
        self.add(
            ",",
            M(Motion::RepeatFind { reverse: true }),
            "key-find-reverse",
        );
        self.add(
            "n",
            M(Motion::SearchNext { reverse: false }),
            "key-match-next",
        );
        self.add(
            "N",
            M(Motion::SearchNext { reverse: true }),
            "key-match-previous",
        );
        self.add("'", Char(CharCommand::GoToMark), "key-go-mark");
    }

    pub fn factory_normal() -> Self {
        use Command as C;
        let mut m = Self::default();
        m.motions();
        for (keys, command, description) in [
            ("h", C::Parent, "key-parent"),
            ("<left>", C::Parent, "key-parent"),
            ("l", C::Open, "key-open"),
            ("<right>", C::Open, "key-open"),
            ("<cr>", C::Open, "key-open"),
            ("zt", C::ScrollTop, "key-scroll-top"),
            ("zz", C::ScrollMiddle, "key-scroll-middle"),
            ("zb", C::ScrollBottom, "key-scroll-bottom"),
            ("m", C::Char(CharCommand::SetMark), "key-set-mark"),
            ("<c-o>", C::HistoryBack, "key-back"),
            ("<c-i>", C::HistoryForward, "key-forward"),
            ("d", C::Operator(Operator::Delete), "key-cut"),
            ("y", C::Operator(Operator::Yank), "key-copy"),
            (
                "D",
                C::Operator(Operator::DeleteForever),
                "key-delete-forever",
            ),
            ("p", C::Put, "key-put"),
            ("P", C::PutMove, "key-put-move"),
            ("al", C::LinkAbsolute, "key-link-absolute"),
            ("rl", C::LinkRelative, "key-link-relative"),
            ("v", C::Visual, "key-visual"),
            ("V", C::Visual, "key-visual"),
            ("gv", C::ReselectVisual, "key-visual-again"),
            ("t", C::ToggleMark, "key-toggle-mark"),
            ("u", C::Undo, "key-undo"),
            ("<c-r>", C::Redo, "key-redo"),
            (".", C::Repeat, "key-repeat"),
            ("cw", C::RenameEnd, "key-rename"),
            ("A", C::RenameEnd, "key-rename-end"),
            ("I", C::RenameStart, "key-rename-start"),
            ("cc", C::RenameEmpty, "key-rename-empty"),
            ("cW", C::RenameStem, "key-rename-stem"),
            ("za", C::ToggleHidden, "key-hidden"),
            ("zd", C::DropEntries, "key-drop-entries"),
            ("gf", C::RealDir, "key-real-dir"),
            ("gh", C::Parent, "key-parent-or-out"),
            ("=", C::Filter, "key-filter"),
            ("/", C::FuzzyFind, "key-fuzzy"),
            (":", C::CommandLine, "key-command-line"),
            ("<tab>", C::OtherPane, "key-change-pane"),
            ("<space>", C::OtherPane, "key-change-pane"),
            ("<c-w>h", C::PaneLeft, "key-pane-left"),
            ("<c-w>l", C::PaneRight, "key-pane-right"),
            ("<c-w>w", C::OtherPane, "key-pane-other"),
            ("<c-w>j", C::PaneJobs, "key-pane-jobs"),
            ("<c-w>b", C::WindowFocus, "key-window-focus"),
            ("<c-w>f", C::WindowPlace, "key-window-place"),
            ("<c-w>x", C::SwapPanes, "key-swap-panes"),
            ("<c-w>o", C::OnlyPane, "key-one-pane"),
            ("<c-w>v", C::TwoPanes, "key-two-panes"),
            ("<c-u>", C::SwapPanes, "key-swap-panes"),
            ("-", C::SplitLeft, "key-split-left"),
            ("_", C::SplitRight, "key-split-right"),
            ("T", C::TabNew, "key-tab-new"),
            ("Q", C::TabClose, "key-tab-close"),
            ("H", C::TabPrevious, "key-tab-previous"),
            ("L", C::TabNext, "key-tab-next"),
            ("M", C::ViewDual, "key-view-dual"),
            (",M", C::ViewMiller, "key-view-miller"),
            ("w", C::TogglePreview, "key-preview"),
            ("<a-i>", C::SyncOther, "key-sync-other"),
            ("<a-o>", C::SyncOtherToCursor, "key-sync-cursor"),
            (",o", C::SyncOtherAndFocus, "key-sync-jump"),
            ("yf", C::YankPath, "key-yank-path"),
            ("yd", C::YankDir, "key-yank-dir"),
            ("s", C::Shell, "key-shell"),
            (",t", C::Terminal, "key-terminal"),
            (",T", C::TerminalTab, "key-terminal-tab"),
            ("o", C::EditBeside, "key-edit-beside"),
            ("O", C::EditTab, "key-edit-tab"),
            ("S", C::SortMenu, "key-sort-menu"),
            ("gb", C::OpenBackground, "key-background"),
            ("ga", C::DirSize, "key-dir-size"),
            (",c", C::EditConfig, "key-edit-config"),
            (",w", C::ToggleWrap, "key-wrap"),
            ("<f3>", C::ViewFile, "key-view-file"),
            ("<f4>", C::EditFile, "key-edit-file"),
            ("<f5>", C::CopyToOther, "key-copy-other"),
            ("<f6>", C::MoveToOther, "key-move-other"),
            ("<f7>", C::MakeDir, "key-make-dir"),
            ("<f8>", C::TrashFile, "key-trash"),
            ("ZZ", C::QuitSave, "key-quit-save"),
            ("ZQ", C::QuitDiscard, "key-quit-discard"),
            ("<c-z>", C::Suspend, "key-suspend"),
        ] {
            m.add(keys, command, description);
        }
        m
    }

    pub fn factory_visual() -> Self {
        use Command as C;
        let mut m = Self::default();
        m.motions();
        for (keys, command, description) in [
            ("d", C::Operator(Operator::Delete), "key-cut"),
            ("y", C::Operator(Operator::Yank), "key-copy"),
            (
                "D",
                C::Operator(Operator::DeleteForever),
                "key-delete-forever",
            ),
            ("cw", C::RenameEnd, "key-rename"),
            ("o", C::EditBeside, "key-edit-beside"),
            ("O", C::EditTab, "key-edit-tab"),
            ("v", C::Visual, "key-visual-end"),
            ("V", C::Visual, "key-visual-end"),
            ("t", C::ToggleMark, "key-toggle-mark"),
            (":", C::CommandLine, "key-command-line"),
            ("w", C::TogglePreview, "key-preview"),
            ("zt", C::ScrollTop, "key-scroll-top"),
            ("zz", C::ScrollMiddle, "key-scroll-middle"),
            ("zb", C::ScrollBottom, "key-scroll-bottom"),
            ("zd", C::DropEntries, "key-drop-entries"),
            ("<c-w>l", C::PaneRight, "key-pane-right"),
            ("<c-w>b", C::WindowFocus, "key-window-focus"),
            ("<c-w>f", C::WindowPlace, "key-window-place"),
            ("<c-z>", C::Suspend, "key-suspend"),
        ] {
            m.add(keys, command, description);
        }
        m
    }
}

/// Whether the text names a key, as `<cr>` or `<c-w>`.
fn has_key_name(text: &str) -> bool {
    let typed = text.chars().count();
    parse_keys(text).map_or(true, |keys| keys.len() != typed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_keys_never_start_with_a_count() {
        for map in [Keymap::factory_normal(), Keymap::factory_visual()] {
            for (keys, _) in map.iter() {
                assert!(!matches!(keys[0].plain_char(), Some('1'..='9')));
            }
        }
    }

    #[test]
    fn user_bindings_are_validated() {
        let mut map = Keymap::factory_normal();
        assert_eq!(map.bind_user("5x", "j"), Err(KeymapError::Digit));
        assert_eq!(map.bind_user("", "j"), Err(KeymapError::Empty));
        map.bind_user("s", "<nop>").unwrap();
        assert!(map.get(&parse_keys("s").unwrap()).is_none());
        map.bind_user(",x", ":sync %c<cr>").unwrap();
        assert_eq!(
            map.get(&parse_keys(",x").unwrap()).unwrap().kind,
            BindingKind::Ex("sync %c".into())
        );
    }
}
