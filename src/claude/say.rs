//! What Claude is told when something cannot be done. Those that begin with
//! `Busy` are explained to it in the instructions.

use std::path::Path;

use crate::config::state::encode;
use crate::confine::Limit;

pub const BUSY: &str = "Busy: the user is in the middle of something. Nothing has changed.";
pub const SLOW: &str = "Busy: the disk takes too long. Nothing has changed.";
pub const MANY_SEARCHES: &str =
    "There are too many searches under way. Wait for one, or cancel it.";
pub const FAILED: &str = "ferruxe could not do it: something failed inside.";
pub const NOT_SHOWN: &str = "It cannot be shown. Nothing has changed.";
pub const FILE_GONE: &str =
    "The directory is shown, but the file is not there any more, so the cursor is elsewhere.";
pub const THEIR_MARKS: &str = "The user has already marked files in this pane. Yours are not \
     added: the next command would work on both. Ask them to press `Esc` first.";

/// Something is beyond the limit.
pub fn outside(limit: &Limit) -> String {
    format!(
        "Outside the limit that the user has set in the configuration, {}. Nothing has changed.",
        encode(limit.path())
    )
}

/// The pane is somewhere else. The reason is what the user reads.
pub fn failed(why: &str) -> String {
    format!("It could not be shown. ferruxe says: {why}")
}

pub fn nothing_to_list(missing: usize, outside: usize, limit: Option<&Limit>) -> String {
    let beyond = limit.map_or(String::new(), |limit| {
        let limit = encode(limit.path());
        format!(", and {outside} are outside the limit, {limit}")
    });
    format!("There is nothing to show: {missing} do not exist{beyond}. Nothing has changed.")
}

pub fn not_visible<'a>(paths: impl Iterator<Item = &'a Path>) -> String {
    let mut names: Vec<String> = paths.map(encode).collect();
    let n = names.len();
    names.sort();
    names.truncate(5);
    format!(
        "{n} of the paths are not visible in the active pane, so none has been marked. For \
         example: {}",
        names.join(", ")
    )
}
