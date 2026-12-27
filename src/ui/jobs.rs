//! The operations panel and the windows that belong to it.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::popup::centered;
use super::{Context, decimal_size, framed};
use crate::core::{CHOICES, COMPARE, Mode, Question};
use crate::i18n::Text;
use crate::ops::{Conflict, JobState, JobView, Stat};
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
fn heading(job: &JobView, cx: &Context) -> (String, String) {
    let id = match job.state {
        JobState::Queued => "state-queued",
        JobState::Running => {
            let part = |name| cx.state.catalog().attribute(&job.title, name);
            if let (Some(doing), Some(rest)) = (part("doing"), part("rest")) {
                return (doing, rest);
            }
            "state-running"
        }
        JobState::Paused => "state-paused",
        JobState::Waiting => "state-waiting",
        JobState::Syncing => "state-syncing",
        JobState::Done => "state-done",
        JobState::Failed => "state-failed",
        JobState::Cancelled => "state-cancelled",
    };
    (cx.get(id), cx.words(&job.title))
}

fn details(job: &JobView, width: usize, cx: &Context) -> String {
    let p = &job.progress;
    let mut parts = Vec::new();
    if !job.conflicts.is_empty() {
        parts.push(cx.words(&Text::new("jobs-to-resolve").with("n", job.conflicts.len())));
    }
    if job.failed > 0 {
        parts.push(cx.words(&Text::new("jobs-errors").with("n", job.failed)));
    }
    if job.state == JobState::Syncing {
        parts.push(cx.get("jobs-syncing"));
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
            parts.push(cx.words(&Text::new("jobs-counting").with("done", done)));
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
    let inner = framed(buffer, area, &cx.get("jobs-title"), focused, cx);
    let rows = usize::from(inner.height);
    let top = (state.job_cursor + 1).saturating_sub(rows);
    let hidden = state.jobs.len().saturating_sub(rows);
    if hidden > 0 {
        let more = cx.words(&Text::new("jobs-more").with("n", hidden));
        let more = format!(" {more} ");
        let x = area.right().saturating_sub(text::width(&more) as u16 + 2);
        buffer.set_string(x, area.y, more, cx.palette.secondary());
    }
    for (row, job) in state.jobs.iter().enumerate().skip(top).take(rows) {
        let y = inner.y + (row - top) as u16;
        if focused && row == state.job_cursor {
            let line = Rect::new(inner.x, y, inner.width, 1);
            buffer.set_style(line, cx.palette.cursor(true));
        }
        let (label, title) = heading(job, cx);
        let color = match job.state {
            JobState::Failed => cx.palette.theme.error,
            JobState::Done => cx.palette.theme.mode_normal,
            _ => cx.palette.theme.pending,
        };
        let style = cx.palette.fg(color).add_modifier(Modifier::BOLD);
        buffer.set_string(inner.x + 1, y, format!("{label:<11}"), style);
        let width = usize::from(inner.width);
        let room = width.saturating_sub(14);
        let right = details(job, width, cx);
        let right = text::truncate_end(&right, room);
        let at = width.saturating_sub(text::width(&right) + 1);
        let title = text::truncate_end(&title, at.saturating_sub(15));
        buffer.set_string(inner.x + 13, y, &title, Style::new());
        buffer.set_string(inner.x + at as u16, y, &right, cx.palette.secondary());
    }
}

fn side(stat: &Stat, cx: &Context) -> String {
    let size = if stat.is_dir() {
        cx.get("conflict-directory")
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
    let inner = centered(
        buffer,
        area,
        (width, 9),
        &cx.words(&Text::new("conflict-title").with("name", title)),
        cx,
    );
    let options: Vec<String> = CHOICES
        .into_iter()
        .filter(|(choice, _)| conflict.allows(*choice))
        .map(|(_, id)| id)
        .chain((!conflict.same_file()).then_some(COMPARE))
        .map(|id| {
            let key = cx.state.catalog().key(id).unwrap_or(' ');
            format!("{key} {}", cx.get(id))
        })
        .collect();
    let newer = |a: &Stat, b: &Stat| {
        if a.mtime > b.mtime {
            format!("  {}", cx.get("conflict-newer"))
        } else {
            String::new()
        }
    };
    let (source, target) = (&conflict.source, &conflict.target);
    let heads = [cx.get("conflict-new"), cx.get("conflict-old")];
    let indent = heads.iter().map(|h| text::width(h)).max().unwrap_or(0) + 1;
    let half = options.len().div_ceil(2);
    let lines = [
        format!(
            "{:<indent$}{}",
            heads[0],
            cx.state
                .display_path(conflict.origin.as_ref().unwrap_or(&conflict.from))
        ),
        format!(
            "{:indent$}{}{}",
            "",
            side(source, cx),
            newer(source, target)
        ),
        format!(
            "{:<indent$}{}",
            heads[1],
            cx.state.display_path(&conflict.to)
        ),
        format!(
            "{:indent$}{}{}",
            "",
            side(target, cx),
            newer(target, source)
        ),
        options[..half].join(" · "),
        options[half..].join(" · "),
        cx.get("conflict-help"),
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
    let title = cx.words(&Text::new("jobs-errors").with("n", job.failed));
    let inner = centered(buffer, area, (width, height), &title, cx);
    let room = usize::from(inner.width).saturating_sub(2);
    let rows = usize::from(inner.height).saturating_sub(1);
    for (i, (path, error)) in job.errors.iter().skip(top).take(rows).enumerate() {
        let error = cx.words(error);
        let path = cx.state.display_path(path);
        let path = text::truncate_start(&path, room.saturating_sub(text::width(&error) + 2));
        let line = format!("{path}: {error}");
        let line = text::truncate_end(&line, room);
        buffer.set_string(inner.x + 1, inner.y + i as u16, &line, Style::new());
    }
    let help = text::truncate_end(&cx.get("errors-help"), room).into_owned();
    let y = inner.bottom().saturating_sub(1);
    buffer.set_string(inner.x + 1, y, help, cx.palette.secondary());
}

/// The key that says yes, and that any other says no.
fn answers(cx: &Context) -> String {
    let yes = cx.state.catalog().key("confirm-yes").unwrap_or('y');
    cx.words(&Text::new("confirm-yes").with("key", yes))
}

/// In as many lines as it takes: the end is what warns.
pub fn wrapped(text: &str, room: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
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
    lines
}

pub fn question(buffer: &mut Buffer, area: Rect, question: &Question, cx: &Context) {
    // In one line if it fits. If not, a long name gives way.
    let mut most = usize::from(area.width.saturating_sub(4)).max(1);
    let mut text = cx.words(&cx.state.question(question, usize::MAX));
    if text::width(&text) > most {
        most = most.min(60);
        text = cx.words(&cx.state.question(question, most / 2));
    }
    let title = cx.get("confirm");
    let keys = answers(cx);
    let lines = wrapped(&text, most);
    let widest = lines.iter().chain([&keys]).map(|l| text::width(l)).max();
    let width = (widest.unwrap_or(0) as u16 + 4).max(34).min(area.width);
    let size = (width, lines.len() as u16 + 3);
    let inner = centered(buffer, area, size, &title, cx);
    let room = usize::from(inner.width).saturating_sub(2);
    let style = cx.palette.fg(cx.palette.theme.error);
    let rows = usize::from(inner.height).saturating_sub(1);
    for (i, line) in lines.iter().take(rows).enumerate() {
        let line = text::truncate_end(line, room);
        buffer.set_string(inner.x + 1, inner.y + i as u16, line, style);
    }
    let keys = text::truncate_end(&keys, room);
    let y = inner.bottom().saturating_sub(1);
    buffer.set_string(inner.x + 1, y, keys, cx.palette.secondary());
}
