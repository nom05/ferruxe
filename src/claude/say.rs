//! What Claude is told when something cannot be done. Those that begin with
//! `Busy` are explained to it in the instructions.

use std::path::Path;

use serde_json::{Map, Value};

use crate::config::state::encode;
use crate::confine::Limit;
use crate::input::Keymap;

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

/// What the keys of this user do with the files of a list, or with the marked
/// ones. Without this, some models tell them from memory, and wrongly.
pub fn keys(n: usize, list: bool, trash: bool, map: &Keymap) -> Value {
    let cut = |what: &str| {
        if trash {
            format!("Cuts {what}: to the trash, without asking.")
        } else {
            format!("Deletes {what} for good. It asks first, and it cannot be undone.")
        }
    };
    let mut does = if list {
        vec![
            ("dd", cut("the file under the cursor")),
            (
                "zd",
                "Takes it out of the list, and leaves the file alone.".into(),
            ),
            ("gf", "Goes to the directory of the file.".into()),
            ("<c-o>", "Leaves the list.".into()),
        ]
    } else {
        vec![
            ("dd", cut("all the marked files, without a count")),
            ("yy", "Copies them, to put them somewhere else.".into()),
        ]
    };
    let put = "Puts in the directory shown what was cut, and so moves it, or what was copied.";
    does.push(("p", put.into()));
    if trash {
        does.push(("u", "Undoes the last operation, such as a cut.".into()));
    }
    let mut keys = Map::new();
    for (factory, does) in does {
        if let Some((press, _)) = map.leading_to(factory) {
            keys.insert(press, does.into());
        }
    }
    if !list {
        keys.insert("<esc>".into(), "Takes the marks away.".into());
    } else if let Some((press, true)) = map.leading_to("dd").filter(|_| n > 1) {
        let all = format!("all {n}, with the cursor on the first, as it is now");
        keys.insert(format!("{n}{press}"), cut(&all).into());
    }
    keys.into()
}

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
