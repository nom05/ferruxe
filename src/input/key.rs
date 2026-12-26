use std::fmt;

use crate::i18n::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KeyCode {
    Char(char),
    Enter,
    Esc,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub code: KeyCode,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Key {
    pub const fn new(code: KeyCode) -> Self {
        Self {
            code,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    pub const fn char(c: char) -> Self {
        Self::new(KeyCode::Char(c))
    }

    pub const fn ctrl(c: char) -> Self {
        Self {
            ctrl: true,
            ..Self::char(c)
        }
    }

    /// The character typed, when the key is plain text.
    pub fn plain_char(self) -> Option<char> {
        match self.code {
            KeyCode::Char(c) if !self.ctrl && !self.alt => Some(c),
            _ => None,
        }
    }

    /// One spelling per key: letters carry their shift in the character and
    /// control chords ignore case, as terminals do.
    pub fn normalized(mut self) -> Self {
        if let KeyCode::Char(c) = self.code {
            if self.ctrl {
                self.code = KeyCode::Char(c.to_ascii_lowercase());
            } else if self.shift && c.is_lowercase() {
                let mut upper = c.to_uppercase();
                if let (Some(u), None) = (upper.next(), upper.next()) {
                    self.code = KeyCode::Char(u);
                }
            }
            self.shift = false;
        }
        self
    }
}

impl Key {
    /// Its name for people, as `Alt-c`. `shift` is what that key is called.
    pub fn label(self, shift: &str) -> String {
        let name = match self.code {
            KeyCode::Char(' ') => "Space".into(),
            KeyCode::Char(c) => c.to_string(),
            KeyCode::Up => "↑".into(),
            KeyCode::Down => "↓".into(),
            KeyCode::Left => "←".into(),
            KeyCode::Right => "→".into(),
            KeyCode::F(n) => format!("F{n}"),
            code => format!("{code:?}"),
        };
        let held = [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, shift)];
        let held = held.into_iter().filter(|(on, _)| *on);
        held.map(|(_, name)| format!("{name}-")).collect::<String>() + &name
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.code {
            KeyCode::Char(' ') => "space".to_string(),
            KeyCode::Char('<') => "lt".to_string(),
            KeyCode::Char(c) => {
                if !self.ctrl && !self.alt {
                    return write!(f, "{c}");
                }
                c.to_string()
            }
            KeyCode::Enter => "cr".into(),
            KeyCode::Esc => "esc".into(),
            KeyCode::Tab => "tab".into(),
            KeyCode::Backspace => "bs".into(),
            KeyCode::Delete => "del".into(),
            KeyCode::Up => "up".into(),
            KeyCode::Down => "down".into(),
            KeyCode::Left => "left".into(),
            KeyCode::Right => "right".into(),
            KeyCode::PageUp => "pageup".into(),
            KeyCode::PageDown => "pagedown".into(),
            KeyCode::Home => "home".into(),
            KeyCode::End => "end".into(),
            KeyCode::F(n) => format!("f{n}"),
        };
        f.write_str("<")?;
        for (on, prefix) in [(self.ctrl, "c-"), (self.alt, "a-"), (self.shift, "s-")] {
            if on {
                f.write_str(prefix)?;
            }
        }
        write!(f, "{name}>")
    }
}

pub fn keys_to_string(keys: &[Key]) -> String {
    keys.iter().map(Key::to_string).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyParseError(pub String);

impl From<KeyParseError> for Text {
    fn from(e: KeyParseError) -> Self {
        Self::new("key-unknown").with("text", e.0)
    }
}

/// Reads Vim notation: `,o`, `<c-w>x`, `<a-i>`, `<f3>`, `<space>`.
/// A `<` that does not open a known name stands for itself.
pub fn parse_keys(text: &str) -> Result<Vec<Key>, KeyParseError> {
    let mut keys = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest[1..].find('>').map(|i| i + 1)
            && end > 1
            && !rest[1..end].contains([' ', '<'])
        {
            let name = &rest[1..end];
            keys.push(parse_name(name).ok_or_else(|| KeyParseError(format!("<{name}>")))?);
            rest = &rest[end + 1..];
            continue;
        }
        keys.push(Key::char(c));
        rest = &rest[c.len_utf8()..];
    }
    Ok(keys)
}

fn parse_name(name: &str) -> Option<Key> {
    let mut key = Key::new(KeyCode::Esc);
    let mut rest = name;
    while let Some((prefix, tail)) = rest.split_once('-') {
        if tail.is_empty() {
            break; // `<c-->` is Ctrl and the minus key.
        }
        match prefix.to_ascii_lowercase().as_str() {
            "c" => key.ctrl = true,
            "a" | "m" => key.alt = true,
            "s" => key.shift = true,
            _ => return None,
        }
        rest = tail;
    }
    let mut chars = rest.chars();
    key.code = match (chars.next(), chars.next()) {
        (Some(c), None) if key.ctrl || key.alt || key.shift => KeyCode::Char(c),
        _ => match rest.to_ascii_lowercase().as_str() {
            "cr" | "enter" | "return" => KeyCode::Enter,
            "esc" => KeyCode::Esc,
            "tab" => KeyCode::Tab,
            "space" => KeyCode::Char(' '),
            "lt" => KeyCode::Char('<'),
            "bar" => KeyCode::Char('|'),
            "bs" | "backspace" => KeyCode::Backspace,
            "del" | "delete" => KeyCode::Delete,
            "up" => KeyCode::Up,
            "down" => KeyCode::Down,
            "left" => KeyCode::Left,
            "right" => KeyCode::Right,
            "pageup" => KeyCode::PageUp,
            "pagedown" => KeyCode::PageDown,
            "home" => KeyCode::Home,
            "end" => KeyCode::End,
            other => {
                let n: u8 = other.strip_prefix('f')?.parse().ok()?;
                if !(1..=24).contains(&n) {
                    return None;
                }
                KeyCode::F(n)
            }
        },
    };
    Some(key.normalized())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_round_trips() {
        for text in [
            ",o", "<c-w>x", "<a-i>", "<f12>", "<space>", "g<lt>", "<c-a-x>", "<s-tab>", "ñ",
        ] {
            assert_eq!(keys_to_string(&parse_keys(text).unwrap()), text);
        }
        assert_eq!(parse_keys("<C-U>").unwrap(), vec![Key::ctrl('u')]);
        assert_eq!(parse_keys("<c-->").unwrap(), vec![Key::ctrl('-')]);
        assert_eq!(parse_keys("a<b").unwrap().len(), 3);
        assert!(parse_keys("<nada>").is_err());
    }

    #[test]
    fn shift_is_folded_into_letters() {
        let key = Key {
            shift: true,
            ..Key::char('g')
        };
        assert_eq!(key.normalized(), Key::char('G'));
    }
}
