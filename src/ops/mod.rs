//! Copy, move, trash and undo. Knows nothing of the interface.

mod control;
mod copy;
mod device;
mod engine;
mod journal;
mod meta;
mod mode;
mod queue;
mod rename;
mod sys;
mod trash;
mod unpack;
mod within;

pub use control::{Answer, Choice, Conflict, Control, Progress};
pub use device::{Device, device};
pub use engine::{Engine, Item, Mode, Moved, Report, Request, outermost, told_apart, with_number};
pub use journal::{Journal, Step};
pub use meta::Stat;
pub use mode::ModeChange;
pub use queue::{Event, JobState, JobView, Queue};
pub use rename::check_names;
pub use sys::{Real, Sys};
pub use trash::Trash;

use std::io;

use crate::i18n::Text;

/// Errors of the system and those of our own that travel as one.
pub fn explain(error: &io::Error) -> Text {
    use rustix::io::Errno;
    if let Some(text) = crate::i18n::carried(error) {
        return text.clone();
    }
    let Some(code) = error.raw_os_error() else {
        return Text::raw(error.to_string());
    };
    Text::new(match Errno::from_raw_os_error(code) {
        Errno::NOSPC => "error-no-space",
        Errno::DQUOT => "error-quota",
        Errno::ACCESS => "error-access",
        Errno::PERM => "error-not-permitted",
        Errno::NOENT => "error-not-found",
        Errno::EXIST => "error-exists",
        Errno::ROFS => "error-read-only",
        Errno::IO => "error-io",
        Errno::NOTEMPTY => "error-not-empty",
        Errno::BUSY => "error-busy",
        Errno::NAMETOOLONG => "error-name-too-long",
        Errno::NOTDIR => "error-not-dir",
        Errno::ISDIR => "error-is-dir",
        Errno::FBIG => "error-too-big",
        Errno::XDEV => "error-other-fs",
        Errno::MFILE | Errno::NFILE => "error-too-many-open",
        Errno::LOOP => "error-loop",
        Errno::INVAL => "error-unsupported",
        _ => return Text::raw(error.to_string()),
    })
}
