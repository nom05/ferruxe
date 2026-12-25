use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::{Context, framed, title_room};
use crate::config::{Column, Number};
use crate::core::{Mode, Pane, Rename, shown};
use crate::fs::compare::Side;
use crate::fs::{Entry, Filter};
use crate::text;

/// Columns narrower than this for the name make others give way.
const MIN_NAME: usize = 20;
const SIZE_WIDTH: usize = 6;
const PERMS_WIDTH: usize = 10;

fn columns(cx: &Context, room: usize, time_width: usize) -> (Vec<(Column, usize)>, usize) {
    let mut columns: Vec<(Column, usize)> = cx
        .state
        .config
        .columns
        .iter()
        .map(|c| {
            let width = match c {
                Column::Name => 0,
                Column::Size => SIZE_WIDTH,
                Column::Perms => PERMS_WIDTH,
                Column::Mtime => time_width,
            };
            (*c, width)
        })
        .collect();
    let mut drop = [Column::Perms, Column::Mtime, Column::Size].into_iter();
    loop {
        let used: usize = columns
            .iter()
            .filter(|(c, _)| *c != Column::Name)
            .map(|(_, w)| w + 1)
            .sum();
        let name = room.saturating_sub(used);
        if name >= MIN_NAME {
            return (columns, name);
        }
        match drop.next() {
            Some(column) => columns.retain(|(c, _)| *c != column),
            None => return (columns, room),
        }
    }
}

