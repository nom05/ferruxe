use super::action::{Action, CharCommand, Command, Motion, Operator, Target};
use super::key::{Key, KeyCode, keys_to_string};
use super::keymap::{BindingKind, Keymap};
use crate::i18n::Text;

/// Counts stop growing here; no list is this long.
const MAX_COUNT: usize = 999_999_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapMode {
    Normal,
    Visual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Action(Action),
    /// Replay these keys before any other input, with the factory map.
    Expand(Vec<Key>),
    /// Run a command line; what the count means is up to the command.
    Ex {
        command: String,
        count: Option<usize>,
    },
    /// The sequence means nothing; what was typed is given for the message.
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaiting {
    Register,
    Char(CharCommand),
}

/// The modal grammar: `["x] [n] operator [n] motion`.
#[derive(Debug, Clone)]
pub struct Parser {
    normal: Keymap,
    visual: Keymap,
    factory_normal: Keymap,
    factory_visual: Keymap,
    mode: MapMode,
    register: Option<char>,
    count: Option<usize>,
    operator: Option<(Operator, Key)>,
    motion_count: Option<usize>,
    keys: Vec<Key>,
    awaiting: Option<Awaiting>,
    typed: Vec<Key>,
    noremap: bool,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new(Keymap::factory_normal(), Keymap::factory_visual())
    }
}

impl Parser {
    pub fn new(normal: Keymap, visual: Keymap) -> Self {
        Self {
            normal,
            visual,
            factory_normal: Keymap::factory_normal(),
            factory_visual: Keymap::factory_visual(),
            mode: MapMode::Normal,
            register: None,
            count: None,
            operator: None,
            motion_count: None,
            keys: Vec::new(),
            awaiting: None,
            typed: Vec::new(),
            noremap: false,
        }
    }

    pub fn set_keymaps(&mut self, normal: Keymap, visual: Keymap) {
        self.reset();
        self.normal = normal;
        self.visual = visual;
    }

