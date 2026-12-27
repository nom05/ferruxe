//! Draws the state. It never changes it.

mod finder;
mod icons;
mod jobs;
mod lines;
mod list;
mod palette;
mod popup;
mod preview;
mod window;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Widget};

use crate::config::Icons;
use crate::core::{Mode, Severity, Sign, State, layout};
use crate::fs::Entry;
use crate::i18n::Text;
use crate::text;
pub use palette::{Depth, Palette};

/// What the terminal and the system decide about the drawing.
pub struct Screen {
    pub depth: Depth,
    pub zone: TimeZone,
}

struct Context<'a> {
    state: &'a State,
    palette: Palette<'a>,
    zone: &'a TimeZone,
}

impl Context<'_> {
    fn words(&self, text: &Text) -> String {
        self.state.catalog().text(text)
    }

    fn get(&self, id: &'static str) -> String {
        self.state.catalog().get(id)
    }

    fn time(&self, mtime: (i64, u32)) -> String {
        Timestamp::new(mtime.0, mtime.1 as i32)
            .ok()
            .and_then(|t| {
                let time = t.to_zoned_datetime(self.zone.clone());
                jiff::fmt::strtime::format(&self.state.config.time_format, &time).ok()
            })
            .unwrap_or_else(|| "?".into())
    }

    /// The icon with the space after it, and the color of the name.
    fn look(&self, entry: &Entry) -> (String, Style) {
        let (icon, color) = icons::look(
            entry,
            self.state.config.icons,
            &self.state.config.icon_set,
            self.palette.theme,
        );
        let icon = icon.map_or(String::new(), |c| format!("{c} "));
        (icon, self.palette.fg(color))
    }

    fn icon_width(&self) -> usize {
        if self.state.config.icons == Icons::None {
            0
        } else {
            2
        }
    }
}

fn rect(r: layout::Rect) -> Rect {
    Rect::new(r.x, r.y, r.width, r.height)
}

pub fn draw(frame: &mut Frame, state: &State, screen: &Screen) {
    let context = Context {
        state,
        palette: Palette::new(&state.theme, screen.depth),
        zone: &screen.zone,
    };
    let area = frame.area();
    let cursor = render(frame.buffer_mut(), area, &context);
    if let Some(position) = cursor {
        frame.set_cursor_position(position);
    }
}

fn render(buffer: &mut Buffer, area: Rect, cx: &Context) -> Option<(u16, u16)> {
    let state = cx.state;
    buffer.set_style(area, cx.palette.base());
    // The size the state knows may lag behind the real one by an event.
    let layout = state.layout();
    let fits = state.size.0 <= area.width && state.size.1 <= area.height;
    if layout.too_small || !fits {
        let text = Text::new("too-small")
            .with("width", usize::from(layout::MIN_WIDTH))
            .with("height", usize::from(layout::MIN_HEIGHT));
        let text = cx.words(&text);
        let text = text::truncate_end(&text, usize::from(area.width));
        if area.height > 0 {
            buffer.set_string(area.x, area.y, &text, Style::new());
        }
        return None;
    }

    tab_bar(buffer, area, cx);
    if let Some(r) = layout.parent {
        list::parent(buffer, rect(r), cx);
    }
    let tab = state.current_tab();
    let mut typing = None;
    for (i, r) in &layout.panes {
        let active = *i == tab.active && !state.is_in_window();
        let at = list::pane(buffer, rect(*r), &tab.panes[*i], active, cx);
        typing = typing.or(at);
    }
    if let Some(r) = layout.jobs {
        jobs::panel(buffer, rect(r), cx);
    }
    if let Some(r) = layout.preview {
        preview::render(buffer, rect(r), cx);
    }
    status(buffer, Rect::new(0, area.height - 2, area.width, 1), cx);
    let cursor = message(buffer, Rect::new(0, area.height - 1, area.width, 1), cx);

    let claude = layout.window.zip(state.window.as_ref());
    // Without the focus, a question goes over it.
    if let Some((place, claude)) = claude.filter(|(_, w)| !w.focused) {
        window::render(buffer, area, place, claude, cx);
    }
    insistence(buffer, area, cx);
    if state.show_hints {
        popup::hints(buffer, area, cx);
    }
    match &state.mode {
        Mode::Menu(menu) => popup::sort(buffer, area, menu, cx),
        Mode::Mind(menu) => popup::mind(buffer, area, menu.pick, cx),
        Mode::List {
            title,
            lines,
            cursor,
            ..
        } => lines::list(buffer, area, title, lines, *cursor, cx),
        Mode::Find(find) => {
            let body = Rect::new(area.x, area.y + 1, area.width, area.height - 3);
            finder::render(buffer, body, find, cx);
        }
        Mode::Command(command) => {
            if let Some(completion) = &command.completion {
                lines::completion(buffer, area, completion, cx);
            }
        }
        Mode::Programs {
            path,
            choices,
            cursor,
        } => {
            let name = text::display_name(path.file_name().unwrap_or_default());
            let labels: Vec<String> = choices.iter().map(|c| lines::program(c, cx)).collect();
            lines::list(buffer, area, &name, &labels, *cursor, cx);
        }
        Mode::Confirm(question) => jobs::question(buffer, area, question, cx),
        Mode::Conflict { conflict, .. } => jobs::conflict(buffer, area, conflict, cx),
        Mode::Errors { job, top } => {
            if let Some(job) = state.job(*job) {
                jobs::errors(buffer, area, job, *top, cx);
            }
        }
        _ => {}
    }
    if let Some((place, claude)) = claude.filter(|(_, w)| w.focused) {
        return window::render(buffer, area, place, claude, cx);
    }
    cursor.or(typing)
}

