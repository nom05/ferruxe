//! What goes through the socket: one JSON object in each line.
//!
//! ferruxe greets with its version and its directory. The client says its own
//! version and is told whether it may stay. Then it asks, and may cancel.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Reply;
use crate::config::state::{decode, encode};

/// The longest line, with its end.
pub const MAX_LINE: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Text(Vec<u8>),
    /// It was too long, and it has been skipped.
    TooLong,
    /// The other end closed, perhaps in the middle of a line.
    End,
}

/// The next line, without its end. Never keeps more than the limit.
pub fn read_line(input: &mut impl BufRead) -> io::Result<Line> {
    let mut line = Vec::new();
    let mut skipping = false;
    loop {
        let chunk = match input.fill_buf() {
            Ok(chunk) => chunk,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            return Ok(Line::End);
        }
        let end = chunk.iter().position(|&b| b == b'\n');
        let part = &chunk[..end.unwrap_or(chunk.len())];
        if !skipping {
            // The end of the line counts.
            skipping = line.len() + part.len() >= MAX_LINE;
            if skipping {
                line = Vec::new();
            } else {
                line.extend_from_slice(part);
            }
        }
        let used = end.map_or(chunk.len(), |end| end + 1);
        input.consume(used);
        if end.is_some() {
            return Ok(if skipping {
                Line::TooLong
            } else {
                Line::Text(line)
            });
        }
    }
}

pub fn write_line(output: &mut impl Write, value: &Value) -> io::Result<()> {
    let mut line = value.to_string().into_bytes();
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}

pub fn greeting(version: &str, dir: &Path) -> Value {
    json!({ "ferruxe": version, "dir": encode(dir) })
}

/// The version and the directory of a greeting.
pub fn read_greeting(value: &Value) -> Option<(String, PathBuf)> {
    let version = value.get("ferruxe")?.as_str()?.to_string();
    let dir = value.get("dir")?.as_str()?;
    Some((version, decode(dir)))
}

pub fn hello(version: &str) -> Value {
    json!({ "version": version })
}

pub fn welcome() -> Value {
    json!({ "welcome": true })
}

pub fn refusal(why: &str) -> Value {
    json!({ "error": why })
}

pub fn ask(id: u64, tool: &str, args: &Value) -> Value {
    json!({ "id": id, "tool": tool, "args": args })
}

pub fn cancel(id: u64) -> Value {
    json!({ "cancel": id })
}

pub fn answer(id: u64, reply: Reply) -> Value {
    match reply {
        Ok(value) => json!({ "id": id, "ok": value }),
        Err(why) => json!({ "id": id, "error": why }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k03_lines_have_a_limit_and_what_follows_is_read() {
        let mut text = vec![b'x'; MAX_LINE - 1];
        text.push(b'\n');
        text.extend(vec![b'y'; MAX_LINE]);
        text.extend(b"\nz\nhalf");
        for size in [1, 7, 8192, 3 * MAX_LINE] {
            // One byte at a time would take long with the long ones.
            let text = if size == 1 { &b"z\nhalf"[..] } else { &text };
            let mut input = io::BufReader::with_capacity(size, text);
            if size > 1 {
                assert_eq!(
                    read_line(&mut input).unwrap(),
                    Line::Text(vec![b'x'; MAX_LINE - 1])
                );
                assert_eq!(read_line(&mut input).unwrap(), Line::TooLong);
            }
            assert_eq!(read_line(&mut input).unwrap(), Line::Text(b"z".to_vec()));
            assert_eq!(read_line(&mut input).unwrap(), Line::End);
        }
    }
}