/// Gives the place of the cursor when a name is being typed.
pub fn pane(
    buffer: &mut Buffer,
    area: Rect,
    pane: &Pane,
    active: bool,
    cx: &Context,
) -> Option<(u16, u16)> {
    let renaming = match &cx.state.mode {
        Mode::Rename(rename) if active => Some(rename),
        _ => None,
    };
    let mut typing = None;
    let title = title(pane, title_room(area), cx);
    let inner = framed(buffer, area, &title, active, cx);
    let rows = usize::from(inner.height);
    if pane.listing.is_none() {
        note(buffer, inner, &cx.get("loading"), cx);
        return None;
    }
    if pane.is_empty() {
        let text = if pane.filter.is_empty() {
            "empty"
        } else {
            "all-filtered"
        };
        note(buffer, inner, &cx.get(text), cx);
        return None;
    }

    let number_width = match cx.state.config.number {
        Number::None => 0,
        Number::Relative | Number::Absolute => pane.len().to_string().len().max(2),
    };
    let time_width = pane
        .entry(pane.top)
        .map_or(0, |e| text::width(&cx.time(e.mtime)));
    // What a comparison said, and a space.
    let sign_width = match pane.entry(0) {
        Some(entry) if entry.sign.is_some() => 2,
        _ => 0,
    };
    // Cursor, mark, number, space, sign, icon; and a space at the end.
    let fixed = 2 + number_width + usize::from(number_width > 0) + sign_width + cx.icon_width() + 1;
    let room = usize::from(inner.width).saturating_sub(fixed);
    let (columns, name_width) = columns(cx, room, time_width);
    let selection = pane.selection();

    for row in 0..rows {
        let index = pane.top + row;
        let Some(entry) = pane.entry(index) else {
            break;
        };
        let y = inner.y + row as u16;
        let line = Rect::new(inner.x, y, inner.width, 1);
        let on_cursor = index == pane.cursor;
        let selected = selection.is_some_and(|(a, b)| (a..=b).contains(&index));
        let marked = pane.is_marked(entry);
        if selected || marked {
            buffer.set_style(line, cx.palette.selected());
        }
        let bright = on_cursor && active;
        if on_cursor && !(selected && active) {
            buffer.set_style(line, cx.palette.cursor(active));
        } else if on_cursor {
            buffer.set_style(line, Style::new().add_modifier(Modifier::BOLD));
        }
        let paint = |style: Style| if bright { Style::new() } else { style };

        let mut x = inner.x;
        if on_cursor {
            buffer.set_string(x, y, "▌", cx.palette.fg(cx.palette.theme.border_active));
        }
        if selected || marked {
            let sign = if marked { "•" } else { "┃" };
            buffer.set_string(x + 1, y, sign, cx.palette.fg(cx.palette.theme.mode_visual));
        }
        x += 2;
        if number_width > 0 {
            let number = if cx.state.config.number == Number::Relative && !on_cursor {
                index.abs_diff(pane.cursor)
            } else {
                index + 1
            };
            let text = format!("{number:>number_width$}");
            buffer.set_string(x, y, text, paint(cx.palette.secondary()));
            x += number_width as u16 + 1;
        }
        if let Some(sign) = entry.sign.map(sign) {
            buffer.set_string(x, y, sign, paint(cx.palette.secondary()));
            x += sign_width as u16;
        }
        let (icon, style) = cx.look(entry);
        buffer.set_string(x, y, &icon, paint(style));
        x += cx.icon_width() as u16;
        let named = |r: &&Rename| r.from == pane.path_of(entry);
        if let Some(rename) = renaming.filter(named) {
            let mut room = usize::from(inner.right().saturating_sub(x));
            let dir = dir_before(pane, entry);
            let dir = text::truncate_start(&dir, room / 2);
            buffer.set_string(x, y, &dir, paint(cx.palette.secondary()));
            x += text::width(&dir) as u16;
            room -= text::width(&dir);
            typing = Some((x + edit(buffer, (x, y), room, rename, cx), y));
            continue;
        }
        for (i, (column, width)) in columns.iter().enumerate() {
            if i > 0 {
                x += 1;
            }
            if *column == Column::Name {
                let name = text::display_name(&entry.name);
                let name = text::truncate_name(&name, name_width);
                // The directory gives way, so that the name is always seen.
                let dir = dir_before(pane, entry);
                let dir = text::truncate_start(&dir, name_width - text::width(&name));
                buffer.set_string(x, y, &dir, paint(cx.palette.secondary()));
                let after = x + text::width(&dir) as u16;
                buffer.set_string(after, y, &name, paint(style));
                x += name_width as u16;
                continue;
            }
            let text = match column {
                Column::Size => size(pane, entry, cx),
                Column::Perms => text::permissions(entry.mode),
                _ => cx.time(entry.mtime),
            };
            let text = text::truncate_end(&text, *width);
            let pad = (width - text::width(&text)) as u16;
            buffer.set_string(x + pad, y, &text, paint(cx.palette.secondary()));
            x += *width as u16;
        }
    }
    typing
}

/// The place shown. Of a list, what it is and how many it has come before the
/// directory it was made from, which gives way first.
fn title(pane: &Pane, room: usize, cx: &Context) -> String {
    let dir = cx.state.display_path(pane.dir());
    let Some((what, count)) = cx.state.list_title(pane) else {
        let mark = match pane.is_archive() {
            true => format!(" [{}]", cx.get("read-only-mark")),
            false => String::new(),
        };
        return text::truncate_start(&format!("{dir}{mark}"), room).into_owned();
    };
    let what = text::truncate_end(&what, room.saturating_sub(text::width(&count) + 3));
    let head = format!("{what} · {count}");
    let left = room.saturating_sub(text::width(&head) + 3);
    if left < text::width(&dir).min(4) {
        return text::truncate_end(&head, room).into_owned();
    }
    format!("{head} · {}", text::truncate_start(&dir, left))
}

/// What a comparison said of a file, without colors.
fn sign(side: Side) -> &'static str {
    match side {
        Side::OnlyLeft | Side::OnlyRight => "+",
        Side::Different => "≠",
        Side::Unknown => "?",
    }
}

