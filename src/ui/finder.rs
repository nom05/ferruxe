//! The fuzzy finder: results on the left, the chosen one on the right.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Clear, Widget};
use unicode_segmentation::UnicodeSegmentation;

use super::{Context, framed, preview, title_room};
use crate::core::Finder;
use crate::find::Hit;
use crate::text;

/// Narrower than this there is no room for a preview.
const PREVIEW_FROM: u16 = 70;

pub fn render(buffer: &mut Buffer, area: Rect, finder: &Finder, cx: &Context) {
    Clear.render(area, buffer);
    buffer.set_style(area, cx.palette.base());
    let mut left = area;
    if area.width >= PREVIEW_FROM {
        left.width = area.width / 2;
        let right = Rect {
            x: left.right(),
            width: area.width - left.width,
            ..area
        };
        preview::render(buffer, right, cx);
    }

    let mut counts = format!("{}/{}", finder.matched, finder.total);
    if finder.hidden {
        counts.push_str(&format!(" · {}", cx.get("finder-hidden")));
    }
    if !finder.done {
        counts.push_str(&format!(" · {}", cx.get("finder-busy")));
    }
    let root = cx.state.display_path(&finder.root);
    let room = title_room(left).saturating_sub(text::width(&counts) + 3);
    let title = format!("{} · {counts}", text::truncate_start(&root, room));
    let title = text::truncate_end(&title, title_room(left));
    let inner = framed(buffer, left, &title, true, cx);

    let rows = usize::from(inner.height);
    let top = finder.cursor.saturating_sub(rows.saturating_sub(1));
    for (i, hit) in finder.hits.iter().enumerate().skip(top).take(rows) {
        let y = inner.y + (i - top) as u16;
        if i == finder.cursor {
            buffer.set_style(
                Rect::new(inner.x, y, inner.width, 1),
                cx.palette.cursor(true),
            );
            buffer.set_string(inner.x, y, "▌", cx.palette.frame(true));
        }
        row(buffer, inner, y, hit, cx);
    }
}

fn row(buffer: &mut Buffer, inner: Rect, y: u16, hit: &Hit, cx: &Context) {
    let (icon, style) = cx.look(&hit.entry);
    let mut x = 2;
    let width = usize::from(inner.width);
    if x + cx.icon_width() >= width {
        return;
    }
    buffer.set_string(inner.x + x as u16, y, &icon, style);
    x += cx.icon_width();

    let path = hit.path.to_string_lossy();
    let slash = hit.entry.is_dir().then_some("/");
    // Each grapheme of the path with whether it matched.
    let cells: Vec<(String, bool)> = path
        .graphemes(true)
        .enumerate()
        .map(|(i, g)| {
            let matched = hit.matched.binary_search(&(i as u32)).is_ok();
            (text::sanitize(g).into_owned(), matched)
        })
        .chain(slash.map(|s| (s.to_string(), false)))
        .collect();
    let room = width.saturating_sub(x + 1);
    // The end of a long path, where the name is, is what matters.
    let mut from = cells.len();
    let mut used = 0;
    while from > 0 && used + text::width(&cells[from - 1].0) <= room {
        from -= 1;
        used += text::width(&cells[from].0);
    }
    if from > 0 {
        while used + 1 > room && from < cells.len() {
            used -= text::width(&cells[from].0);
            from += 1;
        }
        buffer.set_string(inner.x + x as u16, y, "…", cx.palette.secondary());
        x += 1;
    }
    let found: Style = cx
        .palette
        .fg(cx.palette.theme.mode_search)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    for (g, matched) in &cells[from..] {
        let style = if *matched { found } else { style };
        buffer.set_string(inner.x + x as u16, y, g, style);
        x += text::width(g);
    }
}
