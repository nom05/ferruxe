//! The window of Claude Code inside ferruxe: whether it is shown, who gets
//! the keys, and what there is in it. The terminal that it draws in is memory
//! and nothing else: what it writes comes in, and what is typed goes out.

use std::num::NonZeroU16;
use std::time::Duration;

use crossterm::event::KeyEvent;
use serde_json::{Value, json};

use super::layout::Layout;
use super::{Effect, Mode, Severity, State, Typed};
use crate::claude::Order;
use crate::config::{Place, View};
use crate::i18n::Text;
use crate::input::{Key, KeyCode, parse_keys, terminal};
use crate::multiplexer::Multiplexer;
use crate::ops::JobView;

/// The longest text that may come for the clipboard, once decoded.
const COPY_LIMIT: usize = 1024 * 1024;
/// What it takes as it comes, and what goes before it.
const LONGEST: usize = COPY_LIMIT.div_ceil(3) * 4 + 64;

/// What changes for longer than this is work, and not an answer to something.
const WORK: Duration = Duration::from_secs(1);
/// Without anything new for this long, it has stopped.
const PAUSE: Duration = Duration::from_secs(2);

/// What is said of it while it is hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    There,
    Working,
    Waiting,
}

/// Something that its frame says: the keys, and the text for what they do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub keys: String,
    pub does: &'static str,
    /// The way out: if there is no room, it stays alone and with this text.
    pub short: Option<&'static str>,
}

/// Claude Code in a terminal of our own.
pub struct Window {
    /// Which one it is, for what comes late from another.
    pub id: u64,
    pub visible: bool,
    /// The keys are for it and not for the files.
    pub focused: bool,
    /// The program has ended with an error. What it said last is still here.
    pub ended: bool,
    /// `<c-w>` has been typed in it, and waits for another key.
    prefix: bool,
    /// Since when it writes without a pause, and the last time.
    streak: Option<(Duration, Duration)>,
    /// It did a good while of work out of sight, and has stopped.
    waiting: bool,
    /// What the program knows of the focus.
    told: Option<bool>,
    terminal: vt100::Parser<Asked>,
    guard: Guard,
}

/// What it asks for that is not drawn. The rest is ignored: the title, the
/// bell, the links, the questions and the changes of size.
#[derive(Debug, Default)]
struct Asked {
    /// To be told whether it has the focus.
    focus: bool,
    /// To leave this in the clipboard, still in base64.
    copy: Option<Vec<u8>>,
}

impl vt100::Callbacks for Asked {
    fn copy_to_clipboard(&mut self, _: &mut vt100::Screen, _: &[u8], data: &[u8]) {
        self.copy = Some(data.to_vec());
    }

    fn unhandled_csi(
        &mut self,
        _: &mut vt100::Screen,
        first: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        end: char,
    ) {
        if first == Some(b'?') && matches!(end, 'h' | 'l') && params.contains(&&[1004][..]) {
            self.focus = end == 'h';
        }
    }
}

/// Where a sequence that carries a text is. The library keeps the text whole
/// until its end, and it may never end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Guard {
    Out,
    /// After `ESC`.
    Escape,
    /// Inside of one, with so many bytes.
    Text(usize),
    /// Inside of one that is too long.
    TooLong,
}

/// `None` if it is not base64, or if it is too long for the clipboard.
fn decoded(text: &[u8]) -> Option<Vec<u8>> {
    let end = text.iter().rposition(|b| *b != b'=').map_or(0, |at| at + 1);
    let mut out = Vec::with_capacity(end / 4 * 3 + 2);
    let (mut held, mut bits) = (0_u32, 0);
    for &byte in &text[..end] {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = held << 6 | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    // One letter alone is not a byte.
    (bits < 6 && out.len() <= COPY_LIMIT).then_some(out)
}

fn nonzero(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN)
}

impl Window {
    /// `size` is columns and rows.
    pub(super) fn new(id: u64, size: (u16, u16)) -> Self {
        let (columns, rows) = (nonzero(size.0), nonzero(size.1));
        Self {
            id,
            visible: true,
            focused: true,
            ended: false,
            prefix: false,
            streak: None,
            waiting: false,
            told: None,
            terminal: vt100::Parser::new_with_callbacks(rows, columns, 0, Asked::default()),
            guard: Guard::Out,
        }
    }

    pub fn screen(&self) -> &vt100::Screen {
        self.terminal.screen()
    }