fn framed(buffer: &mut Buffer, area: Rect, title: &str, active: bool, cx: &Context) -> Rect {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(cx.palette.frame(active));
    let inner = block.inner(area);
    block.render(area, buffer);
    let room = usize::from(area.width.saturating_sub(4));
    if room > 0 && !title.is_empty() {
        let style = if active {
            cx.palette.frame(true).add_modifier(Modifier::BOLD)
        } else {
            cx.palette.secondary()
        };
        buffer.set_string(area.x + 1, area.y, format!(" {title} "), style);
    }
    inner
}

fn title_room(area: Rect) -> usize {
    usize::from(area.width.saturating_sub(4))
}

fn tab_bar(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let state = cx.state;
    let mut right = String::new();
    if let Some(info) = &state.pane().info {
        let free = Text::new("free-space")
            .with("kind", info.kind.as_str())
            .with("size", decimal_size(info.free));
        right = format!("{} ", cx.words(&free));
    }
    let labels: Vec<String> = (0..state.tabs.len())
        .map(|i| {
            let title = state.tab_title(i);
            let title = text::truncate_end(&title, 24);
            if i == state.tab {
                format!("[{} {title}]", i + 1)
            } else {
                format!(" {} {title} ", i + 1)
            }
        })
        .collect();
    let width = usize::from(area.width);
    if state.tabs.len() > 1 && text::width(&right) > width / 3 {
        right.clear();
    }
    let (style, mut sign) = sign(cx);
    if !sign.is_empty() {
        // The tab where one is has its place, and the key too.
        let tab = text::width(&labels[state.tab]) + 2;
        let show = format!(" {}", cx.get("window-show"));
        if tab + text::width(&sign) + text::width(&show) + 2 + text::width(&right) > width {
            right.clear();
        }
        if tab + text::width(&sign) + text::width(&show) + 2 <= width {
            sign.push_str(&show);
        }
        sign = format!(" {sign} ");
    }
    let taken = text::width(&sign) + text::width(&right) + usize::from(!right.is_empty());
    let room = width.saturating_sub(taken).saturating_sub(1);
    // Leave out tabs on the left until the current one fits.
    let until = |from: usize| -> usize {
        labels[from..=state.tab]
            .iter()
            .map(|l| text::width(l) + 1)
            .sum()
    };
    let mut first = 0;
    while first < state.tab && until(first) > room {
        first += 1;
    }
    let mut x = 1;
    for (i, label) in labels.iter().enumerate().skip(first) {
        let left = room.saturating_sub(x);
        if left < 4 {
            break;
        }
        let label = text::truncate_end(label, left);
        let style = if i == state.tab {
            cx.palette.frame(true).add_modifier(Modifier::BOLD)
        } else {
            cx.palette.secondary()
        };
        buffer.set_string(area.x + x as u16, area.y, &label, style);
        x += text::width(&label) + 1;
    }
    let at = width - text::width(&right).min(width);
    buffer.set_string(area.x + at as u16, area.y, &right, cx.palette.secondary());
    let at = width.saturating_sub(taken);
    buffer.set_stringn(area.x + at as u16, area.y, &sign, width - at, style);
}

