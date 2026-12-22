use std::path::Path;

use super::Diagnostic;
use super::reader::Reader;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = u32::from_str_radix(hex, 16).ok()?;
        Some(Self((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }

    /// The nearest of the 240 fixed colors of a 256-color terminal.
    pub fn to_ansi256(self) -> u8 {
        const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        let nearest = |v: u8| {
            (0..6)
                .min_by_key(|&i| LEVELS[i].abs_diff(v))
                .expect("six levels")
        };
        let distance = |r: u8, g: u8, b: u8| {
            let d = |x: u8, y: u8| u32::from(x.abs_diff(y)).pow(2);
            d(r, self.0) + d(g, self.1) + d(b, self.2)
        };
        let (r, g, b) = (nearest(self.0), nearest(self.1), nearest(self.2));
        let cube = distance(LEVELS[r], LEVELS[g], LEVELS[b]);
        let mean = (u32::from(self.0) + u32::from(self.1) + u32::from(self.2)) / 3;
        let step = (mean.saturating_sub(3) / 10).min(23) as u8;
        let gray = 8 + 10 * step;
        if distance(gray, gray, gray) < cube {
            232 + step
        } else {
            (16 + 36 * r + 6 * g + b) as u8
        }
    }
}

macro_rules! theme {
    ($($field:ident),* $(,)?) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Theme {
            $(pub $field: Rgb,)*
        }

        impl Theme {
            const NAMES: &[&str] = &[$(stringify!($field)),*];

            fn slot(&mut self, name: &str) -> Option<&mut Rgb> {
                match name {
                    $(stringify!($field) => Some(&mut self.$field),)*
                    _ => None,
                }
            }

            fn blank() -> Self {
                Self { $($field: Rgb(0, 0, 0),)* }
            }
        }
    };
}

theme!(
    background,
    text,
    secondary,
    border,
    border_active,
    bar,
    cursor_bg,
    cursor_fg,
    selection,
    directory,
    executable,
    link,
    media,
    archive,
    mode_normal,
    mode_visual,
    mode_search,
    pending,
    error,
);

impl Default for Theme {
    fn default() -> Self {
        let mut theme = Self::blank();
        theme.apply(
            include_str!("../../themes/papercolor-dark.toml"),
            Path::new("papercolor-dark"),
        );
        theme
    }
}

impl Theme {
    pub const DEFAULT_NAME: &str = "papercolor-dark";

    pub fn parse(text: &str, file: &Path) -> (Self, Vec<Diagnostic>) {
        let mut theme = Self::default();
        let diagnostics = theme.apply(text, file);
        (theme, diagnostics)
    }

    fn apply(&mut self, text: &str, file: &Path) -> Vec<Diagnostic> {
        let mut r = Reader::new(text, file);
        let root = r.parse();
        for (key, value) in r.table(&root) {
            let Some(slot) = self.slot(key.get_ref()) else {
                r.unknown(key, Self::NAMES);
                continue;
            };
            if let Some(text) = r.string(key, value) {
                match Rgb::parse(&text) {
                    Some(color) => *slot = color,
                    None => r.error(value.span(), "un color se escribe «#rrggbb»"),
                }
            }
        }
        r.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_theme_is_complete() {
        let mut theme = Theme::blank();
        let text = include_str!("../../themes/papercolor-dark.toml");
        assert!(theme.apply(text, Path::new("t")).is_empty());
        for name in Theme::NAMES {
            assert!(text.contains(&format!("\n{name} = ")), "{name}");
        }
    }

    #[test]
    fn colors_are_approximated_to_256() {
        assert_eq!(Rgb::parse("#5fafd7").unwrap().to_ansi256(), 74);
        assert_eq!(Rgb::parse("#1c1c1c").unwrap().to_ansi256(), 234);
        assert_eq!(Rgb::parse("#ffffff").unwrap().to_ansi256(), 231);
        assert_eq!(Rgb::parse("#fff"), None);
        assert_eq!(Rgb::parse("#+12345"), None);
    }
}