    /// Columns and rows.
    pub fn size(&self) -> (u16, u16) {
        let (rows, columns) = self.screen().size();
        (columns.get(), rows.get())
    }

    fn resize(&mut self, (columns, rows): (u16, u16)) {
        self.terminal.set_size(nonzero(rows), nonzero(columns));
    }

    /// What the program has written, cut anywhere.
    fn feed(&mut self, bytes: &[u8]) {
        let mut from = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            self.guard = match (self.guard, byte) {
                (Guard::TooLong, 0x07 | 0x18 | 0x1a) => {
                    from = i + 1;
                    Guard::Out
                }
                (Guard::TooLong, 0x1b) => {
                    from = i;
                    Guard::Escape
                }
                (Guard::TooLong, _) => Guard::TooLong,
                (_, 0x1b) => Guard::Escape,
                (_, 0x18 | 0x1a) | (Guard::Text(_), 0x07) => Guard::Out,
                (Guard::Escape, b']') => Guard::Text(0),
                // Control characters do not end the sequence.
                (Guard::Escape, ..0x20 | 0x7f) => Guard::Escape,
                (Guard::Text(LONGEST), _) => {
                    self.terminal.process(&bytes[from..i]);
                    // Cancelled, as if the program had changed its mind.
                    self.terminal.process(&[0x18]);
                    Guard::TooLong
                }
                (Guard::Text(n), _) => Guard::Text(n + 1),
                (Guard::Out | Guard::Escape, _) => Guard::Out,
            };
        }
        if self.guard != Guard::TooLong {
            self.terminal.process(&bytes[from..]);
        }
    }
}

impl Window {
    /// The terminal has new things in it.
    fn stirred(&mut self, now: Duration) {
        self.streak = Some(match self.streak {
            Some((start, last)) if now < last + PAUSE => (start, now),
            _ => (now, now),
        });
    }

    /// Looks at how long it has been still.
    fn tick(&mut self, now: Duration) {
        if let Some((start, last)) = self.streak
            && now >= last + PAUSE
        {
            self.streak = None;
            self.waiting |= !self.visible && last > start + WORK;
        }
    }

    /// To be told of the focus, if it has asked and it is not what it knows.
    fn news_of_focus(&mut self) -> Option<Vec<u8>> {
        if !self.terminal.callbacks().focus {
            self.told = None;
            return None;
        }
        let news = self.focused;
        (self.told.replace(news) != Some(news)).then(|| {
            let end = if news { "I" } else { "O" };
            format!("\x1b[{end}").into_bytes()
        })
    }
}

