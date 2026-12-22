//! What a viewer prints, with its colors. Everything else that a terminal
//! would obey is dropped or made visible.

use super::{Line, Paint};
use crate::config::Rgb;
use crate::text;

/// The sixteen colors, as xterm has them.
const BASIC: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

fn indexed(n: u8) -> Rgb {
    let rgb = match n {
        0..16 => BASIC[usize::from(n)],
        16..232 => {
            let n = n - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            (level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        _ => {
            let v = 8 + 10 * (n - 232);
            (v, v, v)
        }
    };
    Rgb(rgb.0, rgb.1, rgb.2)
}

/// `ESC [ … m`. Backgrounds are left alone.
fn select(paint: &mut Paint, parameters: &str) {
    let mut values = parameters
        .split([';', ':'])
        .map(|p| p.parse::<u8>().unwrap_or(0));
    while let Some(value) = values.next() {
        match value {
            0 => *paint = Paint::default(),
            1 => paint.bold = true,
            3 => paint.italic = true,
            22 => paint.bold = false,
            23 => paint.italic = false,
            30..=37 => paint.color = Some(indexed(value - 30)),
            90..=97 => paint.color = Some(indexed(value - 90 + 8)),
            39 => paint.color = None,
            38 | 48 => {
                let color = match values.next() {
                    Some(5) => values.next().map(indexed),
                    Some(2) => {
                        let mut next = || values.next().unwrap_or(0);
                        Some(Rgb(next(), next(), next()))
                    }
                    _ => None,
                };
                if value == 38 {
                    paint.color = color;
                }
            }
            _ => {}
        }
    }
}

/// At most `height` lines.
pub fn parse(output: &[u8], height: usize, tab: usize) -> Vec<Line> {
    let output = String::from_utf8_lossy(output);
    let mut paint = Paint::default();
    let mut lines = Vec::new();
    for source in output.split_terminator('\n').take(height) {
        let mut line = Line::new();
        let mut column = 0;
        let mut rest = source.strip_suffix('\r').unwrap_or(source);
        while !rest.is_empty() {
            let end = rest.find('\x1b').unwrap_or(rest.len());
            if end > 0 {
                let mut shown = String::new();
                for (i, part) in rest[..end].split('\t').enumerate() {
                    if i > 0 {
                        let n = tab - column % tab;
                        shown.extend(std::iter::repeat_n(' ', n));
                        column += n;
                    }
                    let part = text::sanitize(part);
                    column += text::width(&part);
                    shown.push_str(&part);
                }
                line.push((paint, shown));
                rest = &rest[end..];
                continue;
            }
            let mut chars = rest[1..].char_indices();
            let used = match chars.next() {
                Some((_, '[')) => {
                    chars
                        .find(|(_, c)| ('\x40'..='\x7e').contains(c))
                        .map(|(at, c)| {
                            if c == 'm' {
                                select(&mut paint, &rest[2..1 + at]);
                            }
                            1 + at + 1
                        })
                }
                // A title or a link: up to BEL or `ESC \`.
                Some((_, ']')) => {
                    chars
                        .find(|(_, c)| matches!(c, '\x07' | '\x1b'))
                        .map(|(at, c)| {
                            let end = 1 + at + 1;
                            if c == '\x1b' && rest[end..].starts_with('\\') {
                                end + 1
                            } else {
                                end
                            }
                        })
                }
                Some((_, c)) => Some(1 + c.len_utf8()),
                None => None,
            };
            rest = used.map_or("", |used| &rest[used..]);
        }
        lines.push(line);
    }
    lines
}
