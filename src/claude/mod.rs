//! Claude Code at the side: it looks and points, and the user acts. Here is
//! what touches the system; what may change, and when, is decided by `core`.
//!
//! What this module writes for Claude is in English and is not translated.

pub mod errand;
pub mod find;
pub mod manual;
pub mod mcp;
pub mod mind;
pub mod open;
pub mod practice;
pub mod pty;
pub mod request;
pub mod say;
pub mod server;
pub mod tools;
pub mod wire;
pub mod wrap;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use std::path::Path;

use serde_json::{Value, json};

use crate::config::state::encode;
use crate::fs::{Entry, Kind};
use crate::i18n::Text;

/// Both ends of the socket must be the same program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Set when nobody waits for an answer any more.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn set(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl PartialEq for Cancel {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Something that a client asked for and waits for.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub client: u64,
    /// The number that the client gave it.
    pub id: u64,
    pub cancel: Cancel,
}

/// The answer to a call. The error is for Claude.
pub type Reply = Result<Value, String>;

/// What happens in the socket.
#[derive(Debug, Clone)]
pub enum News {
    Connected(u64),
    Gone(u64),
    Asked {
        call: Call,
        tool: String,
        args: Value,
    },
    Cancelled(Call),
    /// What a worker found. The error is for Claude.
    Done {
        id: u64,
        outcome: Result<errand::Outcome, String>,
    },
    /// What Claude Code has written in the window with this number.
    Output {
        id: u64,
        bytes: Vec<u8>,
    },
    /// Claude Code has ended in that window, well or not.
    Ended {
        id: u64,
        well: bool,
    },
    /// What became of `:claude`. The error is for the user.
    Opened(Result<open::Opened, Text>),
}

/// What `core` asks to be done.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Reply {
        call: Call,
        reply: Reply,
    },
    Run(errand::Errand),
    /// Listen, and maybe open Claude Code.
    Start(open::Start),
    /// Go on in a multiplexer, and open it there.
    Move(open::Multiplexer, open::Start),
    /// Bytes for the program of the window, as if they were typed.
    Type(Vec<u8>),
    /// Columns and rows of the window have changed.
    Resize((u16, u16)),
    /// Nobody can connect any more, and whoever was is out.
    Stop,
    /// The user agrees, and is not asked again.
    Agree,
    /// What the user has picked, for the next time.
    Remember(mind::Pick),
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::File => "file",
        Kind::Dir => "directory",
        Kind::Symlink => "link",
        Kind::Fifo => "fifo",
        Kind::Socket => "socket",
        Kind::CharDevice | Kind::BlockDevice => "device",
        Kind::Unknown => "unknown",
    }
}

/// A file, for Claude: its path, and what a pane says of it.
pub fn describe(path: &Path, entry: &Entry) -> Value {
    let mut out = json!({
        "path": encode(path),
        "type": kind_name(entry.kind),
        "size": entry.size,
        "modified": moment(entry.mtime.0),
    });
    if let Some(link) = &entry.link {
        out["target"] = json!(encode(&link.target));
        out["leads_to"] = json!(link.kind.map_or("nothing", kind_name));
    }
    out
}

/// In UTC, without the fractions.
fn moment(seconds: i64) -> Value {
    match jiff::Timestamp::from_second(seconds) {
        Ok(time) => json!(time.to_string()),
        Err(_) => Value::Null,
    }
}