/// What is said of Claude while its window is hidden, but for the last word.
fn sign(cx: &Context) -> (Style, String) {
    let bold = cx.palette.frame(true).add_modifier(Modifier::BOLD);
    let (style, what) = match cx.state.sign() {
        None => return (bold, String::new()),
        Some(Sign::There) => (bold, "Claude".into()),
        Some(Sign::Working) => (bold, cx.get("window-working")),
        Some(Sign::Waiting) => {
            let color = cx.palette.theme.pending;
            (cx.palette.badge(color), cx.get("window-waiting"))
        }
    };
    (style, format!("{what}  {}", cx.state.label_of_toggle()))
}

/// Disk space, in powers of 1000 as disks are sold.
fn decimal_size(bytes: u64) -> String {
    let units = ["B", "kB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 999.5 && unit + 1 < units.len() {
        value /= 1000.0;
        unit += 1;
    }
    if value < 10.0 && unit > 0 {
        format!("{value:.1} {}", units[unit])
    } else {
        format!("{value:.0} {}", units[unit])
    }
}

fn status(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let state = cx.state;
    let theme = cx.palette.theme;
    let pane = state.pane();
    buffer.set_style(area, cx.palette.bar());
    let (mode, color) = match &state.mode {
        _ if state.is_in_window() => ("mode-claude", theme.mode_search),
        Mode::Normal => ("mode-normal", theme.mode_normal),
        Mode::Visual => ("mode-visual", theme.mode_visual),
        Mode::Filter { .. } => ("mode-filter", theme.mode_search),
        Mode::Menu(_) | Mode::Mind(_) | Mode::List { .. } | Mode::Programs { .. } => {
            ("mode-menu", theme.mode_search)
        }
        Mode::Command(_) => ("mode-command", theme.mode_search),
        Mode::Find(_) => ("mode-find", theme.mode_search),
        Mode::Rename(_) | Mode::MakeDir { .. } => ("mode-insert", theme.mode_search),
        Mode::Confirm(_) | Mode::Conflict { .. } => ("mode-question", theme.pending),
        Mode::Jobs { .. } | Mode::Errors { .. } => ("mode-jobs", theme.pending),
        Mode::Comparing { .. } => ("mode-comparing", theme.mode_search),
    };

    let mut right = String::new();
    // It is said above while it is hidden.
    if state.has_claude() && state.sign().is_none() {
        right.push_str("Claude  ");
    }
    if pane.is_navigating() {
        right.push_str(&cx.get("loading"));
        right.push_str("  ");
    }
    if let Some((a, b)) = pane.selection() {
        let selected = Text::new("selected").with("n", b - a + 1);
        right.push_str(&format!("{}  ", cx.words(&selected)));
    }
    if !pane.marked.is_empty() {
        let marked = Text::new("marked").with("n", pane.marked.len());
        right.push_str(&format!("{}  ", cx.words(&marked)));
    }
    if !pane.filter.is_empty() {
        let filter = text::sanitize(pane.filter.text());
        right.push_str(&format!("={}  ", text::truncate_end(&filter, 20)));
    }
    let position = if pane.is_empty() { 0 } else { pane.cursor + 1 };
    let arrow = if pane.sort.reverse { '↓' } else { '↑' };
    right.push_str(&format!(
        "{position}/{}  {} {arrow} ",
        pane.len(),
        cx.get(pane.sort.key.label())
    ));

    let width = usize::from(area.width);
    let badge = format!(" {} ", cx.get(mode));
    buffer.set_string(area.x, area.y, &badge, cx.palette.badge(color));
    let start = text::width(&badge) + 1;
    let right = text::truncate_end(&right, width.saturating_sub(start)).into_owned();
    let right_at = width - text::width(&right);

    let mut spans = Vec::new();
    if let Some(entry) = pane.current() {
        let (_, style) = cx.look(entry);
        let name = text::display_name(&entry.name);
        let room = right_at.saturating_sub(start + 1);
        spans.push(Span::styled(
            text::truncate_name(&name, room).into_owned(),
            style,
        ));
        let mut details = String::new();
        if let Some(link) = &entry.link {
            let target = link.target.to_string_lossy();
            details.push_str(&format!(" → {}", text::sanitize(&target)));
        }
        let size = state
            .dir_sizes
            .get(&pane.path_of(entry))
            .copied()
            .unwrap_or(entry.size);
        details.push_str(&format!(
            "  {}  {}:{}  {}",
            text::permissions(entry.mode),
            state.users.user(entry.uid),
            state.users.group(entry.gid),
            text::human_size(size)
        ));
        spans.push(Span::styled(details, cx.palette.secondary()));
    }
    let room = right_at.saturating_sub(start + 1) as u16;
    buffer.set_line(area.x + start as u16, area.y, &Line::from(spans), room);
    buffer.set_string(
        area.x + right_at as u16,
        area.y,
        &right,
        cx.palette.secondary(),
    );
}

