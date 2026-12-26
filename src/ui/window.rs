//! The window of Claude Code. What it writes never reaches the terminal: only
//! cells are drawn, and their text goes through `sanitize`.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Clear, Widget};

use super::{Context, framed, rect};
use crate::config::Rgb;
use crate::core::{Window, layout};
use crate::text;

/// Gives the place of the cursor, if it is there.
pub fn render(
    buffer: &mut Buffer,
    area: Rect,
    place: layout::Window,
    window: &Window,
    cx: &Context,
) -> Option<(u16, u16)> {
    let at = rect(place.area);
    if place.floats {
        let body = Rect::new(area.x, area.y + 1, area.width, area.height - 3);
        dim(buffer, body, cx);
    }
    Clear.render(at, buffer);
    buffer.set_style(at, cx.palette.base());
    let title = if window.ended {
        cx.get("window-ended")
    } else {
        "Claude".into()
    };
    let inner = framed(buffer, at, &title, window.focused, cx);
    let screen = window.screen();
    cells(buffer, inner, screen, cx);
    if !window.focused || window.ended || screen.hide_cursor() || inner.is_empty() {
        return None;
    }
    // After the last column it waits to go down.
    let (row, column) = screen.cursor_position();
    Some((
        inner.x + column.min(inner.width - 1),
        inner.y + row.min(inner.height - 1),
    ))
}

/// What is below a floating window is there, but it is not what counts.
fn dim(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let background = cx.palette.color(cx.palette.theme.background);
    let style = cx.palette.secondary().bg(background);
    let style = style.add_modifier(Modifier::DIM);
    let lit = Modifier::BOLD | Modifier::REVERSED | Modifier::UNDERLINED;
    buffer.set_style(area, style.remove_modifier(lit));
}

fn cells(buffer: &mut Buffer, area: Rect, screen: &vt100::Screen, cx: &Context) {
    for y in 0..area.height {
        for x in 0..area.width {
            // The size may be another until the program knows the new one.
            let Some(cell) = screen.cell(y, x) else {
                break;
            };
            if cell.is_wide_continuation() && x > 0 {
                continue;
            }
            let style = style(cell, cx);
            let at = (area.x + x, area.y + y);
            let content = cell.contents();
            if let [byte @ 0x20..0x7f] = content.as_bytes() {
                buffer[at].set_char(char::from(*byte)).set_style(style);
                continue;
            }
            let width = if cell.is_wide() { 2 } else { 1 };
            let clean = text::sanitize(content);
            // What does not measure what the program believes would push the
            // rest, or go over the frame.
            let (shown, measured) = text::fit(&clean, width);
            let fits = x + width as u16 <= area.width;
            if measured == width && fits {
                buffer.set_string(at.0, at.1, shown, style);
            } else {
                buffer[at].set_char(' ').set_style(style);
            }
        }
    }
}

fn style(cell: &vt100::Cell, cx: &Context) -> Style {
    let mut style = Style::new();
    if let Some(color) = color(cell.fgcolor(), cx) {
        style = style.fg(color);
    }
    if let Some(color) = color(cell.bgcolor(), cx) {
        style = style.bg(color);
    }
    for (on, modifier) in [
        (cell.bold(), Modifier::BOLD),
        (cell.dim(), Modifier::DIM),
        (cell.italic(), Modifier::ITALIC),
        (cell.underline(), Modifier::UNDERLINED),
        (cell.inverse(), Modifier::REVERSED),
    ] {
        if on {
            style = style.add_modifier(modifier);
        }
    }
    style
}

/// `None` is the one of the window.
fn color(color: vt100::Color, cx: &Context) -> Option<Color> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(n) => cx.palette.has_colors().then_some(Color::Indexed(n)),
        vt100::Color::Rgb(r, g, b) => Some(cx.palette.color(Rgb(r, g, b))),
    }
}
