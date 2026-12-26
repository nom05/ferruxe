use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::{Context, framed, title_room};
use crate::fs::Entry;
use crate::preview::{Body, Line, Paint};
use crate::text;

pub fn render(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let Some(preview) = &cx.state.preview else {
        framed(buffer, area, "", false, cx);
        return;
    };
    let title = text::display_name(preview.path.file_name().unwrap_or_default());
    let title = text::truncate_name(&title, title_room(area));
    let inner = framed(buffer, area, &title, false, cx);
    let inner = Rect {
        x: inner.x + 1,
        width: inner.width.saturating_sub(2),
        ..inner
    };
    match &preview.body {
        Body::Text(lines) => source(buffer, inner, lines, cx),
        Body::Tree(branches) => {
            for (row, branch) in branches.iter().take(usize::from(inner.height)).enumerate() {
                let y = inner.y + row as u16;
                buffer.set_string(inner.x, y, &branch.guide, cx.palette.frame(false));
                let x = text::width(&branch.guide);
                let (icon, style) = cx.look(&branch.entry);
                let room = usize::from(inner.width).saturating_sub(x + cx.icon_width());
                let name = text::display_name(&branch.entry.name);
                let name = text::truncate_name(&name, room);
                if room > 0 {
                    buffer.set_string(inner.x + x as u16, y, format!("{icon}{name}"), style);
                }
            }
        }
        // A picture is not made of cells, and would show through the window.
        Body::Image(_) if cx.state.is_covered() => {
            card(buffer, inner, "kind-image", &preview.entry, cx);
        }
        Body::Image(picture) => ratatui_image::Image::new(&picture.0).render(inner, buffer),
        Body::Card(kind) => card(buffer, inner, kind, &preview.entry, cx),
        Body::Failed(error) => {
            let error = cx.words(error);
            let error = text::truncate_end(&error, usize::from(inner.width));
            let style = cx.palette.fg(cx.palette.theme.error);
            buffer.set_string(inner.x, inner.y, &error, style);
        }
    }
}

fn style(paint: Paint, cx: &Context) -> Style {
    let mut style = paint.color.map_or(Style::new(), |c| cx.palette.fg(c));
    if paint.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if paint.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    style
}

fn source(buffer: &mut Buffer, area: Rect, lines: &[Line], cx: &Context) {
    let width = usize::from(area.width);
    if width == 0 {
        return;
    }
    let mut y = area.y;
    for line in lines {
        if y >= area.bottom() {
            return;
        }
        let mut x = 0;
        'line: for (paint, content) in line {
            let style = style(*paint, cx);
            let mut rest = content.as_str();
            while !rest.is_empty() {
                let (part, used) = text::fit(rest, width - x);
                buffer.set_string(area.x + x as u16, y, part, style);
                rest = &rest[part.len()..];
                x += used;
                if rest.is_empty() {
                    break;
                }
                // Out of room; a glyph wider than the whole column never fits.
                if !cx.state.wrap || (x == 0 && part.is_empty()) || y + 1 >= area.bottom() {
                    break 'line;
                }
                y += 1;
                x = 0;
            }
        }
        y += 1;
    }
}

fn card(buffer: &mut Buffer, area: Rect, kind: &'static str, entry: &Entry, cx: &Context) {
    let mut rows = vec![
        ("card-type", cx.get(kind)),
        ("card-size", text::human_size(entry.size)),
        ("card-mode", text::permissions(entry.mode)),
        ("card-date", cx.time(entry.mtime)),
    ];
    if let Some(link) = &entry.link {
        let target = link.target.to_string_lossy();
        rows.push(("card-target", text::sanitize(&target).into_owned()));
    }
    let labels: Vec<String> = rows.iter().map(|(id, _)| cx.get(id)).collect();
    let widest = labels.iter().map(|l| text::width(l)).max().unwrap_or(0);
    let rows = labels.iter().zip(rows.iter().map(|(_, value)| value));
    for ((label, value), y) in rows.zip(area.y..area.bottom()) {
        let line = format!("{label:<widest$}  {value}");
        let line = text::truncate_end(&line, usize::from(area.width));
        buffer.set_string(area.x, y, &line, cx.palette.secondary());
    }
}
