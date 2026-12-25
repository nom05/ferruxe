use std::ops::Range;
use std::path::{Path, PathBuf};

use toml::Spanned;
use toml::de::{DeArray, DeString, DeTable, DeValue};

use super::syntax::explain_toml;
use super::{Diagnostic, Trouble};
use crate::i18n::Text;

pub type Key<'a> = Spanned<DeString<'a>>;
pub type Value<'a> = Spanned<DeValue<'a>>;

/// Walks a TOML document and notes each error with its line.
pub struct Reader<'a> {
    text: &'a str,
    file: PathBuf,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Reader<'a> {
    pub fn new(text: &'a str, file: &Path) -> Self {
        Self {
            text,
            file: file.to_path_buf(),
            diagnostics: Vec::new(),
        }
    }

    pub fn parse(&mut self) -> Spanned<DeTable<'a>> {
        let (root, errors) = DeTable::parse_recoverable(self.text);
        for error in errors {
            let span = error.span().unwrap_or(0..0);
            self.note(span, explain_toml(error.message()), Trouble::Syntax);
        }
        root
    }

    pub fn finish(mut self) -> Vec<Diagnostic> {
        self.diagnostics.sort_by_key(|d| d.line);
        self.diagnostics
    }

    pub fn errors(&self) -> usize {
        self.diagnostics.len()
    }

    pub fn error(&mut self, span: Range<usize>, message: impl Into<Text>) {
        self.note(span, message, Trouble::Value);
    }

    /// The same, for the limit, that cannot be left at its default.
    pub fn limit(&mut self, span: Range<usize>, message: impl Into<Text>) {
        self.note(span, message, Trouble::Limit);
    }

    fn note(&mut self, span: Range<usize>, message: impl Into<Text>, kind: Trouble) {
        let start = span.start.min(self.text.len());
        let line = self.text.as_bytes()[..start]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        self.diagnostics.push(Diagnostic {
            file: self.file.clone(),
            line: Some(line + 1),
            message: message.into(),
            kind,
        });
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// The pairs of a table in the order of the file.
    pub fn table<'t>(&self, table: &'t Spanned<DeTable<'a>>) -> Vec<(&'t Key<'a>, &'t Value<'a>)> {
        ordered(table.get_ref())
    }

    pub fn expect_table<'t>(
        &mut self,
        key: &Key,
        value: &'t Value<'a>,
    ) -> Vec<(&'t Key<'a>, &'t Value<'a>)> {
        match value.get_ref().as_table() {
            Some(table) => ordered(table),
            None => {
                self.wrong_type(key, value, "config-a-table");
                Vec::new()
            }
        }
    }

    pub fn array<'t>(&mut self, key: &Key, value: &'t Value<'a>) -> &'t [Value<'a>] {
        match value.get_ref().as_array() {
            Some(array) => as_slice(array),
            None => {
                self.wrong_type(key, value, "config-a-list");
                &[]
            }
        }
    }

    pub fn string(&mut self, key: &Key, value: &Value) -> Option<String> {
        let found = value.get_ref().as_str().map(str::to_string);
        if found.is_none() {
            self.wrong_type(key, value, "config-a-text");
        }
        found
    }

    pub fn boolean(&mut self, key: &Key, value: &Value) -> Option<bool> {
        let found = value.get_ref().as_bool();
        if found.is_none() {
            self.wrong_type(key, value, "config-a-boolean");
        }
        found
    }

    pub fn integer(&mut self, key: &Key, value: &Value, min: i64, max: i64) -> Option<i64> {
        let found = value
            .get_ref()
            .as_integer()
            .and_then(|i| i64::from_str_radix(i.as_str(), i.radix()).ok())
            .filter(|n| (min..=max).contains(n));
        if found.is_none() {
            self.wrong_type(
                key,
                value,
                Text::new("config-an-integer")
                    .with("min", min.unsigned_abs())
                    .with("max", max.unsigned_abs()),
            );
        }
        found
    }

    pub fn choice<T: Copy>(
        &mut self,
        slot: &mut T,
        key: &Key,
        value: &Value,
        choices: &[(&str, T)],
    ) {
        let text = value.get_ref().as_str();
        match choices.iter().find(|(name, _)| Some(*name) == text) {
            Some((_, choice)) => *slot = *choice,
            None => {
                let names: Vec<&str> = choices.iter().map(|(n, _)| *n).collect();
                self.wrong_type(key, value, Text::raw(names.join(", ")));
            }
        }
    }

    pub fn unknown(&mut self, key: &Key, valid: &[&str]) {
        // Whoever sets a limit counts on it, wherever it is written.
        let kind = if key.get_ref() == "confine" {
            Trouble::Limit
        } else {
            Trouble::Value
        };
        let message = Text::new("config-unknown")
            .with("name", key.get_ref().as_ref())
            .with("valid", valid.join(", "));
        self.note(key.span(), message, kind);
    }

    fn wrong_type(&mut self, key: &Key, value: &Value, expected: impl Into<Text>) {
        self.error(
            value.span(),
            Text::new("config-expects")
                .with("name", key.get_ref().as_ref())
                .with("what", expected.into()),
        );
    }
}

fn ordered<'t, 'a>(table: &'t DeTable<'a>) -> Vec<(&'t Key<'a>, &'t Value<'a>)> {
    let mut pairs: Vec<_> = table.iter().collect();
    pairs.sort_by_key(|(key, _)| key.span().start);
    pairs
}

fn as_slice<'t, 'a>(array: &'t DeArray<'a>) -> &'t [Value<'a>] {
    array
}
