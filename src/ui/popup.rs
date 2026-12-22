use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::{Clear, Widget};

use super::{Context, framed};
use crate::core::SortMenu;
use crate::fs::SortKey;
use crate::i18n::Text;
use crate::text;

fn window(buffer: &mut Buffer, area: Rect, title: &str, cx: &Context) -> Rect {
    Clear.render(area, buffer);
    buffer.set_style(area, cx.palette.base());
    framed(buffer, area, title, true, cx)
}

/// A window in the middle, no larger than the screen.
pub fn centered(
    buffer: &mut Buffer,
    area: Rect,
    (width, height): (u16, u16),
    title: &str,
    cx: &Context,
) -> Rect {
    let (width, height) = (width.min(area.width), height.min(area.height));
    let place = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let title = text::truncate_end(title, usize::from(width.saturating_sub(4)));
    window(buffer, place, &title, cx)
}

/// What can follow a pending prefix, in columns above the status line.
pub fn hints(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let hints = cx.state.hints();
    if hints.is_empty() {
        return;
    }
    let key_width = hints
        .iter()
        .map(|(k, _)| text::width(k))
        .max()
        .unwrap_or(1)
        .min(12);
    let inner_width = usize::from(area.width - 2);
    let columns = (inner_width / 38).clamp(1, hints.len());
    let column = inner_width / columns;
    let most = usize::from(area.height - 3).saturating_sub(2) * 2 / 3;
    let rows = hints.len().div_ceil(columns).min(most.max(1));
    let height = rows as u16 + 2;
    let place = Rect::new(area.x, area.height - 2 - height, area.width, height);
    let mut title = text::sanitize(&cx.state.parser.pending()).into_owned();
    let hidden = hints.len().saturating_sub(rows * columns);
    if hidden > 0 {
        let more = Text::new("hints-more")
            .with("title", title)
            .with("n", hidden);
        title = cx.words(&more);
    }
    let inner = window(buffer, place, &title, cx);
    for (i, (key, description)) in hints.iter().take(rows * columns).enumerate() {
        let x = inner.x + ((i / rows) * column) as u16;
        let y = inner.y + (i % rows) as u16;
        let key = text::truncate_end(key, key_width);
        let pad = key_width - text::width(&key);
        let style = cx
            .palette
            .fg(cx.palette.theme.pending)
            .add_modifier(Modifier::BOLD);
        buffer.set_string(x + 1 + pad as u16, y, &key, style);
        let room = column.saturating_sub(key_width + 4);
        let description = text::sanitize(description);
        let description = text::truncate_end(&description, room);
        buffer.set_string(
            x + key_width as u16 + 3,
            y,
            &description,
            cx.palette.secondary(),
        );
    }
}

pub fn sort(buffer: &mut Buffer, area: Rect, menu: &SortMenu, cx: &Context) {
    let arrow = if menu.sort.reverse { '↓' } else { '↑' };
    let width = 32.min(area.width);
    let height = SortKey::ALL.len() as u16 + 3;
    let inner = centered(
        buffer,
        area,
        (width, height),
        &cx.words(&Text::new("sort-title").with("arrow", arrow)),
        cx,
    );
    for (i, key) in SortKey::ALL.iter().enumerate() {
        let y = inner.y + i as u16;
        if i == menu.cursor {
            buffer.set_style(
                Rect::new(inner.x, y, inner.width, 1),
                cx.palette.cursor(true),
            );
            buffer.set_string(inner.x, y, "▌", cx.palette.frame(true));
        }
        buffer.set_string(
            inner.x + 2,
            y,
            cx.get(key.label()),
            ratatui::style::Style::new(),
        );
    }
    buffer.set_string(
        inner.x + 1,
        inner.bottom() - 1,
        cx.get("sort-help"),
        cx.palette.secondary(),
    );
}
