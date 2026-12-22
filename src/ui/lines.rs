//! The window of lines and the choices of a completion.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::Context;
use super::popup::centered;
use crate::core::Completion;
use crate::open::Launch;
use crate::text;

/// The first line shown so that the chosen one is in view.
fn first(chosen: usize, rows: usize) -> usize {
    chosen.saturating_sub(rows.saturating_sub(1))
}

fn row(buffer: &mut Buffer, inner: Rect, y: u16, chosen: bool, cx: &Context) {
    if chosen {
        buffer.set_style(
            Rect::new(inner.x, y, inner.width, 1),
            cx.palette.cursor(true),
        );
        buffer.set_string(inner.x, y, "▌", cx.palette.frame(true));
    }
}

pub fn list(
    buffer: &mut Buffer,
    area: Rect,
    title: &str,
    lines: &[String],
    cursor: usize,
    cx: &Context,
) {
    let widest = lines.iter().map(|l| text::width(l)).max().unwrap_or(0);
    let width = (widest.max(text::width(title)) + 6).min(usize::from(area.width));
    let height = (lines.len() + 2).min(usize::from(area.height.saturating_sub(4)));
    let size = (width.max(30) as u16, height.max(3) as u16);
    let inner = centered(buffer, area, size, title, cx);
    let rows = usize::from(inner.height);
    let top = first(cursor, rows);
    for (i, line) in lines.iter().enumerate().skip(top).take(rows) {
        let y = inner.y + (i - top) as u16;
        row(buffer, inner, y, i == cursor, cx);
        let line = text::truncate_end(line, usize::from(inner.width.saturating_sub(3)));
        buffer.set_string(inner.x + 2, y, line, Style::new());
    }
}

/// A line of the menu of `:file`.
pub fn program(launch: &Launch, cx: &Context) -> String {
    let label = match launch {
        Launch::Rule(rule) => match &rule.name {
            Some(name) => format!("{name}: {}", rule.run),
            None => rule.run.clone(),
        },
        Launch::Editor => cx.get("program-editor"),
        Launch::System => "xdg-open".into(),
    };
    text::sanitize(&label).into_owned()
}

/// Above the status line, each choice with what it does.
pub fn completion(buffer: &mut Buffer, area: Rect, completion: &Completion, cx: &Context) {
    let choices = &completion.choices;
    let rows = choices
        .len()
        .min(10)
        .min(usize::from(area.height.saturating_sub(5)));
    if rows == 0 {
        return;
    }
    let width = choices
        .iter()
        .map(|(word, _)| text::width(&text::sanitize(word)))
        .max()
        .unwrap_or(1)
        .clamp(8, 30);
    let place = Rect::new(
        area.x,
        area.height - 2 - (rows as u16 + 2),
        area.width.min(width as u16 + 46),
        rows as u16 + 2,
    );
    ratatui::widgets::Widget::render(ratatui::widgets::Clear, place, buffer);
    buffer.set_style(place, cx.palette.base());
    let title = format!("{}/{}", completion.at + 1, choices.len());
    let inner = super::framed(buffer, place, &title, true, cx);
    let top = first(completion.at, rows);
    for (i, (word, what)) in choices.iter().enumerate().skip(top).take(rows) {
        let y = inner.y + (i - top) as u16;
        row(buffer, inner, y, i == completion.at, cx);
        let word = text::sanitize(word);
        buffer.set_string(
            inner.x + 2,
            y,
            text::truncate_end(&word, width),
            Style::new(),
        );
        let room = usize::from(inner.width).saturating_sub(width + 5);
        let what = text::sanitize(what);
        buffer.set_string(
            inner.x + width as u16 + 4,
            y,
            text::truncate_end(&what, room),
            cx.palette.secondary(),
        );
    }
}
