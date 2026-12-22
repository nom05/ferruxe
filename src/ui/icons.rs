use std::os::unix::ffi::OsStrExt;

use crate::config::{IconSet, Icons, Rgb, Theme};
use crate::fs::{Entry, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Directory,
    Link,
    Executable,
    Media,
    Archive,
    Plain,
}

/// Lower-case extensions, their icon and what they are.
const EXTENSIONS: &[(&[&str], char, Class)] = &[
    (&["rs"], '\u{e7a8}', Class::Plain),
    (&["py", "pyi", "ipynb"], '\u{e73c}', Class::Plain),
    (&["js", "mjs", "cjs", "jsx"], '\u{e74e}', Class::Plain),
    (&["ts", "tsx"], '\u{e628}', Class::Plain),
    (&["html", "htm", "xhtml"], '\u{e736}', Class::Plain),
    (&["css", "scss"], '\u{e749}', Class::Plain),
    (&["json", "jsonl"], '\u{e60b}', Class::Plain),
    (&["c", "h"], '\u{e61e}', Class::Plain),
    (&["cpp", "cc", "cxx", "hpp", "hh"], '\u{e61d}', Class::Plain),
    (&["go"], '\u{e627}', Class::Plain),
    (&["lua"], '\u{e620}', Class::Plain),
    (&["java", "class"], '\u{e738}', Class::Plain),
    (&["sh", "bash", "zsh", "fish"], '\u{f489}', Class::Plain),
    (&["md", "markdown", "rst"], '\u{f48a}', Class::Plain),
    (&["tex", "bib", "sty"], '\u{e69b}', Class::Plain),
    (
        &["toml", "yaml", "yml", "ini", "conf", "cfg"],
        '\u{e615}',
        Class::Plain,
    ),
    (&["txt", "log"], '\u{f0f6}', Class::Plain),
    (&["lock"], '\u{f023}', Class::Plain),
    (&["pdf", "ps", "eps", "djvu"], '\u{f1c1}', Class::Plain),
    (&["epub", "fb2", "mobi"], '\u{f02d}', Class::Plain),
    (&["doc", "docx", "odt"], '\u{f1c2}', Class::Plain),
    (&["xls", "xlsx", "ods", "csv"], '\u{f1c3}', Class::Plain),
    (&["ppt", "pptx", "odp"], '\u{f1c4}', Class::Plain),
    (&["db", "sqlite", "sql"], '\u{f1c0}', Class::Plain),
    (
        &[
            "png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "svgz", "ico", "tif", "tiff", "xcf",
            "xpm", "avif", "heic", "cr2", "kra",
        ],
        '\u{f1c5}',
        Class::Media,
    ),
    (
        &[
            "mkv", "mp4", "avi", "mov", "webm", "wmv", "flv", "m4v", "mpg", "mpeg", "ogv", "3gp",
            "vob",
        ],
        '\u{f03d}',
        Class::Media,
    ),
    (
        &[
            "mp3", "flac", "ogg", "opus", "wav", "m4a", "aac", "wma", "mid",
        ],
        '\u{f001}',
        Class::Media,
    ),
    (
        &[
            "zip", "tar", "gz", "bz2", "xz", "zst", "7z", "rar", "tgz", "tbz2", "txz", "tzst",
            "jar", "deb", "rpm", "cpio", "iso", "lz4",
        ],
        '\u{f410}',
        Class::Archive,
    ),
];

fn by_extension(entry: &Entry) -> Option<(char, Class)> {
    let name = entry.name.as_bytes();
    let dot = name.iter().rposition(|&b| b == b'.').filter(|&i| i > 0)?;
    let extension = std::str::from_utf8(&name[dot + 1..])
        .ok()?
        .to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|(list, ..)| list.contains(&extension.as_str()))
        .map(|&(_, icon, class)| (icon, class))
}

fn classify(entry: &Entry) -> (char, char, Class) {
    match entry.kind {
        Kind::Dir => ('\u{f07b}', '/', Class::Directory),
        Kind::Symlink => match entry.link.as_ref().and_then(|l| l.kind) {
            Some(Kind::Dir) => ('\u{f482}', '@', Class::Link),
            Some(_) => ('\u{f481}', '@', Class::Link),
            None => ('\u{f127}', '!', Class::Link),
        },
        Kind::Fifo => ('\u{f07e5}', '|', Class::Plain),
        Kind::Socket => ('\u{f1e6}', '=', Class::Plain),
        Kind::CharDevice | Kind::BlockDevice => ('\u{f0a0}', '#', Class::Plain),
        Kind::File | Kind::Unknown => {
            let (icon, class) = by_extension(entry).unwrap_or(('\u{f15b}', Class::Plain));
            if entry.is_executable() && class == Class::Plain {
                let icon = if icon == '\u{f15b}' { '\u{f489}' } else { icon };
                return (icon, '*', Class::Executable);
            }
            (icon, ' ', class)
        }
    }
}

/// The icon, if they are on, and the color of the name.
pub fn look(entry: &Entry, icons: Icons, rules: &IconSet, theme: &Theme) -> (Option<char>, Rgb) {
    let (nerd, ascii, class) = classify(entry);
    let icon = match icons {
        Icons::Nerd => {
            // The order of `config::CLASSES`.
            let kind = match class {
                Class::Directory => Some(0),
                Class::Executable => Some(1),
                Class::Link => Some(3),
                _ => (entry.kind == Kind::File).then_some(2),
            };
            let own = rules.icon(&entry.name, entry.is_dir(), kind);
            Some(own.unwrap_or(nerd))
        }
        Icons::Ascii => Some(ascii),
        Icons::None => None,
    };
    let color = match class {
        Class::Directory => theme.directory,
        Class::Link => theme.link,
        Class::Executable => theme.executable,
        Class::Media => theme.media,
        Class::Archive => theme.archive,
        Class::Plain => theme.text,
    };
    (icon, color)
}
