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

use std::error::Error;
use std::io;

use crate::i18n::Text;

/// The error to tell about: libraries wrap those of the system, and ours.
pub fn cause(error: &io::Error) -> &io::Error {
    let mut inner = error.get_ref().map(|e| e as &(dyn Error + 'static));
    let mut found = error;
    while found.raw_os_error().is_none() && crate::i18n::carried(found).is_none() {
        let Some(e) = inner else { return error };
        inner = match e.downcast_ref::<io::Error>() {
            Some(e) => {
                found = e;
                e.get_ref().map(|e| e as &(dyn Error + 'static))
            }
            None => e.source(),
        };
    }
    found
}

/// Errors of the system and those of our own that travel as one. The words of
/// the system and of the libraries are in English, and are never shown.
pub fn explain(error: &io::Error) -> Text {
    use rustix::io::Errno;
    let error = cause(error);
    if let Some(text) = crate::i18n::carried(error) {
        return text.clone();
    }
    let Some(code) = error.raw_os_error() else {
        return Text::new(match error.kind() {
            io::ErrorKind::NotFound => "error-not-found",
            io::ErrorKind::PermissionDenied => "error-access",
            io::ErrorKind::AlreadyExists => "error-exists",
            io::ErrorKind::Interrupted => "error-interrupted",
            io::ErrorKind::OutOfMemory => "error-no-memory",
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => "error-bad-data",
            _ => "error-unknown",
        });
    };
    Text::new(match Errno::from_raw_os_error(code) {
        Errno::NOSPC => "error-no-space",
        Errno::DQUOT => "error-quota",
        Errno::ACCESS => "error-access",
        Errno::PERM => "error-not-permitted",
        Errno::NOENT => "error-not-found",
        Errno::EXIST => "error-exists",
        Errno::ROFS => "error-read-only",
        Errno::IO | Errno::REMOTEIO => "error-io",
        Errno::UCLEAN | Errno::BADMSG => "error-damaged-fs",
        Errno::NOTEMPTY => "error-not-empty",
        Errno::BUSY => "error-busy",
        Errno::TXTBSY => "error-running",
        Errno::NAMETOOLONG => "error-name-too-long",
        Errno::ILSEQ => "error-bad-name",
        Errno::NOTDIR => "error-not-dir",
        Errno::ISDIR => "error-is-dir",
        Errno::FBIG => "error-too-big",
        Errno::XDEV => "error-other-fs",
        Errno::MFILE | Errno::NFILE => "error-too-many-open",
        Errno::LOOP => "error-loop",
        Errno::MLINK => "error-too-many-links",
        Errno::TOOBIG => "error-too-many-arguments",
        Errno::NOEXEC => "error-no-exec",
        Errno::NOMEM => "error-no-memory",
        Errno::AGAIN => "error-try-again",
        Errno::INTR => "error-interrupted",
        Errno::PIPE => "error-pipe",
        Errno::NODEV | Errno::NXIO | Errno::NOMEDIUM => "error-no-device",
        Errno::NOKEY => "error-no-key",
        Errno::STALE
        | Errno::TIMEDOUT
        | Errno::NOTCONN
        | Errno::CONNABORTED
        | Errno::CONNRESET
        | Errno::CONNREFUSED
        | Errno::NETDOWN
        | Errno::NETUNREACH
        | Errno::HOSTDOWN
        | Errno::HOSTUNREACH => "error-network",
        Errno::INVAL | Errno::OPNOTSUPP | Errno::NOSYS => "error-unsupported",
        _ => return Text::new("error-system").with("n", u64::from(code.unsigned_abs())),
    })
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use super::*;
    use crate::i18n::{Lang, failure};

    #[test]
    fn l08_no_error_of_the_system_comes_in_its_own_words() {
        for code in 1..=133 {
            let error = io::Error::from_raw_os_error(code);
            let text = explain(&error);
            assert!(matches!(text, Text::Message(..)), "{error}");
            for lang in Lang::ALL {
                assert!(lang.catalog().format(&text).is_ok(), "{error}");
            }
        }
        // The number is what is left to look it up.
        let rare = explain(&io::Error::from_raw_os_error(75));
        assert_eq!(Lang::Es.catalog().text(&rare), "error 75 del sistema");
    }

    #[test]
    fn l08_nor_does_one_of_a_library() {
        for (kind, id) in [
            (ErrorKind::NotFound, "error-not-found"),
            (ErrorKind::InvalidData, "error-bad-data"),
            (ErrorKind::Other, "error-unknown"),
        ] {
            assert_eq!(explain(&kind.into()), id.into());
            assert_eq!(explain(&io::Error::new(kind, "in English")), id.into());
        }
        // What is inside says more.
        let disk = io::Error::from_raw_os_error(rustix::io::Errno::IO.raw_os_error());
        let wrapped = io::Error::other(io::Error::other(disk));
        assert_eq!(explain(&wrapped), "error-io".into());
        let ours = io::Error::other(failure("archive-changed"));
        assert_eq!(explain(&ours), "archive-changed".into());
    }
}
