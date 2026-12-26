//! The window of Claude Code.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::{Clear, Widget};

use super::{Context, framed, rect};
use crate::core::{Window, layout};

pub fn render(
    buffer: &mut Buffer,
    area: Rect,
    place: layout::Window,
    window: &Window,
    cx: &Context,
) {
    let at = rect(place.area);
    if place.floats {
        let body = Rect::new(area.x, area.y + 1, area.width, area.height - 3);
        dim(buffer, body, cx);
    }
    Clear.render(at, buffer);
    buffer.set_style(at, cx.palette.base());
    framed(buffer, at, "Claude", window.focused, cx);
}

/// What is below a floating window is there, but it is not what counts.
fn dim(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let style = cx
        .palette
        .secondary()
        .bg(cx.palette.color(cx.palette.theme.background));
    let style = style.add_modifier(Modifier::DIM);
    let lit = Modifier::BOLD | Modifier::REVERSED | Modifier::UNDERLINED;
    buffer.set_style(area, style.remove_modifier(lit));
}
