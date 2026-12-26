//! Turns keys into actions. Pure: no I/O, no terminal, no file list.

mod action;
pub mod ex;
mod key;
mod keymap;
mod line;
pub mod macros;
mod parser;
pub mod terminal;

pub use action::{Action, CharCommand, Command, Motion, Operator, Target};
pub use key::{Key, KeyCode, KeyParseError, keys_to_string, parse_keys};
pub use keymap::{Binding, BindingKind, Keymap, KeymapError};
pub use line::{LineEdit, LineOutcome};
pub use parser::{MapMode, Outcome, Parser};
