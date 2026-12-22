//! Images: which way to draw them, and decoding them to fit.

use std::fmt;
use std::io::Cursor;
use std::sync::Arc;

use image::{ImageReader, Limits};
use ratatui_image::Resize;
use ratatui_image::picker::{Picker, ProtocolType};

use crate::config::Images;

/// A larger file is described and not decoded.
pub const MAX_FILE: u64 = 32 * 1024 * 1024;
/// What decoding one may take.
const MAX_ALLOC: u64 = 256 * 1024 * 1024;

/// An image ready to be drawn.
#[derive(Clone)]
pub struct Picture(pub Arc<ratatui_image::protocol::Protocol>);

impl Picture {
    /// Columns and rows that it takes.
    pub fn size(&self) -> (u16, u16) {
        let size = self.0.size();
        (size.width, size.height)
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Picture {}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture{:?}", self.size())
    }
}

/// How to draw in this terminal, from what the environment says about it.
/// Asking the terminal itself would delay the start. `font` is the size of a
/// cell in pixels.
pub fn picker(
    choice: Images,
    env: impl Fn(&str) -> Option<String>,
    font: (u16, u16),
) -> Option<Picker> {
    let term = env("TERM").unwrap_or_default();
    let program = env("TERM_PROGRAM").unwrap_or_default();
    let protocol = match choice {
        Images::None => return None,
        Images::Kitty => ProtocolType::Kitty,
        Images::Iterm2 => ProtocolType::Iterm2,
        Images::Sixel => ProtocolType::Sixel,
        Images::Blocks => ProtocolType::Halfblocks,
        Images::Auto if env("TMUX").is_some() || env("STY").is_some() => ProtocolType::Halfblocks,
        Images::Auto => {
            if env("KITTY_WINDOW_ID").is_some()
                || term.contains("kitty")
                || term.contains("ghostty")
                || program == "ghostty"
            {
                ProtocolType::Kitty
            } else if matches!(program.as_str(), "iTerm.app" | "WezTerm") {
                ProtocolType::Iterm2
            } else if term.starts_with("foot") || term.starts_with("mlterm") {
                ProtocolType::Sixel
            } else {
                ProtocolType::Halfblocks
            }
        }
    };
    // Deprecated in favour of asking the terminal, which is what is avoided.
    #[allow(deprecated)]
    let mut picker = Picker::from_fontsize(font.into());
    picker.set_protocol_type(protocol);
    Some(picker)
}

/// `None` when it cannot be decoded.
pub fn load(data: &[u8], picker: &Picker, width: u16, height: u16) -> Option<Picture> {
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let size = (width.max(1), height.max(1)).into();
    let protocol = picker.new_protocol(image, size, Resize::Fit(None)).ok()?;
    Some(Picture(Arc::new(protocol)))
}
