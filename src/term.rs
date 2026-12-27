//! The terminal: taken on start, given back however the program ends.

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, IsTerminal, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::cursor::Show;
use crossterm::event::{
    DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind, KeyboardEnhancementFlags,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{
    BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
    disable_raw_mode, enable_raw_mode,
};
use crossterm::{execute, queue};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;

use crate::core::State;
use crate::ui::{self, Screen};

static OUTPUT: OnceLock<File> = OnceLock::new();
static TAKEN: AtomicBool = AtomicBool::new(false);

fn output() -> io::Result<File> {
    if let Some(file) = OUTPUT.get() {
        return file.try_clone();
    }
    let stdout = io::stdout();
    let file = if stdout.is_terminal() {
        File::from(stdout.as_fd().try_clone_to_owned()?)
    } else {
        OpenOptions::new().write(true).open("/dev/tty")?
    };
    OUTPUT.get_or_init(|| file).try_clone()
}

/// After a command that asked for it, with the terminal still lent.
pub fn wait_for_key(prompt: &str) -> io::Result<()> {
    let mut out = output()?;
    write!(out, "\r\n{prompt}")?;
    out.flush()?;
    enable_raw_mode()?;
    let pressed = loop {
        match crossterm::event::read() {
            Ok(Event::Key(key)) if key.kind != KeyEventKind::Release => break Ok(()),
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    disable_raw_mode()?;
    write!(out, "\r\n")?;
    pressed
}

/// Pixels of a cell, or a usual size when the terminal does not say.
pub fn cell_size() -> (u16, u16) {
    output()
        .and_then(|out| Ok(rustix::termios::tcgetwinsize(&out)?))
        .ok()
        .filter(|s| s.ws_col > 0 && s.ws_row > 0)
        .map(|s| (s.ws_xpixel / s.ws_col, s.ws_ypixel / s.ws_row))
        .filter(|&(width, height)| width > 0 && height > 0)
        .unwrap_or((10, 20))
}

/// The descriptor that keys come from.
pub fn input() -> io::Result<OwnedFd> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        stdin.as_fd().try_clone_to_owned()
    } else {
        Ok(File::open("/dev/tty")?.into())
    }
}

fn take() -> io::Result<()> {
    enable_raw_mode()?;
    TAKEN.store(true, Ordering::SeqCst);
    // The keyboard flags are pushed without asking first: terminals that do
    // not know them ignore them, and a query would delay the start.
    execute!(
        output()?,
        EnterAlternateScreen,
        EnableBracketedPaste,
        PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
    )
}

/// Gives text to the clipboard of the terminal, with OSC 52.
pub fn copy(text: &[u8]) -> io::Result<()> {
    let mut out = output()?;
    write!(out, "\x1b]52;c;{}\x07", base64(text))?;
    out.flush()
}

fn base64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(DIGITS[(bits >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Safe to call at any time and more than once.
pub fn restore() {
    if !TAKEN.swap(false, Ordering::SeqCst) {
        return;
    }
    if let Ok(mut out) = output() {
        let _ = execute!(
            out,
            EndSynchronizedUpdate,
            PopKeyboardEnhancementFlags,
            DisableBracketedPaste,
            LeaveAlternateScreen,
            Show
        );
    }
    let _ = disable_raw_mode();
}

/// Restores the terminal before the message of a panic. Panics of workers
/// are reported by whoever waits for them, not over the screen.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().name() == Some("main") {
            restore();
            default(info);
        }
    }));
}

pub struct Term {
    terminal: Terminal<CrosstermBackend<BufWriter<File>>>,
}

impl Term {
    pub fn new() -> io::Result<Self> {
        let out = BufWriter::with_capacity(64 * 1024, output()?);
        take()?;
        match Terminal::new(CrosstermBackend::new(out)) {
            Ok(terminal) => Ok(Self { terminal }),
            Err(e) => {
                restore();
                Err(e)
            }
        }
    }

    pub fn draw(&mut self, state: &State, screen: &Screen) -> io::Result<()> {
        queue!(self.terminal.backend_mut(), BeginSynchronizedUpdate)?;
        self.terminal.draw(|frame| ui::draw(frame, state, screen))?;
        queue!(self.terminal.backend_mut(), EndSynchronizedUpdate)?;
        self.terminal.backend_mut().flush()
    }

    /// Leaves the terminal to something else, for good if it goes well.
    pub fn hand_over<T, E>(
        &mut self,
        run: impl FnOnce() -> Result<T, E>,
    ) -> io::Result<Result<T, E>> {
        restore();
        match run() {
            Ok(done) => Ok(Ok(done)),
            Err(why) => self.lend(|| Err(why)),
        }
    }

    /// Lends the terminal to something else, and takes it back.
    pub fn lend<T>(&mut self, run: impl FnOnce() -> T) -> io::Result<T> {
        restore();
        let result = run();
        take()?;
        // `Terminal::clear` asks the terminal where the cursor is and waits
        // for the answer; resizing to the same area clears without asking.
        let size = self.terminal.size()?;
        self.terminal.resize(Rect::from(size))?;
        Ok(result)
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads() {
        for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v")] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
        assert_eq!(base64(b"\xff\xfe~"), "//5+");
    }
}