/// In a list, the directory of a file, with its slash.
fn dir_before(pane: &Pane, entry: &Entry) -> String {
    if entry.dir.is_none() {
        return String::new();
    }
    let label = pane.label(entry);
    let dir = Path::new(&label).parent().unwrap_or(Path::new(""));
    match dir.to_string_lossy() {
        dir if dir.is_empty() => String::new(),
        dir if dir.ends_with('/') => dir.into_owned(),
        dir => format!("{}/", text::sanitize(&dir)),
    }
}

/// The name while it is edited. Gives the column of the cursor.
fn edit(buffer: &mut Buffer, at: (u16, u16), room: usize, rename: &Rename, cx: &Context) -> u16 {
    let before = shown(rename.line.before_cursor());
    let before = text::truncate_start(&before, room.saturating_sub(1));
    let column = text::width(&before);
    let after = shown(rename.line.after_cursor());
    let (after, width) = text::fit(&after, room - column);
    let blank = " ".repeat(room);
    let style = cx.palette.base();
    buffer.set_string(at.0, at.1, blank, style);
    buffer.set_string(at.0, at.1, &before, style);
    buffer.set_string(at.0 + column as u16, at.1, after, style);
    let suffix = shown(&rename.suffix);
    let (suffix, _) = text::fit(&suffix, room - column - width);
    let secondary = style.patch(cx.palette.secondary());
    buffer.set_string(at.0 + (column + width) as u16, at.1, suffix, secondary);
    column as u16
}

fn size(pane: &Pane, entry: &Entry, cx: &Context) -> String {
    let known = &cx.state.dir_sizes;
    let size = if entry.is_dir() && !known.is_empty() {
        known.get(&pane.path_of(entry)).copied()
    } else {
        None
    };
    text::human_size(size.unwrap_or(entry.size))
}

fn note(buffer: &mut Buffer, inner: Rect, text: &str, cx: &Context) {
    if inner.height > 0 {
        let text = text::truncate_end(text, usize::from(inner.width.saturating_sub(2)));
        buffer.set_string(inner.x + 2, inner.y, &text, cx.palette.secondary());
    }
}

/// Where `h` leads: the directory above, with the current one highlighted, or
/// the one that a list was made from.
pub fn parent(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let pane = cx.state.pane();
    let Some(dir) = cx.state.above(pane) else {
        framed(buffer, area, "", false, cx);
        return;
    };
    let title = cx.state.display_path(dir);
    let title = text::truncate_start(&title, title_room(area));
    let inner = framed(buffer, area, &title, false, cx);
    let Some(listing) = pane.parent.as_ref().filter(|l| l.dir == dir) else {
        return;
    };
    let name = pane.name_above().unwrap_or_default();
    let show_hidden = pane.show_hidden || name.as_encoded_bytes().starts_with(b".");
    let visible = Filter::default().apply(&listing.entries, show_hidden);
    let entry = |i: usize| visible.get(i).map(|&i| &listing.entries[i as usize]);
    let current = (0..visible.len()).find(|&i| entry(i).is_some_and(|e| e.name == name));
    let rows = usize::from(inner.height);
    let top = current
        .unwrap_or(0)
        .saturating_sub(rows / 2)
        .min(visible.len().saturating_sub(rows));
    let room = usize::from(inner.width).saturating_sub(3 + cx.icon_width());
    for row in 0..rows {
        let Some(e) = entry(top + row) else { break };
        let y = inner.y + row as u16;
        if Some(top + row) == current {
            buffer.set_style(
                Rect::new(inner.x, y, inner.width, 1),
                cx.palette.cursor(false),
            );
            buffer.set_string(
                inner.x,
                y,
                "▌",
                cx.palette.fg(cx.palette.theme.border_active),
            );
        }
        let (icon, style) = cx.look(e);
        let name = text::display_name(&e.name);
        let name = text::truncate_name(&name, room);
        buffer.set_string(inner.x + 2, y, format!("{icon}{name}"), style);
    }
}
