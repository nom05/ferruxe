use ratatui::style::{Color, Modifier, Style};

use crate::config::{Rgb, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    True,
    Ansi256,
    /// `NO_COLOR`: only bold, underline and reverse.
    None,
}

impl Depth {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        if !var("NO_COLOR").is_empty() {
            return Self::None;
        }
        let term = var("TERM");
        let known = ["direct", "kitty", "ghostty", "alacritty", "foot", "wezterm"];
        if matches!(var("COLORTERM").as_str(), "truecolor" | "24bit")
            || known.iter().any(|name| term.contains(name))
        {
            Self::True
        } else {
            Self::Ansi256
        }
    }
}

/// The theme in the colors that the terminal has.
pub struct Palette<'a> {
    pub theme: &'a Theme,
    depth: Depth,
}

impl<'a> Palette<'a> {
    pub fn new(theme: &'a Theme, depth: Depth) -> Self {
        Self { theme, depth }
    }

    pub fn color(&self, color: Rgb) -> Color {
        match self.depth {
            Depth::True => Color::Rgb(color.0, color.1, color.2),
            Depth::Ansi256 => Color::Indexed(color.to_ansi256()),
            Depth::None => Color::Reset,
        }
    }

    pub fn has_colors(&self) -> bool {
        self.depth != Depth::None
    }

    pub fn fg(&self, color: Rgb) -> Style {
        Style::new().fg(self.color(color))
    }

    pub fn base(&self) -> Style {
        self.fg(self.theme.text)
            .bg(self.color(self.theme.background))
    }

    pub fn secondary(&self) -> Style {
        self.fg(self.theme.secondary)
    }

    pub fn bar(&self) -> Style {
        self.fg(self.theme.text).bg(self.color(self.theme.bar))
    }

    fn mono(&self, style: Style, modifier: Modifier) -> Style {
        if self.depth == Depth::None {
            style.add_modifier(modifier)
        } else {
            style
        }
    }

    /// Dark text on a color: modes and the current tab.
    pub fn badge(&self, color: Rgb) -> Style {
        let style = Style::new()
            .fg(self.color(self.theme.background))
            .bg(self.color(color))
            .add_modifier(Modifier::BOLD);
        self.mono(style, Modifier::REVERSED)
    }

    pub fn cursor(&self, active: bool) -> Style {
        if active {
            let style = self
                .fg(self.theme.cursor_fg)
                .bg(self.color(self.theme.cursor_bg));
            self.mono(style, Modifier::REVERSED)
        } else {
            Style::new().bg(self.color(self.theme.bar))
        }
    }

    pub fn selected(&self) -> Style {
        let style = Style::new().bg(self.color(self.theme.selection));
        self.mono(style, Modifier::UNDERLINED)
    }

    pub fn frame(&self, active: bool) -> Style {
        if active {
            self.mono(self.fg(self.theme.border_active), Modifier::BOLD)
        } else {
            self.fg(self.theme.border)
        }
    }
}
