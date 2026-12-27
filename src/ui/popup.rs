use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Clear, Widget};

use super::{Context, framed};
use crate::claude::mind::{Model, Pick};
use crate::core::SortMenu;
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
    let height = menu.keys.len() as u16 + 3;
    let inner = centered(
        buffer,
        area,
        (width, height),
        &cx.words(&Text::new("sort-title").with("arrow", arrow)),
        cx,
    );
    for (i, key) in menu.keys.iter().enumerate() {
        let y = inner.y + i as u16;
        if i == menu.cursor {
            buffer.set_style(
                Rect::new(inner.x, y, inner.width, 1),
                cx.palette.cursor(true),
            );
            buffer.set_string(inner.x, y, "▌", cx.palette.frame(true));
        }
        buffer.set_string(inner.x + 2, y, cx.get(key.label()), Style::new());
    }
    buffer.set_string(
        inner.x + 1,
        inner.bottom() - 1,
        cx.get("sort-help"),
        cx.palette.secondary(),
    );
}

/// Which model Claude Code is going to use, and how hard it is to think.
pub fn mind(buffer: &mut Buffer, area: Rect, pick: Pick, cx: &Context) {
    let rows = Model::ALL.map(|model| {
        let what = cx.get(model.label());
        match model {
            // It takes the place of the name too.
            Model::Own => (what, String::new()),
            _ => (capital(model.name()), what),
        }
    });
    let fixed = cx.state.config.claude_effort;
    let effort = match fixed {
        Some(effort) => cx.get(effort.label()),
        None if pick.model == Model::Own => cx.get("claude-effort-own"),
        None => format!("‹ {} ›", cx.get(pick.effort.label())),
    };
    let effort = (cx.get("claude-pick-effort"), effort);
    // What does nothing is not offered.
    let help = cx.get(if fixed.is_some() || pick.model == Model::Own {
        "claude-pick-help-model"
    } else {
        "claude-pick-help"
    });

    let first = |(name, what): &(String, String)| match what.as_str() {
        "" => 0,
        _ => text::width(name),
    };
    let column = rows.iter().chain([&effort]).map(first).max().unwrap_or(0) + 2;
    let whole = |(name, what): &(String, String)| match what.as_str() {
        "" => text::width(name),
        _ => column + text::width(what),
    };
    let widest = rows.iter().chain([&effort]).map(whole).max().unwrap_or(0);
    let widest = widest.max(text::width(&help)) + 5;
    let size = (widest as u16, rows.len() as u16 + 5);
    let inner = centered(buffer, area, size, &cx.get("claude-pick-title"), cx);

    let room = usize::from(inner.width.saturating_sub(3));
    let mut line = |y: u16, (name, what): &(String, String), quiet: Style| {
        if y >= inner.bottom() {
            return;
        }
        let name = text::truncate_end(name, room);
        buffer.set_string(inner.x + 2, y, &name, Style::new());
        let what = text::truncate_end(what, room.saturating_sub(column));
        buffer.set_string(inner.x + 2 + column as u16, y, &what, quiet);
    };
    for (y, row) in (inner.y..).zip(&rows) {
        line(y, row, cx.palette.secondary());
    }
    let y = inner.y + rows.len() as u16;
    line(y + 1, &effort, Style::new());
    let at = Model::ALL.iter().position(|m| *m == pick.model);
    let y = inner.y + at.unwrap_or(0) as u16;
    if y < inner.bottom() {
        let row = Rect::new(inner.x, y, inner.width, 1);
        buffer.set_style(row, cx.palette.cursor(true));
        buffer.set_string(inner.x, y, "▌", cx.palette.frame(true));
    }
    let help = text::truncate_end(&help, usize::from(inner.width.saturating_sub(2)));
    let y = inner.bottom().saturating_sub(1);
    buffer.set_string(inner.x + 1, y, &help, cx.palette.secondary());
}

fn capital(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}
