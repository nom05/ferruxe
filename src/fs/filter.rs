use std::os::unix::ffi::OsStrExt;

use regex::bytes::{Regex, RegexBuilder};

use super::list::Entry;

/// The `=` filter: a regular expression with `smartcase`. While the pattern
/// is not valid yet, it is matched literally.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    text: String,
    regex: Option<Regex>,
}

impl Filter {
    pub fn new(text: &str) -> Self {
        let build = |pattern: &str| {
            RegexBuilder::new(pattern)
                .case_insensitive(!text.chars().any(char::is_uppercase))
                .build()
        };
        let regex = if text.is_empty() {
            None
        } else {
            build(text).or_else(|_| build(&regex::escape(text))).ok()
        };
        Self {
            text: text.to_string(),
            regex,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Indices of the entries to show, in order.
    pub fn apply(&self, entries: &[Entry], show_hidden: bool) -> Vec<u32> {
        entries
            .iter()
            .enumerate()
            .filter(|(_, e)| show_hidden || !e.is_hidden())
            .filter(|(_, e)| {
                self.regex
                    .as_ref()
                    .is_none_or(|r| r.is_match(e.name.as_bytes()))
            })
            .map(|(i, _)| i as u32)
            .collect()
    }
}
