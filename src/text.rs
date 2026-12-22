//! Text that is safe to draw: no control characters, measured in cells.

use std::borrow::Cow;
use std::ffi::OsStr;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub fn width(text: &str) -> usize {
    text.width()
}

/// What to draw instead of a character that could act on the terminal or
/// reorder the text around it.
fn replacement(c: char) -> Option<char> {
    match c {
        '\0'..='\x1f' => char::from_u32(0x2400 + c as u32),
        '\x7f' => Some('␡'),
        '\u{80}'..='\u{9f}'
        | '\u{200e}'
        | '\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2066}'..='\u{2069}' => Some('\u{fffd}'),
        _ => None,
    }
}

pub fn sanitize(text: &str) -> Cow<'_, str> {
    if text.chars().all(|c| replacement(c).is_none()) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.chars().map(|c| replacement(c).unwrap_or(c)).collect())
}

/// A file name for the screen. The name itself is never altered.
pub fn display_name(name: &OsStr) -> String {
    sanitize(&name.to_string_lossy()).into_owned()
}

/// Expands tabs and neutralizes everything else.
pub fn sanitize_line(text: &str, tab: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0;
    for part in text.graphemes(true) {
        if part == "\t" {
            let n = tab - column % tab;
            out.extend(std::iter::repeat_n(' ', n));
            column += n;
        } else {
            let clean = sanitize(part);
            column += width(&clean);
            out.push_str(&clean);
        }
    }
    out
}

/// The longest prefix that fits in `max` cells, and its width.
pub fn fit(text: &str, max: usize) -> (&str, usize) {
    let mut used = 0;
    for (i, g) in text.grapheme_indices(true) {
        let w = width(g);
        if used + w > max {
            return (&text[..i], used);
        }
        used += w;
    }
    (text, used)
}

fn fit_end(text: &str, max: usize) -> &str {
    let mut used = 0;
    for (i, g) in text.grapheme_indices(true).rev() {
        used += width(g);
        if used > max {
            return &text[i + g.len()..];
        }
    }
    text
}

/// Cuts the end with `…`.
pub fn truncate_end(text: &str, max: usize) -> Cow<'_, str> {
    if width(text) <= max {
        return Cow::Borrowed(text);
    }
    if max == 0 {
        return Cow::Borrowed("");
    }
    Cow::Owned(format!("{}…", fit(text, max - 1).0))
}

/// Cuts the start with `…`, for paths.
pub fn truncate_start(text: &str, max: usize) -> Cow<'_, str> {
    if width(text) <= max {
        return Cow::Borrowed(text);
    }
    if max == 0 {
        return Cow::Borrowed("");
    }
    Cow::Owned(format!("…{}", fit_end(text, max - 1)))
}

/// Cuts a name with `…` before its extension, so `.mkv` stays visible.
pub fn truncate_name(name: &str, max: usize) -> Cow<'_, str> {
    if width(name) <= max {
        return Cow::Borrowed(name);
    }
    if let Some(dot) = name.rfind('.').filter(|&i| i > 0) {
        let extension = &name[dot..];
        let w = width(extension);
        // An "extension" that eats the name is not worth keeping.
        if w <= 10 && w + 2 <= max {
            let stem = fit(&name[..dot], max - w - 1).0;
            return Cow::Owned(format!("{stem}…{extension}"));
        }
    }
    truncate_end(name, max)
}

/// Sizes in powers of 1024, at most four characters of digits.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 7] = ["B", "K", "M", "G", "T", "P", "E"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1023.5 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    let tenths = (value * 10.0).round() / 10.0;
    if unit > 0 && tenths < 10.0 && tenths.fract() != 0.0 {
        format!("{tenths:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

/// `drwxr-xr-x`, as `ls` writes it.
pub fn permissions(mode: u32) -> String {
    let kind = match mode & 0o170_000 {
        0o040_000 => 'd',
        0o120_000 => 'l',
        0o020_000 => 'c',
        0o060_000 => 'b',
        0o010_000 => 'p',
        0o140_000 => 's',
        _ => '-',
    };
    let mut out = String::with_capacity(10);
    out.push(kind);
    for (shift, special, on, off) in [
        (6, 0o4000, 's', 'S'),
        (3, 0o2000, 's', 'S'),
        (0, 0o1000, 't', 'T'),
    ] {
        let bits = mode >> shift;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        out.push(match (mode & special != 0, bits & 1 != 0) {
            (true, true) => on,
            (true, false) => off,
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    #[test]
    fn names_cannot_inject_escape_sequences() {
        let name = OsStr::from_bytes(b"a\x1b[31m\nb\xff\xc2\x9bz");
        let shown = display_name(name);
        assert_eq!(shown, "a␛[31m␊b\u{fffd}\u{fffd}z");
        assert!(!sanitize("abc\u{202e}gpj.exe").contains('\u{202e}'));
        assert_eq!(sanitize_line("a\tb\x07", 4), "a   b␇");
    }

    #[test]
    fn truncation_counts_cells() {
        assert_eq!(truncate_name("pelicula-larga.mkv", 12), "pelicul….mkv");
        assert_eq!(truncate_name("日本語日本語.txt", 10), "日本….txt");
        assert_eq!(truncate_name(".configuracion", 6), ".conf…");
        assert_eq!(truncate_name("corto", 5), "corto");
        assert_eq!(truncate_start("/a/b/largo", 6), "…largo");
        for max in 0..12 {
            assert!(width(&truncate_name("👨‍👩‍👧日本.tar", max)) <= max);
        }
    }

    #[test]
    fn sizes_and_permissions() {
        for (bytes, text) in [
            (0, "0 B"),
            (1023, "1023 B"),
            (4096, "4 K"),
            (1331, "1.3 K"),
            (62_464, "61 K"),
            (1_048_575, "1 M"),
            (4_509_715_661, "4.2 G"),
        ] {
            assert_eq!(human_size(bytes), text);
        }
        assert_eq!(permissions(0o040_755), "drwxr-xr-x");
        assert_eq!(permissions(0o104_755), "-rwsr-xr-x");
        assert_eq!(permissions(0o041_776), "drwxrwxrwT");
    }
}