    pub fn set_mode(&mut self, mode: MapMode) {
        if self.mode != mode {
            self.mode = mode;
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.register = None;
        self.count = None;
        self.operator = None;
        self.motion_count = None;
        self.keys.clear();
        self.awaiting = None;
        self.typed.clear();
    }

    /// The half-typed command, as Vim's `showcmd`.
    pub fn pending(&self) -> String {
        keys_to_string(&self.typed)
    }

    pub fn is_pending(&self) -> bool {
        !self.typed.is_empty()
    }

    fn map(&self) -> &Keymap {
        match (self.mode, self.noremap) {
            (MapMode::Normal, false) => &self.normal,
            (MapMode::Normal, true) => &self.factory_normal,
            (MapMode::Visual, false) => &self.visual,
            (MapMode::Visual, true) => &self.factory_visual,
        }
    }

    /// Keys as the map sees them: with a pending operator, `yf` is looked up
    /// whole, unless a count came in between.
    fn lookup_keys(&self) -> Option<Vec<Key>> {
        match self.operator {
            None => Some(self.keys.clone()),
            Some(_) if self.motion_count.is_some() => None,
            Some((_, key)) => {
                let mut keys = vec![key];
                keys.extend(&self.keys);
                Some(keys)
            }
        }
    }

    /// True when the keys typed are complete and also a prefix, so the short
    /// meaning must fire after `timeoutlen`.
    pub fn is_ambiguous(&self) -> bool {
        self.awaiting.is_none()
            && !self.keys.is_empty()
            && self.resolve().is_some()
            && self.has_longer()
    }

    /// True when a prefix, operator or character is awaited, but not for a
    /// bare count.
    pub fn wants_hints(&self) -> bool {
        self.awaiting.is_some() || self.operator.is_some() || !self.keys.is_empty()
    }

    /// The command awaiting a character, if any.
    pub fn awaiting_char(&self) -> Option<CharCommand> {
        match self.awaiting {
            Some(Awaiting::Char(c)) => Some(c),
            _ => None,
        }
    }

    /// What can follow, without the commands that are not `offered`.
    pub fn continuations(&self, offered: impl Fn(Command) -> bool) -> Vec<(String, Text)> {
        let mut out = Vec::new();
        match self.awaiting {
            Some(Awaiting::Register) => {
                out.push(("a-z".into(), "hint-register".into()));
                out.push(("A-Z".into(), "hint-register-add".into()));
                return out;
            }
            Some(Awaiting::Char(c)) => {
                let what = match c {
                    CharCommand::FindForward | CharCommand::FindBackward => {
                        ("…", "hint-first-char")
                    }
                    CharCommand::SetMark | CharCommand::GoToMark => ("a-zA-Z", "hint-mark"),
                };
                out.push((what.0.into(), what.1.into()));
                return out;
            }
            None => {}
        }
        if let Some(prefix) = self.lookup_keys() {
            let skip = prefix.len();
            for (keys, binding) in self.map().continuations(&prefix) {
                if matches!(binding.kind, BindingKind::Command(c) if !offered(c)) {
                    continue;
                }
                out.push((keys_to_string(&keys[skip..]), binding.description.clone()));
            }
        }
        if let Some((operator, key)) = self.operator {
            if self.keys.is_empty() {
                out.insert(0, (key.to_string(), operator_lines(operator).into()));
            }
            for (keys, binding) in self.factory_normal.continuations(&self.keys) {
                if let BindingKind::Command(command) = binding.kind
                    && operator_motion(command).is_some()
                {
                    out.push((
                        keys_to_string(&keys[self.keys.len()..]),
                        binding.description.clone(),
                    ));
                }
            }
        }
        out
    }

    /// `noremap` is true for keys that come from a user binding.
    pub fn feed(&mut self, key: Key, noremap: bool) -> Vec<Outcome> {
        let key = key.normalized();
        self.noremap = noremap;
        let mut out = Vec::new();
        self.step(key, &mut out);
        self.noremap = false;
        out
    }

    /// `timeoutlen` elapsed: run the short meaning of an ambiguous sequence.
    pub fn timeout(&mut self) -> Vec<Outcome> {
        let mut out = Vec::new();
        if self.is_ambiguous()
            && let Some(found) = self.resolve()
        {
            self.fire(found, &mut out);
        }
        out
    }

    fn step(&mut self, key: Key, out: &mut Vec<Outcome>) {
        if key.code == KeyCode::Esc || key == Key::ctrl('c') {
            if self.is_pending() {
                self.reset();
            } else {
                out.push(Outcome::Action(Action::Escape));
            }
            return;
        }
        self.typed.push(key);
        if let Some(awaiting) = self.awaiting {
            self.awaited(awaiting, key, out);
            return;
        }
        if self.keys.is_empty() && self.count_digit(key) {
            return;
        }
        if self.keys.is_empty() && self.operator.is_none() && key == Key::char('"') {
            self.awaiting = Some(Awaiting::Register);
            return;
        }
        self.keys.push(key);
        self.advance(out);
    }

    fn count_digit(&mut self, key: Key) -> bool {
        let slot = if self.operator.is_some() {
            &mut self.motion_count
        } else {
            &mut self.count
        };
        let Some(digit) = key.plain_char().and_then(|c| c.to_digit(10)) else {
            return false;
        };
        if digit == 0 && slot.is_none() {
            return false;
        }
        *slot = Some(
            slot.unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(digit as usize)
                .min(MAX_COUNT),
        );
        true
    }

    fn awaited(&mut self, awaiting: Awaiting, key: Key, out: &mut Vec<Outcome>) {
        let c = key.plain_char();
        match (awaiting, c) {
            (Awaiting::Register, Some(c)) if c.is_ascii_alphabetic() => {
                self.register = Some(c);
                self.awaiting = None;
            }
            (Awaiting::Char(CharCommand::FindForward), Some(c)) => {
                self.finish_motion(Motion::Find { c, backward: false }, out);
            }
            (Awaiting::Char(CharCommand::FindBackward), Some(c)) => {
                self.finish_motion(Motion::Find { c, backward: true }, out);
            }
            (Awaiting::Char(CharCommand::GoToMark), Some(c)) if c.is_ascii_alphabetic() => {
                self.finish_motion(Motion::Mark(c), out);
            }
            (Awaiting::Char(CharCommand::SetMark), Some(c)) if c.is_ascii_alphabetic() => {
                self.reset();
                out.push(Outcome::Action(Action::SetMark(c)));
            }
            _ => self.invalid(out),
        }
    }

    fn invalid(&mut self, out: &mut Vec<Outcome>) {
        let typed = self.pending();
        self.reset();
        out.push(Outcome::Invalid(typed));
    }

    /// What the keys typed so far mean on their own.
    fn resolve(&self) -> Option<BindingKind> {
        if let Some(keys) = self.lookup_keys()
            && let Some(binding) = self.map().get(&keys)
        {
            return Some(binding.kind.clone());
        }
        let (operator, key) = self.operator?;
        if self.keys == [key] {
            return Some(BindingKind::Command(Command::Operator(operator)));
        }
        match self.factory_normal.get(&self.keys)?.kind {
            BindingKind::Command(command) => operator_motion(command).map(BindingKind::Command),
            _ => None,
        }
    }

    fn has_longer(&self) -> bool {
        if let Some(keys) = self.lookup_keys()
            && self.map().continuations(&keys).next().is_some()
        {
            return true;
        }
        self.operator.is_some()
            && self
                .factory_normal
                .continuations(&self.keys)
                .any(|(_, b)| match b.kind {
                    BindingKind::Command(command) => operator_motion(command).is_some(),
                    _ => false,
                })
    }

    fn advance(&mut self, out: &mut Vec<Outcome>) {
        let found = self.resolve();
        // An operator never waits: what follows is its motion, and longer
        // bindings such as `yf` are still found from the operator state.
        if self.operator.is_none()
            && self.mode == MapMode::Normal
            && let Some(BindingKind::Command(Command::Operator(operator))) = found
        {
            let key = self.keys[0];
            if self.keys.len() == 1 {
                self.operator = Some((operator, key));
                self.keys.clear();
                return;
            }
        }
        let longer = self.has_longer();
        match found {
            Some(_) if longer => {}
            Some(found) => self.fire(found, out),
            None if longer => {}
            None => self.fall_back(out),
        }
    }

    /// The last key broke the sequence: run its longest complete prefix and
    /// feed the rest again, as Vim does.
    fn fall_back(&mut self, out: &mut Vec<Outcome>) {
        let keys = self.keys.clone();
        for len in (1..keys.len()).rev() {
            self.keys.truncate(len);
            if let Some(found) = self.resolve() {
                self.fire(found, out);
                for key in &keys[len..] {
                    self.step(*key, out);
                }
                return;
            }
        }
        self.keys = keys;
        self.invalid(out);
    }

    fn total_count(&self) -> Option<usize> {
        match (self.count, self.motion_count) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(1).saturating_mul(b.unwrap_or(1)).min(MAX_COUNT)),
        }
    }

    fn finish_motion(&mut self, motion: Motion, out: &mut Vec<Outcome>) {
        let count = self.total_count();
        let action = match self.operator {
            Some((operator, _)) => Action::Operate {
                operator,
                register: self.register,
                target: Target::Motion(motion, count),
            },
            None => Action::Move { motion, count },
        };
        self.reset();
        out.push(Outcome::Action(action));
    }

    fn fire(&mut self, kind: BindingKind, out: &mut Vec<Outcome>) {
        let command = match kind {
            BindingKind::Keys(keys) => {
                // Count and register stay pending for the replayed keys.
                self.keys.clear();
                self.typed.clear();
                self.operator = None;
                if let Some(n) = self.count {
                    self.typed.extend(n.to_string().chars().map(Key::char));
                }
                out.push(Outcome::Expand(keys));
                return;
            }
            BindingKind::Ex(command) => {
                let count = self.total_count();
                self.reset();
                out.push(Outcome::Ex { command, count });
                return;
            }
            BindingKind::Command(command) => command,
        };
        match command {
            Command::Motion(motion) => self.finish_motion(motion, out),
            Command::Char(c) => {
                self.keys.clear();
                self.awaiting = Some(Awaiting::Char(c));
            }
            Command::Operator(operator) => {
                let target = match self.mode {
                    MapMode::Visual => Target::Selection,
                    MapMode::Normal => Target::Lines(self.total_count().unwrap_or(1)),
                };
                let register = self.register;
                self.reset();
                out.push(Outcome::Action(Action::Operate {
                    operator,
                    register,
                    target,
                }));
            }
            command => {
                let (register, count) = (self.register, self.total_count());
                self.reset();
                out.push(Outcome::Action(Action::Run {
                    command,
                    register,
                    count,
                }));
            }
        }
    }
}

