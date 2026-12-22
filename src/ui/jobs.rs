//! The operations panel and the windows that belong to it.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::popup::centered;
use super::{Context, decimal_size, framed};
use crate::core::{Mode, Question};
use crate::ops::{Choice, Conflict, JobState, JobView, Stat};
use crate::text;

fn clock(left: Duration) -> String {
    let s = left.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// `6.2/14.8 GB`: both in the unit of the total.
fn share(done: u64, total: u64) -> String {
    let units = ["B", "kB", "MB", "GB", "TB", "PB"];
    let (mut a, mut b, mut unit) = (done as f64, total as f64, 0);
    while b >= 999.95 && unit + 1 < units.len() {
        (a, b, unit) = (a / 1000.0, b / 1000.0, unit + 1);
    }
    let digits = usize::from(unit > 0);
    format!("{a:.digits$}/{b:.digits$} {}", units[unit])
}

/// What the job is doing, in one word, and the rest of its title.
fn heading(job: &JobView) -> (String, &str) {
    let (verb, rest) = job.title.split_once(' ').unwrap_or((&job.title, ""));
    let label = match job.state {
        JobState::Queued => return ("En cola".into(), &job.title),
        JobState::Running => {
            return match verb {
                "Copiar" => ("Copiando".into(), rest),
                "Mover" => ("Moviendo".into(), rest),
                "Borrar" => ("Borrando".into(), rest),
                "Enviar" => ("Enviando".into(), rest),
                _ => ("En marcha".into(), &job.title),
            };
        }
        JobState::Paused => "En pausa",
        JobState::Waiting => "Conflicto",
        JobState::Syncing => "Al disco",
        JobState::Done => "Hecho",
        JobState::Failed => "Con errores",
        JobState::Cancelled => "Cancelado",
    };
    (label.into(), &job.title)
}

fn details(job: &JobView, width: usize) -> String {
    let p = &job.progress;
    let mut parts = Vec::new();
    if !job.conflicts.is_empty() {
        parts.push(format!("{} por resolver", job.conflicts.len()));
    }
    if job.failed > 0 {
        parts.push(format!("{} errores", job.failed));
    }
    if job.state == JobState::Syncing {
        parts.push("copiado, escribiendo en el disco: no lo desmontes".into());
    } else if !job.state.is_over() && job.state != JobState::Queued {
        let bytes = p.total_bytes > 0;
        let done = if bytes {
            decimal_size(p.bytes)
        } else {
            p.files.to_string()
        };
        if p.counted {
            if width >= 90 && bytes {
                const BAR: usize = 20;
                let ratio = (p.bytes as f64 / p.total_bytes as f64).min(1.0);
                let full = (ratio * BAR as f64) as usize;
                parts.push(format!("{}{}", "━".repeat(full), "─".repeat(BAR - full)));
            }
            parts.push(if bytes {
                share(p.bytes, p.total_bytes)
            } else {
                format!("{done}/{}", p.total_files)
            });
        } else {
            parts.push(format!("{done} · calculando"));
        }
        if job.state == JobState::Running && bytes {
            parts.push(format!("{}/s", decimal_size(job.speed)));
        }
        parts.extend(job.left.map(clock));
    }
    parts.join("  ")
}

pub fn panel(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let state = cx.state;
    let focused = matches!(
        state.mode,
        Mode::Jobs { .. } | Mode::Errors { .. } | Mode::Conflict { .. }
    );
    let inner = framed(buffer, area, "Operaciones", focused, cx);
    let rows = usize::from(inner.height);
    let top = (state.job_cursor + 1).saturating_sub(rows);
    let hidden = state.jobs.len().saturating_sub(rows);
    if hidden > 0 {
        let more = format!(" y {hidden} más ");
        let x = area.right().saturating_sub(text::width(&more) as u16 + 2);
        buffer.set_string(x, area.y, more, cx.palette.secondary());
    }
    for (row, job) in state.jobs.iter().enumerate().skip(top).take(rows) {
        let y = inner.y + (row - top) as u16;
        if focused && row == state.job_cursor {
            let line = Rect::new(inner.x, y, inner.width, 1);
            buffer.set_style(line, cx.palette.cursor(true));
        }
        let (label, title) = heading(job);
        let color = match job.state {
            JobState::Failed => cx.palette.theme.error,
            JobState::Done => cx.palette.theme.mode_normal,
            _ => cx.palette.theme.pending,
        };
        let style = cx.palette.fg(color).add_modifier(Modifier::BOLD);
        buffer.set_string(inner.x + 1, y, format!("{label:<11}"), style);
        let width = usize::from(inner.width);
        let room = width.saturating_sub(14);
        let right = details(job, width);
        let right = text::truncate_end(&right, room);
        let at = width.saturating_sub(text::width(&right) + 1);
        let title = text::sanitize(title);
        let title = text::truncate_end(&title, at.saturating_sub(15));
        buffer.set_string(inner.x + 13, y, &title, Style::new());
        buffer.set_string(inner.x + at as u16, y, &right, cx.palette.secondary());
    }
}

fn side(stat: &Stat, cx: &Context) -> String {
    let size = if stat.is_dir() {
        "directorio".into()
    } else {
        text::human_size(stat.size)
    };
    format!("{size}  {}", cx.time(stat.mtime))
}

pub fn conflict(buffer: &mut Buffer, area: Rect, conflict: &Conflict, cx: &Context) {
    let name = text::display_name(conflict.to.file_name().unwrap_or_default());
    let width = 72.min(area.width);
    let room = usize::from(width).saturating_sub(4);
    let title = text::truncate_name(&name, room.saturating_sub(12)).into_owned();
    let inner = centered(buffer, area, (width, 9), &format!("Ya existe {title}"), cx);
    let options: Vec<&str> = [
        (Choice::Overwrite, "s sobrescribir"),
        (Choice::Skip, "t saltar"),
        (Choice::Rename, "r renombrar"),
        (Choice::Newest, "m más reciente"),
        (Choice::Merge, "f fusionar"),
    ]
    .into_iter()
    .filter(|(choice, _)| conflict.allows(*choice))
    .map(|(_, text)| text)
    .chain((!conflict.same_file()).then_some("c comparar"))
    .collect();
    let newer = |a: &Stat, b: &Stat| {
        if a.mtime > b.mtime {
            "  más nuevo"
        } else {
            ""
        }
    };
    let (source, target) = (&conflict.source, &conflict.target);
    let half = options.len().div_ceil(2);
    let lines = [
        format!(
            "Nuevo: {}",
            cx.state
                .display_path(conflict.origin.as_ref().unwrap_or(&conflict.from))
        ),
        format!("       {}{}", side(source, cx), newer(source, target)),
        format!("Hay:   {}", cx.state.display_path(&conflict.to)),
        format!("       {}{}", side(target, cx), newer(target, source)),
        options[..half].join(" · "),
        options[half..].join(" · "),
        "Mayúscula: para todos · Esc: decidir luego".into(),
    ];
    for (i, line) in lines.iter().enumerate().take(usize::from(inner.height)) {
        let style = match i {
            0 | 2 => Style::new(),
            4 | 5 => cx.palette.fg(cx.palette.theme.pending),
            _ => cx.palette.secondary(),
        };
        let line = text::truncate_end(line, room);
        buffer.set_string(inner.x + 1, inner.y + i as u16, &line, style);
    }
}

pub fn errors(buffer: &mut Buffer, area: Rect, job: &JobView, top: usize, cx: &Context) {
    let width = area.width.saturating_sub(4).max(10);
    let most = (area.height * 2 / 3).max(4);
    let height = (job.errors.len() as u16).saturating_add(3).min(most);
    let title = format!("{} errores", job.failed);
    let inner = centered(buffer, area, (width, height), &title, cx);
    let room = usize::from(inner.width).saturating_sub(2);
    let rows = usize::from(inner.height).saturating_sub(1);
    for (i, (path, error)) in job.errors.iter().skip(top).take(rows).enumerate() {
        let error = text::sanitize(error);
        let path = cx.state.display_path(path);
        let path = text::truncate_start(&path, room.saturating_sub(text::width(&error) + 2));
        let line = format!("{path}: {error}");
        let line = text::truncate_end(&line, room);
        buffer.set_string(inner.x + 1, inner.y + i as u16, &line, Style::new());
    }
    let help = text::truncate_end("j k recorre · Esc vuelve", room).into_owned();
    let y = inner.bottom().saturating_sub(1);
    buffer.set_string(inner.x + 1, y, help, cx.palette.secondary());
}

/// One that must be read whole, in as many lines as it takes.
fn long_question(buffer: &mut Buffer, area: Rect, question: &str, cx: &Context) {
    let width = area.width.min(64);
    let room = usize::from(width).saturating_sub(4).max(1);
    let mut lines = vec![String::new()];
    for word in question.split(' ') {
        let line = lines.last_mut().expect("starts with one");
        if !line.is_empty() && text::width(line) + 1 + text::width(word) > room {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    let size = (width, lines.len() as u16 + 3);
    let inner = centered(buffer, area, size, "Confirmar", cx);
    let style = cx.palette.fg(cx.palette.theme.error);
    let rows = usize::from(inner.height).saturating_sub(1);
    for (i, line) in lines.iter().take(rows).enumerate() {
        let line = text::truncate_end(line, room);
        buffer.set_string(inner.x + 1, inner.y + i as u16, line, style);
    }
    let keys = text::truncate_end("s sí · otra tecla, no", room);
    buffer.set_string(
        inner.x + 1,
        inner.bottom() - 1,
        keys,
        cx.palette.secondary(),
    );
}

pub fn question(buffer: &mut Buffer, area: Rect, question: &Question, cx: &Context) {
    let text = cx.state.question(question);
    let width = (text::width(&text) as u16)
        .saturating_add(4)
        .clamp(34, area.width.max(34));
    let width = width.min(area.width);
    if matches!(question, Question::EmptyTrash { .. }) {
        return long_question(buffer, area, &text, cx);
    }
    let inner = centered(buffer, area, (width, 4), "Confirmar", cx);
    let room = usize::from(inner.width).saturating_sub(2);
    // The end is what warns: the path gives way.
    let shown = if text::width(&text) > room {
        let (head, tail) = text.split_at(text.rfind(" para siempre?").unwrap_or(0));
        let head = text::truncate_end(head, room.saturating_sub(text::width(tail)));
        format!("{head}{tail}")
    } else {
        text
    };
    let shown = text::truncate_end(&shown, room);
    let style = cx.palette.fg(cx.palette.theme.error);
    buffer.set_string(inner.x + 1, inner.y, &shown, style);
    let keys = text::truncate_end("s sí · otra tecla, no", room).into_owned();
    buffer.set_string(inner.x + 1, inner.y + 1, keys, cx.palette.secondary());
}
