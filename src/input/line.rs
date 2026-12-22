use unicode_segmentation::UnicodeSegmentation;

use super::key::{Key, KeyCode};

/// A one-line editor with the usual Vim command-line keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    cursor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOutcome {
    Changed,
    Moved,
    Accept,
    Cancel,
    Ignored,
}

impl LineEdit {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            cursor: text.len(),
            text,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn before_cursor(&self) -> &str {
        &self.text[..self.cursor]
    }

    pub fn after_cursor(&self) -> &str {
        &self.text[self.cursor..]
    }

    fn previous(&self) -> usize {
        self.before_cursor()
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next(&self) -> usize {
        let len = self
            .after_cursor()
            .graphemes(true)
            .next()
            .map_or(0, str::len);
        self.cursor + len
    }

    fn remove(&mut self, from: usize, to: usize) -> LineOutcome {
        if from == to {
            return LineOutcome::Ignored;
        }
        self.text.replace_range(from..to, "");
        self.cursor = from;
        // Joining the halves may have merged a grapheme; both ends stay on
        // character boundaries, which is all the slices need.
        LineOutcome::Changed
    }

    pub fn feed(&mut self, key: Key) -> LineOutcome {
        let before = self.cursor;
        match (key.code, key.ctrl, key.alt) {
            (KeyCode::Enter, ..) => return LineOutcome::Accept,
            (KeyCode::Esc, ..) | (KeyCode::Char('c'), true, _) => return LineOutcome::Cancel,
            (KeyCode::Backspace, ..) | (KeyCode::Char('h'), true, _) => {
                if self.text.is_empty() {
                    return LineOutcome::Cancel;
                }
                return self.remove(self.previous(), self.cursor);
            }
            (KeyCode::Delete, ..) => return self.remove(self.cursor, self.next()),
            (KeyCode::Char('u'), true, _) => return self.remove(0, self.cursor),
            (KeyCode::Char('w'), true, _) => {
                let head = self.before_cursor().trim_end();
                let start = head
                    .char_indices()
                    .rev()
                    .find(|(_, c)| c.is_whitespace())
                    .map_or(0, |(i, c)| i + c.len_utf8());
                return self.remove(start, self.cursor);
            }
            (KeyCode::Left, ..) => self.cursor = self.previous(),
            (KeyCode::Right, ..) => self.cursor = self.next(),
            (KeyCode::Home, ..) | (KeyCode::Char('a' | 'b'), true, _) => self.cursor = 0,
            (KeyCode::End, ..) | (KeyCode::Char('e'), true, _) => self.cursor = self.text.len(),
            _ => match key.plain_char() {
                Some(c) => {
                    self.text.insert(self.cursor, c);
                    self.cursor += c.len_utf8();
                    return LineOutcome::Changed;
                }
                None => return LineOutcome::Ignored,
            },
        }
        if self.cursor == before {
            LineOutcome::Ignored
        } else {
            LineOutcome::Moved
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::key::parse_keys;
    use super::*;

    #[test]
    fn edits_by_grapheme_and_word() {
        let mut line = LineEdit::new("uno dos👨‍👩‍👧");
        for key in parse_keys("<bs><c-w>tres<home><del><right>X<c-e>!").unwrap() {
            line.feed(key);
        }
        assert_eq!(line.text(), "nXo tres!");
        line.feed(Key::ctrl('u'));
        assert_eq!(line.text(), "");
        assert_eq!(line.feed(Key::new(KeyCode::Backspace)), LineOutcome::Cancel);
    }
}
