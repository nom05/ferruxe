//! Keys as the terminal gives them: what they are for ferruxe, and the bytes
//! that a program in a terminal expects for them.

use crossterm::event::{KeyCode as TermCode, KeyEvent, KeyModifiers};

use super::key::{Key, KeyCode};

const CLOSES_PASTE: &str = "\x1b[201~";

/// `None` for the ones that ferruxe does not know.
pub fn key(event: &KeyEvent) -> Option<Key> {
    let code = match event.code {
        TermCode::Char(c) => KeyCode::Char(c),
        TermCode::Enter => KeyCode::Enter,
        TermCode::Esc => KeyCode::Esc,
        TermCode::Tab | TermCode::BackTab => KeyCode::Tab,
        TermCode::Backspace => KeyCode::Backspace,
        TermCode::Delete => KeyCode::Delete,
        TermCode::Up => KeyCode::Up,
        TermCode::Down => KeyCode::Down,
        TermCode::Left => KeyCode::Left,
        TermCode::Right => KeyCode::Right,
        TermCode::PageUp => KeyCode::PageUp,
        TermCode::PageDown => KeyCode::PageDown,
        TermCode::Home => KeyCode::Home,
        TermCode::End => KeyCode::End,
        TermCode::F(n) => KeyCode::F(n),
        _ => return None,
    };
    let has = |m| event.modifiers.contains(m);
    Some(
        Key {
            code,
            ctrl: has(KeyModifiers::CONTROL),
            alt: has(KeyModifiers::ALT),
            shift: has(KeyModifiers::SHIFT) || event.code == TermCode::BackTab,
        }
        .normalized(),
    )
}

/// The event that such a key comes from.
pub fn event(key: Key) -> KeyEvent {
    let code = match key.code {
        KeyCode::Char(c) => TermCode::Char(c),
        KeyCode::Enter => TermCode::Enter,
        KeyCode::Esc => TermCode::Esc,
        KeyCode::Tab if key.shift => TermCode::BackTab,
        KeyCode::Tab => TermCode::Tab,
        KeyCode::Backspace => TermCode::Backspace,
        KeyCode::Delete => TermCode::Delete,
        KeyCode::Up => TermCode::Up,
        KeyCode::Down => TermCode::Down,
        KeyCode::Left => TermCode::Left,
        KeyCode::Right => TermCode::Right,
        KeyCode::PageUp => TermCode::PageUp,
        KeyCode::PageDown => TermCode::PageDown,
        KeyCode::Home => TermCode::Home,
        KeyCode::End => TermCode::End,
        KeyCode::F(n) => TermCode::F(n),
    };
    let mut modifiers = KeyModifiers::NONE;
    modifiers.set(KeyModifiers::CONTROL, key.ctrl);
    modifiers.set(KeyModifiers::ALT, key.alt);
    modifiers.set(KeyModifiers::SHIFT, key.shift);
    KeyEvent::new(code, modifiers)
}

/// As xterm writes them. `application` is the mode of the arrows that the
/// program has asked for. Nothing for a key that has no bytes.
pub fn bytes(event: &KeyEvent, application: bool) -> Vec<u8> {
    let has = |m| event.modifiers.contains(m);
    // They belong to the desktop.
    if has(KeyModifiers::SUPER) || has(KeyModifiers::HYPER) {
        return Vec::new();
    }
    let (shift, alt, ctrl) = (
        has(KeyModifiers::SHIFT),
        has(KeyModifiers::ALT),
        has(KeyModifiers::CONTROL),
    );
    let held = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let letter = |end: char, alone: &str| {
        if held == 1 {
            format!("\x1b{alone}{end}").into_bytes()
        } else {
            format!("\x1b[1;{held}{end}").into_bytes()
        }
    };
    let moves = |end| letter(end, if application { "O" } else { "[" });
    let number = |n: u8| {
        if held == 1 {
            format!("\x1b[{n}~").into_bytes()
        } else {
            format!("\x1b[{n};{held}~").into_bytes()
        }
    };
    let after_escape = |plain: &[u8]| {
        let mut out = Vec::new();
        if alt {
            out.push(0x1b);
        }
        out.extend(plain);
        out
    };
    match event.code {
        TermCode::Up => moves('A'),
        TermCode::Down => moves('B'),
        TermCode::Right => moves('C'),
        TermCode::Left => moves('D'),
        TermCode::Home => moves('H'),
        TermCode::End => moves('F'),
        TermCode::Insert => number(2),
        TermCode::Delete => number(3),
        TermCode::PageUp => number(5),
        TermCode::PageDown => number(6),
        TermCode::F(n @ 1..=4) => letter(char::from(b'P' + n - 1), "O"),
        TermCode::F(n @ 5..=20) => {
            let numbers = [
                15, 17, 18, 19, 20, 21, 23, 24, 25, 26, 28, 29, 31, 32, 33, 34,
            ];
            number(numbers[usize::from(n) - 5])
        }
        // Without this, it would be the same as the one that sends.
        TermCode::Enter if shift => format!("\x1b[13;{held}u").into_bytes(),
        TermCode::Enter => after_escape(b"\r"),
        TermCode::BackTab => after_escape(b"\x1b[Z"),
        TermCode::Tab if shift => after_escape(b"\x1b[Z"),
        TermCode::Tab => after_escape(b"\t"),
        TermCode::Esc => after_escape(b"\x1b"),
        TermCode::Backspace => after_escape(if ctrl { b"\x08" } else { b"\x7f" }),
        TermCode::Null => vec![0],
        TermCode::Char(c) => {
            let c = match key(event).map(|key| key.code) {
                Some(KeyCode::Char(c)) => c,
                _ => c,
            };
            match control(c).filter(|_| ctrl) {
                Some(byte) => after_escape(&[byte]),
                None => after_escape(c.encode_utf8(&mut [0; 4]).as_bytes()),
            }
        }
        _ => Vec::new(),
    }
}