/// The commands that an operator accepts as motion. `f` and `F` are not:
/// `yf` belongs to the clipboard.
fn operator_motion(command: Command) -> Option<Command> {
    match command {
        Command::Motion(_) | Command::Char(CharCommand::GoToMark) => Some(command),
        _ => None,
    }
}

fn operator_lines(operator: Operator) -> &'static str {
    match operator {
        Operator::Delete => "hint-cut-n",
        Operator::Yank => "hint-copy-n",
        Operator::DeleteForever => "hint-delete-n",
    }
}

#[cfg(test)]
mod tests {
    use super::super::key::parse_keys;
    use super::*;

    fn run(parser: &mut Parser, text: &str) -> Vec<Outcome> {
        parse_keys(text)
            .unwrap()
            .into_iter()
            .flat_map(|k| parser.feed(k, false))
            .collect()
    }

    fn one(text: &str) -> Action {
        let mut parser = Parser::default();
        let out = run(&mut parser, text);
        assert!(!parser.is_pending(), "{text} left keys pending");
        match out.as_slice() {
            [Outcome::Action(a)] => *a,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn operate(target: Target) -> Action {
        Action::Operate {
            operator: Operator::Delete,
            register: None,
            target,
        }
    }

    #[test]
    fn counts_multiply() {
        let expected = operate(Target::Motion(Motion::Down, Some(6)));
        assert_eq!(one("2d3j"), expected);
        assert_eq!(one("d6j"), expected);
        assert_eq!(one("2d3d"), operate(Target::Lines(6)));
        assert_eq!(one("dd"), operate(Target::Lines(1)));
        assert_eq!(one("dgg"), operate(Target::Motion(Motion::First, None)));
        assert_eq!(one("d'a"), operate(Target::Motion(Motion::Mark('a'), None)));
    }

    #[test]
    fn huge_counts_saturate() {
        let digits = "9".repeat(60);
        assert_eq!(
            one(&format!("{digits}d{digits}j")),
            operate(Target::Motion(Motion::Down, Some(MAX_COUNT)))
        );
    }

    #[test]
    fn zero_is_only_a_digit_inside_a_count() {
        let mut parser = Parser::default();
        assert_eq!(run(&mut parser, "0"), vec![Outcome::Invalid("0".into())]);
        assert_eq!(
            one("10j"),
            Action::Move {
                motion: Motion::Down,
                count: Some(10)
            }
        );
    }

    #[test]
    fn registers_go_before_or_after_the_count() {
        for text in ["\"a3dd", "3\"add"] {
            assert_eq!(
                one(text),
                Action::Operate {
                    operator: Operator::Delete,
                    register: Some('a'),
                    target: Target::Lines(3)
                }
            );
        }
    }

    #[test]
    fn yf_is_not_an_operator_with_a_motion() {
        assert!(matches!(
            one("yf"),
            Action::Run {
                command: Command::YankPath,
                ..
            }
        ));
        let mut parser = Parser::default();
        assert_eq!(run(&mut parser, "df"), vec![Outcome::Invalid("df".into())]);
        assert!(!parser.is_pending());
    }

    #[test]
    fn showcmd_and_escape() {
        let mut parser = Parser::default();
        assert!(run(&mut parser, "\"a2d3").is_empty());
        assert_eq!(parser.pending(), "\"a2d3");
        assert!(run(&mut parser, "<esc>").is_empty());
        assert_eq!(parser.pending(), "");
        assert_eq!(
            run(&mut parser, "<esc>"),
            vec![Outcome::Action(Action::Escape)]
        );
    }

    #[test]
    fn a_complete_prefix_waits_and_then_runs() {
        let mut parser = Parser::default();
        assert!(run(&mut parser, "2,").is_empty());
        assert!(parser.is_ambiguous());
        assert_eq!(
            parser.timeout(),
            vec![Outcome::Action(Action::Move {
                motion: Motion::RepeatFind { reverse: true },
                count: Some(2)
            })]
        );
        // `g` has no meaning of its own: it waits without limit.
        assert!(run(&mut parser, "g").is_empty());
        assert!(!parser.is_ambiguous());
        assert!(parser.timeout().is_empty());
    }

    #[test]
    fn a_broken_sequence_runs_its_prefix_first() {
        let mut parser = Parser::default();
        let out = run(&mut parser, ",j");
        assert_eq!(out.len(), 2);
        assert!(matches!(
            out[1],
            Outcome::Action(Action::Move {
                motion: Motion::Down,
                count: None
            })
        ));
    }

    #[test]
    fn user_keys_expand_without_recursion() {
        let mut normal = Keymap::factory_normal();
        normal.bind_user("j", "k").unwrap();
        normal.bind_user("k", "j").unwrap();
        let mut parser = Parser::new(normal, Keymap::factory_visual());
        assert_eq!(
            run(&mut parser, "3j"),
            vec![Outcome::Expand(vec![Key::char('k')])]
        );
        assert_eq!(
            parser.feed(Key::char('k'), true),
            vec![Outcome::Action(Action::Move {
                motion: Motion::Up,
                count: Some(3)
            })]
        );
    }

    #[test]
    fn hints_come_from_the_real_map() {
        let mut normal = Keymap::factory_normal();
        normal.bind_user("gx", "5j").unwrap();
        let mut parser = Parser::new(normal, Keymap::factory_visual());
        run(&mut parser, "g");
        let hints = parser.continuations(|_| true);
        assert!(hints.contains(&("g".into(), "key-first-n".into())));
        assert!(hints.contains(&("x".into(), Text::raw("5j"))));
        run(&mut parser, "<esc>y");
        let hints = parser.continuations(|_| true);
        for key in ["y", "f", "d", "j", "gg", "'"] {
            assert!(hints.iter().any(|(k, _)| k == key), "{key}");
        }
        assert!(!hints.iter().any(|(k, _)| k == "F"));
        run(&mut parser, "<esc>5");
        assert!(!parser.wants_hints());
    }

    #[test]
    fn visual_operators_act_at_once() {
        let mut parser = Parser::default();
        parser.set_mode(MapMode::Visual);
        assert_eq!(
            run(&mut parser, "d"),
            vec![Outcome::Action(operate(Target::Selection))]
        );
    }
}