impl State {
    /// Whether the keys are for Claude Code.
    pub fn is_in_window(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.focused)
    }

    fn is_window_visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    fn floats(&self) -> bool {
        self.layout().window.is_some_and(|w| w.floats)
    }

    /// Where it is wanted, if it is shown.
    pub(super) fn place_of_window(&self) -> Option<Place> {
        self.is_window_visible().then(|| self.wanted_place())
    }

    fn wanted_place(&self) -> Place {
        self.placing.unwrap_or(self.config.claude_window)
    }

    /// Columns and rows that it would have if it were opened now.
    pub fn room_for_window(&self) -> (u16, u16) {
        let mut input = self.layout_input();
        input.window = Some(self.wanted_place());
        let window = super::layout::compute(&input).window;
        // In a terminal too small for anything, those of always.
        window.map_or((80, 24), |window| window.inner())
    }

    pub(super) fn open_window(&mut self, id: u64) {
        let size = self.room_for_window();
        let mut window = Window::new(id, size);
        // Whoever has gone on with the files is not taken away from them.
        let before = self.opening.take();
        window.focused = before.is_none_or(|before| before == self.pushed);
        if let Some(visible) = self.returning.take() {
            window.focused = false;
            window.visible = visible;
        }
        self.window = Some(window);
        self.effects.push(Effect::Claude(Order::Resize(size)));
    }

    pub(super) fn window_output(&mut self, id: u64, bytes: &[u8]) {
        let now = self.aside.now;
        if let Some(window) = self.window.as_mut().filter(|w| w.id == id) {
            window.feed(bytes);
            window.stirred(now);
            let copy = window.terminal.callbacks_mut().copy.take();
            // Out of sight it has no reason to touch it.
            if let Some(text) = copy.filter(|_| window.focused).and_then(|c| decoded(&c))
                && !text.is_empty()
            {
                self.effects.push(Effect::Clipboard(text));
            }
        }
    }

    /// If it ended well there is nothing else to see.
    pub(super) fn window_ended(&mut self, id: u64, well: bool) {
        let Some(window) = self.window.as_mut().filter(|w| w.id == id) else {
            return;
        };
        window.ended = true;
        window.prefix = false;
        window.streak = None;
        // Nobody has read why.
        window.waiting = !window.visible;
        self.forget_claude();
        if well {
            self.drop_window();
        }
    }

    fn drop_window(&mut self) {
        if self.is_in_window() {
            self.focus_files();
        }
        self.window = None;
    }

    /// Whoever was to open it could not even begin.
    pub fn not_opening(&mut self) {
        self.opening = None;
        self.returning = None;
    }

    /// Whether it is at work, or about to be.
    fn is_window_busy(&self) -> bool {
        let works = |w: &Window| {
            let long = |(start, last): (Duration, Duration)| last > start + WORK;
            !w.ended && w.streak.is_some_and(long)
        };
        self.opening.is_some() || self.window.as_ref().is_some_and(works)
    }

    /// Goes on in a multiplexer if nothing would be cut short.
    pub(super) fn move_into(&mut self, one: Multiplexer) {
        let why = if !self.operations.is_empty() {
            "multiplexer-busy"
        } else if self.is_window_busy() {
            "multiplexer-claude-busy"
        } else if !matches!(self.mode, Mode::Normal) {
            // The user is with something else by now.
            return self.info("nothing-done");
        } else {
            return self.effects.push(Effect::Move(one));
        };
        self.insist(Severity::Error, &Text::new(why).with("name", one.name()));
    }

    /// What a key for Claude Code may change on the screen on its own. The rest
    /// is what the program writes.
    pub fn look_of_window(&self) -> Option<(bool, bool, Option<Place>)> {
        let window = self.window.as_ref().filter(|w| w.focused)?;
        Some((self.notice.is_some(), window.prefix, self.placing))
    }

    /// After every change: it knows its size and whether it has the focus.
    /// Hidden, it keeps the size that it had.
    pub(super) fn fit_window(&mut self, layout: &Layout) {
        let Some(window) = self.window.as_mut().filter(|w| !w.ended) else {
            return;
        };
        if let Some(size) = layout.window.map(|place| place.inner())
            && size != window.size()
        {
            window.resize(size);
            self.effects.push(Effect::Claude(Order::Resize(size)));
        }
        if let Some(bytes) = window.news_of_focus() {
            self.effects.push(Effect::Claude(Order::Type(bytes)));
        }
    }

    // --- Keys for it -----------------------------------------------------

    fn type_bytes(&mut self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            self.effects.push(Effect::Claude(Order::Type(bytes)));
        }
    }

    pub(super) fn type_in_window(&mut self, event: &KeyEvent) {
        if let Some(window) = &self.window {
            let application = window.screen().application_cursor();
            self.type_bytes(terminal::bytes(event, application));
            // What follows is what is typed, coming back.
            if let Some(window) = &mut self.window {
                window.streak = None;
            }
        }
    }

    /// With the focus in the window everything is for Claude Code, but for a
    /// few keys that lead out.
    pub(super) fn window_typed(&mut self, typed: Typed) {
        self.show_hints = false;
        if self.window.as_ref().is_some_and(|w| w.ended) {
            // This key closes it, and does nothing else.
            return self.drop_window();
        }
        // A mistake is told until one is back.
        if !matches!(self.notice, Some((Severity::Error, _))) {
            self.notice = None;
        }
        let (key, event) = match typed {
            Typed::Key(key, event) => (key, event),
            Typed::Paste(text) => return self.type_bytes(terminal::pasted(&text)),
            // What is left of a binding was for the files.
            Typed::Bound(_) => return,
        };
        let Some(window) = &mut self.window else {
            return;
        };
        if std::mem::take(&mut window.prefix) {
            return self.window_command(key);
        }
        if key == self.config.claude_toggle {
            self.toggle_window();
        } else if key == Key::ctrl('w') {
            window.prefix = true;
        } else if key == Key::ctrl('z') {
            self.warn("window-no-suspend");
        } else {
            self.type_in_window(&event);
        }
    }

    /// After `<c-w>`.
    fn window_command(&mut self, key: Key) {
        let layout = self.layout();
        let dual = self.current_tab().view == View::Dual;
        let shows = |pane| dual && layout.panes.iter().any(|(p, _)| *p == pane);
        let above = layout.window.is_some_and(|w| !w.floats);
        match (key.code, key.ctrl) {
            _ if key.alt => {}
            (KeyCode::Char('h'), false) => self.leave_window(shows(0).then_some(0)),
            (KeyCode::Char('k'), false) => {
                self.leave_window((above && shows(1)).then_some(1));
            }
            (KeyCode::Char('w'), _) => self.leave_window(None),
            (KeyCode::Char('f'), false) => self.move_window(),
            (KeyCode::Char('.'), false) => self.type_bytes(vec![0x17]),
            _ => {}
        }
    }

    /// Back to a pane, or to the last one.
    fn leave_window(&mut self, pane: Option<usize>) {
        if self.floats() {
            // It would cover the files.
            self.hide_window();
        } else {
            self.focus_files();
        }
        if let Some(pane) = pane {
            self.focus(pane);
        }
    }

    /// The keys are for the files again. The user has just arrived, and Claude
    /// does not move anything yet.
    fn focus_files(&mut self) {
        if let Some(window) = &mut self.window {
            window.focused = false;
        }
        self.noticed_user();
        self.yield_to_user();
    }

    fn hide_window(&mut self) {
        self.focus_files();
        if let Some(window) = &mut self.window {
            window.visible = false;
        }
    }

    // --- Keys of the files -----------------------------------------------

    /// Shows it with the focus, or hides it.
    pub(super) fn toggle_window(&mut self) {
        if self.is_window_visible() {
            if self.window.as_ref().is_some_and(|w| w.ended) {
                self.drop_window();
            } else {
                self.hide_window();
            }
        } else if !self.show_window() {
            self.no_window();
        }
    }

    /// Says whether there was one.
    pub(super) fn show_window(&mut self) -> bool {
        let Some(window) = &mut self.window else {
            return false;
        };
        window.visible = true;
        window.focused = true;
        window.waiting = false;
        true
    }

    fn no_window(&mut self) {
        self.info(if self.config.claude_open.is_some() {
            "window-elsewhere"
        } else {
            "window-none"
        });
    }

    /// Whether it is on the screen. If not, how to have it is told.
    fn needs_window(&mut self) -> bool {
        let visible = self.is_window_visible();
        if self.window.is_none() {
            self.no_window();
        } else if !visible {
            let key = self.label_of_toggle();
            self.info(Text::new("window-hidden").with("key", key));
        }
        visible
    }

    pub(super) fn focus_window(&mut self) {
        if self.needs_window() {
            self.show_window();
        }
    }

    /// To the pane at the right or, if there is none, to Claude. In Miller the
    /// fixed window is what is at the right.
    pub(super) fn pane_right(&mut self) {
        let tab = self.current_tab();
        let last = match tab.view {
            View::Miller if !self.floats() => true,
            _ => tab.active == 1,
        };
        if last && self.is_window_visible() {
            self.show_window();
            return;
        }
        if matches!(self.mode, Mode::Visual) && self.current_tab().active == 0 {
            self.leave_visual();
        }
        self.focus(1);
    }

    /// From the right to floating, or the other way round.
    pub(super) fn move_window(&mut self) {
        if !self.needs_window() {
            return;
        }
        let floated = self.floats();
        self.placing = Some(if floated { Place::Panel } else { Place::Float });
        if floated && self.floats() {
            self.warn(if self.current_tab().view == View::Single {
                "window-one-pane"
            } else {
                "window-no-room"
            });
        }
    }

    pub(super) fn pasted(&mut self, text: &str) {
        if !self.is_typing() {
            return self.warn("app-paste-ignored");
        }
        for c in text.chars().rev().filter(|c| !c.is_control()) {
            let key = Key::char(c);
            let typed = Typed::Key(key, terminal::event(key));
            self.typeahead.push_front(typed);
        }
    }

    // --- What the screen needs -------------------------------------------

    /// The keys of a command that is half typed.
    pub fn pending_keys(&self) -> String {
        match &self.window {
            Some(window) if window.focused && window.prefix => Key::ctrl('w').to_string(),
            Some(window) if window.focused => String::new(),
            _ => self.parser.pending(),
        }
    }

    /// Keys for people, with the names that are on them.
    fn label(&self, keys: &[Key]) -> String {
        let shift = self.catalog().get("key-shift");
        let labels: Vec<String> = keys.iter().map(|key| key.label(&shift)).collect();
        labels.join(" ")
    }

    pub(super) fn tick_window(&mut self) {
        let now = self.aside.now;
        if let Some(window) = &mut self.window {
            window.tick(now);
        }
    }

    /// When what is said of it may change on its own.
    pub(super) fn window_deadline(&self) -> Option<Duration> {
        let window = self.window.as_ref().filter(|w| !w.visible)?;
        window.streak.map(|(_, last)| last + PAUSE)
    }

    /// `None` if it can be seen, or is not there.
    pub fn sign(&self) -> Option<Sign> {
        let window = self.window.as_ref().filter(|w| !w.visible)?;
        let works = |(start, last): (Duration, Duration)| last > start + WORK;
        Some(if window.streak.is_some_and(works) {
            Sign::Working
        } else if window.waiting {
            Sign::Waiting
        } else {
            Sign::There
        })
    }

    /// The keys that the frame of the window says.
    pub fn hints_of_window(&self) -> Vec<Hint> {
        let Some(window) = &self.window else {
            return Vec::new();
        };
        let hint = |keys: String, does, short| Hint { keys, does, short };
        let toggle = |does, short| hint(self.label_of_toggle(), does, Some(short));
        let ctrl_w = |c| self.label(&[Key::ctrl('w'), Key::char(c)]);
        if window.ended && window.focused {
            return vec![hint(
                String::new(),
                "window-any-key",
                Some("window-any-key"),
            )];
        }
        let mut hints = Vec::new();
        if window.ended {
            hints.push(toggle("window-close", "window-close"));
        } else if self.floats() {
            hints.push(toggle("window-hide-back", "window-hide"));
            hints.push(hint(ctrl_w('f'), "window-fix", None));
        } else {
            if window.focused {
                hints.push(hint(ctrl_w('h'), "window-files", None));
            } else if let Some(keys) = self.way_in() {
                hints.push(hint(keys, "window-enter", None));
            }
            hints.push(toggle("window-hide", "window-hide"));
        }
        hints
    }

    /// For Claude: where its window is, and how this user leaves it.
    pub(super) fn window_for_claude(&self) -> Value {
        let Some(window) = &self.window else {
            return json!({ "place": "outside" });
        };
        let mut input = self.layout_input();
        input.window = Some(self.wanted_place());
        let floats = super::layout::compute(&input)
            .window
            .is_some_and(|w| w.floats);
        let hide = self.label_of_toggle();
        let leave = if floats {
            hide.clone()
        } else {
            self.label(&[Key::ctrl('w'), Key::char('h')])
        };
        json!({
            "place": if floats { "float" } else { "panel" },
            "visible": window.visible,
            "keys": { "to_the_files": leave, "hide": hide },
        })
    }

    /// Whether what is below the window cannot be seen well.
    pub fn is_covered(&self) -> bool {
        self.is_window_visible() && self.floats()
    }

    /// What this user presses to go to the fixed window.
    fn way_in(&self) -> Option<String> {
        let tab = self.current_tab();
        let goes_right = tab.view == View::Miller || tab.active == 1;
        let factory = if goes_right { "<c-w>l" } else { "<c-w>b" };
        let (keys, _) = self.config.normal.leading_to(factory)?;
        Some(self.label(&parse_keys(&keys).ok()?))
    }

    pub fn label_of_toggle(&self) -> String {
        self.label(&[self.config.claude_toggle])
    }

    /// With the keys for Claude, something of the files that waits for the
    /// user, and how to go there.
    pub fn asks_from_afar(&self) -> Option<Text> {
        let asks = matches!(
            self.mode,
            Mode::Confirm(_) | Mode::Conflict { .. } | Mode::Errors { .. }
        );
        let waits = |job: &JobView| self.next_conflict(job).is_some();
        // One that was left for later does not hide what else there is to say.
        let waiting = self.notice.is_none() && self.jobs.iter().any(waits);
        if !self.is_in_window() || !(asks || waiting) {
            return None;
        }
        let key = if self.floats() {
            self.label_of_toggle()
        } else {
            self.label(&[Key::ctrl('w'), Key::char('h')])
        };
        Some(Text::new("window-asks").with("key", key))
    }
}
