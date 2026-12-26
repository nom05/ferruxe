//! The window of Claude Code inside ferruxe: whether it is shown, who gets
//! the keys, and what there is in it. The terminal that it draws in is memory
//! and nothing else: what it writes comes in, and what is typed goes out.

use std::num::NonZeroU16;

use super::layout::Layout;
use super::{Effect, State};
use crate::claude::Order;
use crate::config::Place;

/// The longest text that may come for the clipboard, once decoded.
const COPY_LIMIT: usize = 1024 * 1024;
/// What it takes as it comes, and what goes before it.
const LONGEST: usize = COPY_LIMIT.div_ceil(3) * 4 + 64;

/// Claude Code in a terminal of our own.
pub struct Window {
    /// Which one it is, for what comes late from another.
    pub id: u64,
    pub visible: bool,
    /// The keys are for it and not for the files.
    pub focused: bool,
    terminal: vt100::Parser<Asked>,
    guard: Guard,
}

/// What it asks for that is not drawn. The rest is ignored: the title, the
/// bell, the links, the questions and the changes of size.
#[derive(Debug, Default)]
struct Asked {
    /// To be told whether it has the focus.
    focus: bool,
}

impl vt100::Callbacks for Asked {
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

impl State {
    /// Whether the keys are for Claude Code.
    pub fn is_in_window(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.focused)
    }

    /// Where it is wanted, if it is shown.
    pub(super) fn place_of_window(&self) -> Option<Place> {
        let shown = self.window.as_ref().is_some_and(|w| w.visible);
        shown.then_some(self.config.claude_window)
    }

    /// Columns and rows that it would have if it were opened now.
    pub fn room_for_window(&self) -> (u16, u16) {
        let mut input = self.layout_input();
        input.window = Some(self.config.claude_window);
        let window = super::layout::compute(&input).window;
        // In a terminal too small for anything, those of always.
        window.map_or((80, 24), |window| window.inner())
    }

    pub(super) fn open_window(&mut self, id: u64) {
        let size = self.room_for_window();
        self.window = Some(Window::new(id, size));
        self.effects.push(Effect::Claude(Order::Resize(size)));
    }

    pub(super) fn window_output(&mut self, id: u64, bytes: &[u8]) {
        if let Some(window) = self.window.as_mut().filter(|w| w.id == id) {
            window.feed(bytes);
        }
    }

    /// Hidden, it keeps the size that it had.
    pub(super) fn fit_window(&mut self, layout: &Layout) {
        if let (Some(place), Some(window)) = (layout.window, &mut self.window) {
            let size = place.inner();
            if size != window.size() {
                window.resize(size);
                self.effects.push(Effect::Claude(Order::Resize(size)));
            }
        }
    }

    /// The keys are for the files again.
    pub fn focus_files(&mut self) {
        if let Some(window) = &mut self.window {
            window.focused = false;
        }
    }
}