/// The last line: messages or what is being typed, and the pending command.
/// A notice that is to be read whole, over what there is at the bottom.
fn insistence(buffer: &mut Buffer, area: Rect, cx: &Context) {
    let Some((severity, notice)) = cx.state.notice.as_ref().filter(|_| cx.state.insists) else {
        return;
    };
    let lines = jobs::wrapped(&text::sanitize(notice), usize::from(area.width) - 2);
    let rows = (lines.len() as u16).min(area.height);
    let place = Rect::new(area.x, area.bottom() - rows, area.width, rows);
    Clear.render(place, buffer);
    buffer.set_style(place, cx.palette.base());
    for (row, line) in place.rows().zip(&lines) {
        let line = text::truncate_end(line, usize::from(area.width) - 2);
        buffer.set_string(row.x + 1, row.y, &line, notice_style(*severity, cx));
    }
}

fn notice_style(severity: Severity, cx: &Context) -> Style {
    match severity {
        Severity::Info => cx.palette.secondary(),
        Severity::Warning => cx.palette.fg(cx.palette.theme.pending),
        Severity::Error => cx.palette.fg(cx.palette.theme.error),
    }
}

fn message(buffer: &mut Buffer, area: Rect, cx: &Context) -> Option<(u16, u16)> {
    let state = cx.state;
    let width = usize::from(area.width);
    // A complaint about what was typed goes over it until the next key.
    if matches!(state.mode, Mode::Comparing { .. }) {
        let text = cx.get("comparing");
        buffer.set_string(area.x + 1, area.y, text, cx.palette.secondary());
        return None;
    }
    let afar = state.asks_from_afar();
    let typed = state.typed_line();
    let typed = typed.filter(|_| state.notice.is_none() && afar.is_none());
    if let Some((label, before, after)) = typed {
        let before = format!("{label}{}", text::sanitize(before));
        let room = width.saturating_sub(1);
        let shown = text::truncate_start(&before, room);
        buffer.set_string(area.x, area.y, &shown, Style::new());
        let at = text::width(&shown);
        let after = text::sanitize(after);
        let (after, _) = text::fit(&after, width - at);
        buffer.set_string(area.x + at as u16, area.y, after, Style::new());
        return Some((area.x + at as u16, area.y));
    }
    let pending = text::truncate_start(&state.pending_keys(), width / 3).into_owned();
    let pending_at = width.saturating_sub(text::width(&pending) + 1);
    let style = cx
        .palette
        .fg(cx.palette.theme.pending)
        .add_modifier(Modifier::BOLD);
    buffer.set_string(area.x + pending_at as u16, area.y, &pending, style);
    if let Some(text) = afar {
        let text = cx.words(&text);
        let text = text::truncate_end(&text, pending_at.saturating_sub(2));
        buffer.set_string(area.x + 1, area.y, &text, style);
    } else if let Some((severity, notice)) = &state.notice {
        let style = notice_style(*severity, cx);
        let notice = text::sanitize(notice);
        let notice = text::truncate_end(&notice, pending_at.saturating_sub(2));
        buffer.set_string(area.x + 1, area.y, &notice, style);
    }
    None
}
