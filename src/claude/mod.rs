//! Claude Code at the side: it looks and points, and the user acts. Here is
//! what touches the system; what may change, and when, is decided by `core`.
//!
//! What this module writes for Claude is in English and is not translated.

pub mod server;
pub mod wire;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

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
}