/// What a character is with `Ctrl`.
fn control(c: char) -> Option<u8> {
    Some(match c {
        ' ' | '@' | '2' => 0,
        'a'..='z' => c as u8 - b'a' + 1,
        '[' | '3' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '~' | '6' => 0x1e,
        '_' | '/' | '-' | '7' => 0x1f,
        '?' | '8' => 0x7f,
        _ => return None,
    })
}

/// Between marks, so that its line breaks are text. It cannot close them.
pub fn pasted(text: &str) -> Vec<u8> {
    let mut text = text.to_string();
    // Taking one away may leave another.
    while text.contains(CLOSES_PASTE) {
        text = text.replace(CLOSES_PASTE, "");
    }
    format!("\x1b[200~{text}{CLOSES_PASTE}").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::parse_keys;

    fn typed(keys: &str, application: bool) -> String {
        let keys = parse_keys(keys).unwrap();
        let all = keys.iter().flat_map(|k| bytes(&event(*k), application));
        String::from_utf8(all.collect()).unwrap()
    }

    #[test]
    fn k32_the_bytes_of_the_keys() {
        for (keys, wanted) in [
            ("añÁ€日", "añÁ€日"),
            ("<space><lt>", " <"),
            ("<c-a><c-w><c-z>", "\x01\x17\x1a"),
            (
                "<c-space><c-@><c-[><c-\\><c-]><c-_>",
                "\0\0\x1b\x1c\x1d\x1f",
            ),
            ("<c-ñ>", "ñ"),
            ("<a-b><a-B><a-ñ><c-a-x>", "\x1bb\x1bB\x1bñ\x1b\x18"),
            ("<cr><a-cr><s-cr><c-cr>", "\r\x1b\r\x1b[13;2u\r"),
            ("<tab><s-tab>", "\t\x1b[Z"),
            ("<bs><c-bs><a-bs>", "\x7f\x08\x1b\x7f"),
            ("<esc>", "\x1b"),
            ("<up><down><right><left>", "\x1b[A\x1b[B\x1b[C\x1b[D"),
            ("<home><end>", "\x1b[H\x1b[F"),
            (
                "<c-right><s-up><a-left><c-home>",
                "\x1b[1;5C\x1b[1;2A\x1b[1;3D\x1b[1;5H",
            ),
            (
                "<del><pageup><pagedown><c-del>",
                "\x1b[3~\x1b[5~\x1b[6~\x1b[3;5~",
            ),
            ("<f1><f2><f3><f4>", "\x1bOP\x1bOQ\x1bOR\x1bOS"),
            ("<f5><f6><f7><f8>", "\x1b[15~\x1b[17~\x1b[18~\x1b[19~"),
            ("<f9><f10><f11><f12>", "\x1b[20~\x1b[21~\x1b[23~\x1b[24~"),
            ("<s-f1><c-f5>", "\x1b[1;2P\x1b[15;5~"),
        ] {
            assert_eq!(typed(keys, false), wanted, "{keys}");
        }
        assert_eq!(typed("<up><left><home>", true), "\x1bOA\x1bOD\x1bOH");
        assert_eq!(typed("<c-up><pageup>", true), "\x1b[1;5A\x1b[5~");
        let insert = KeyEvent::new(TermCode::Insert, KeyModifiers::NONE);
        assert_eq!(bytes(&insert, false), b"\x1b[2~");
        // Some terminals tell the shift apart from the letter.
        let shift = KeyModifiers::SHIFT;
        let alt = KeyEvent::new(TermCode::Char('b'), KeyModifiers::ALT | shift);
        assert_eq!(bytes(&alt, false), b"\x1bB");
        let desktop = KeyEvent::new(TermCode::Char('x'), KeyModifiers::SUPER);
        assert!(bytes(&desktop, false).is_empty());
    }

    #[test]
    fn k33_a_paste_cannot_get_out_of_its_marks() {
        assert_eq!(pasted("a\nb"), b"\x1b[200~a\nb\x1b[201~");
        for text in ["a\x1b[201~b", "a\x1b[20\x1b[201~1~b"] {
            assert_eq!(pasted(text), b"\x1b[200~ab\x1b[201~", "{text:?}");
        }
    }
}
