//! Which conversation there is in a window. Claude Code starts another one with
//! `/clear` and goes back to one of before with `/resume`, and only it knows.
//! It tells a hook, and the hook leaves it in a file until the window closes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

/// The last conversation of a window, once Claude Code has ended. Empty if it
/// has not said which one it was: its hooks may be off, or it never began.
pub type Last = Arc<OnceLock<Conversation>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conversation {
    /// With this number, it can go on.
    Kept(String),
    /// Nothing was said in it, and Claude Code has not kept it.
    Unspoken,
}

/// Part of what a hook gets.
#[derive(Deserialize)]
struct Beginning {
    session_id: String,
    transcript_path: PathBuf,
}

/// The file of a window. Without this, it is read and removed.
pub struct Note {
    file: PathBuf,
    last: Last,
}

impl Note {
    /// Next to the socket, where nobody else enters.
    pub fn new(socket: &Path, window: u64, last: Last) -> Self {
        let name = format!("talk-{}-{window}.json", std::process::id());
        let note = Self {
            file: socket.with_file_name(name),
            last,
        };
        // Of another process that had this number and did not end well.
        note.remove();
        note
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    fn remove(&self) {
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_file(self.file.with_extension("json.tmp"));
    }
}

impl Drop for Note {
    fn drop(&mut self) {
        if let Some(conversation) = fs::read(&self.file).ok().and_then(|text| read(&text)) {
            let _ = self.last.set(conversation);
        }
        self.remove();
    }
}

fn read(text: &[u8]) -> Option<Conversation> {
    let Beginning {
        session_id: id,
        transcript_path: transcript,
    } = serde_json::from_slice(text).ok()?;
    // It is to be a word of a command, and not an option.
    let is_number = id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    is_number.then(|| {
        if transcript.is_file() {
            Conversation::Kept(id)
        } else {
            Conversation::Unspoken
        }
    })
}

/// What the hook runs: it leaves what it gets in the file, whole or not at all.
/// It says nothing, because Claude would read it.
pub fn hook(file: &str) -> String {
    let file = format!("'{}'", file.replace('\'', r"'\''"));
    format!("{{ umask 077; cat > {file}.tmp && mv -f {file}.tmp {file}; }} 2> /dev/null || :")
}
