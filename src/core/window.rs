//! The window of Claude Code inside ferruxe: whether it is shown, who gets
//! the keys, and what there is in it.

use super::State;
use crate::config::Place;

/// Claude Code in a terminal of our own.
#[derive(Debug)]
pub struct Window {
    /// Which one it is, for what comes late from another.
    pub id: u64,
    pub visible: bool,
    /// The keys are for it and not for the files.
    pub focused: bool,
}

impl Window {
    pub(super) fn new(id: u64) -> Self {
        Self {
            id,
            visible: true,
            focused: true,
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

    /// The keys are for the files again.
    pub fn focus_files(&mut self) {
        if let Some(window) = &mut self.window {
            window.focused = false;
        }
    }
}
