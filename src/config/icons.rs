//! `[[icon]]` rules: the icon of some names, or of a kind of file.

use crate::i18n::Text;
use std::ffi::OsStr;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

/// The kinds of file that a rule can name.
pub const CLASSES: [&str; 4] = ["dir", "exe", "reg", "link"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconRule {
    /// Globs of names; with a final `/`, of directories.
    pub patterns: Vec<String>,
    /// One of `CLASSES`, instead of patterns.
    pub class: Option<String>,
    pub icon: String,
}

/// The rules, ready to be asked. The first that matches wins.
#[derive(Debug, Clone, Default)]
pub struct IconSet {
    files: GlobSet,
    /// The icon of each glob of `files`.
    file_icons: Vec<char>,
    dirs: GlobSet,
    dir_icons: Vec<char>,
    classes: [Option<char>; 4],
}

fn wrong_glob(error: &globset::Error) -> Text {
    Text::new("config-icon-glob").with("glob", error.glob().unwrap_or_default())
}

impl IconSet {
    /// Also the globs that could not be read.
    pub fn new(rules: &[IconRule]) -> (Self, Vec<Text>) {
        let mut set = Self::default();
        let mut wrong = Vec::new();
        let mut files = GlobSetBuilder::new();
        let mut dirs = GlobSetBuilder::new();
        for rule in rules {
            let Some(icon) = rule.icon.chars().next() else {
                continue;
            };
            let class = rule
                .class
                .as_deref()
                .and_then(|c| CLASSES.iter().position(|k| *k == c));
            if let Some(class) = class {
                set.classes[class].get_or_insert(icon);
            }
            for pattern in &rule.patterns {
                let (pattern, builder, icons) = match pattern.strip_suffix('/') {
                    Some(p) => (p, &mut dirs, &mut set.dir_icons),
                    None => (pattern.as_str(), &mut files, &mut set.file_icons),
                };
                match GlobBuilder::new(pattern).case_insensitive(true).build() {
                    Ok(glob) => {
                        builder.add(glob);
                        icons.push(icon);
                    }
                    Err(e) => wrong.push(wrong_glob(&e)),
                }
            }
        }
        match (files.build(), dirs.build()) {
            (Ok(files), Ok(dirs)) => (set.files, set.dirs) = (files, dirs),
            (Err(e), _) | (_, Err(e)) => wrong.push(wrong_glob(&e)),
        }
        (set, wrong)
    }

    /// The icon of a name, or else of its class.
    pub fn icon(&self, name: &OsStr, is_dir: bool, class: Option<usize>) -> Option<char> {
        let (set, icons) = if is_dir {
            (&self.dirs, &self.dir_icons)
        } else {
            (&self.files, &self.file_icons)
        };
        let named = if set.is_empty() {
            None
        } else {
            let first = set.matches(name).into_iter().min();
            first.and_then(|i| icons.get(i).copied())
        };
        named.or_else(|| class.and_then(|c| self.classes[c]))
    }
}
