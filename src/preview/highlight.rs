use std::path::Path;

use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;

use super::{Line, Paint};
use crate::config::Rgb;

/// Syntax colors. Loading the definitions takes a while, so one is kept.
pub struct Highlighter {
    syntaxes: SyntaxSet,
    theme: Theme,
}

impl Default for Highlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl Highlighter {
    pub fn new() -> Self {
        let mut themes = ThemeSet::load_defaults().themes;
        Self {
            // The set of `bat`: syntect alone does not know TOML.
            syntaxes: two_face::syntax::extra_newlines(),
            theme: themes
                .remove("base16-eighties.dark")
                .expect("theme bundled with syntect"),
        }
    }

    pub fn highlight(
        &self,
        path: &Path,
        lines: &[String],
        cancelled: &dyn Fn() -> bool,
    ) -> Vec<Line> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        let syntax = self
            .syntaxes
            .find_syntax_by_extension(&name)
            .or_else(|| self.syntaxes.find_syntax_by_extension(&extension))
            .or_else(|| self.syntaxes.find_syntax_by_first_line(lines.first()?));
        let Some(syntax) = syntax else {
            return lines.iter().map(|l| plain(l)).collect();
        };
        let mut state = HighlightLines::new(syntax, &self.theme);
        let mut out = Vec::with_capacity(lines.len());
        for line in lines {
            if cancelled() {
                break;
            }
            let ended = format!("{line}\n");
            out.push(match state.highlight_line(&ended, &self.syntaxes) {
                Ok(parts) => parts
                    .into_iter()
                    .map(|(style, text)| {
                        let c = style.foreground;
                        let paint = Paint {
                            color: Some(Rgb(c.r, c.g, c.b)),
                            bold: style.font_style.contains(FontStyle::BOLD),
                            italic: style.font_style.contains(FontStyle::ITALIC),
                        };
                        (paint, text.trim_end_matches('\n').to_string())
                    })
                    .filter(|(_, text)| !text.is_empty())
                    .collect(),
                Err(_) => plain(line),
            });
        }
        out
    }
}

fn plain(line: &str) -> Line {
    vec![(Paint::default(), line.to_string())]
}
