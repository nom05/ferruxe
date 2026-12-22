//! Previews, computed in a worker that forgets a request as soon as a newer
//! one arrives.

mod ansi;
mod external;
mod highlight;
mod picture;

use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use crate::config::{Rgb, Rule};
use crate::fs::{Entry, Sort, archive, list};
use crate::i18n::Text;
use crate::text;
pub use highlight::Highlighter;
pub use picture::{Picture, picker};
pub use ratatui_image::picker::{Picker, ProtocolType as Protocol};

/// Moving through a list must not start one preview per file.
const DEBOUNCE: Duration = Duration::from_millis(50);
/// Compressed tar files over this size are only read when entered: listing
/// them means decompressing them whole.
const MAX_PACKED: u64 = 64 << 20;
/// No screen shows more of a file than this.
const MAX_BYTES: u64 = 256 * 1024;
const MAX_LINE: usize = 4096;
const TAB: usize = 4;

/// What to preview. Two equal requests give the same preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub path: PathBuf,
    pub entry: Entry,
    /// Columns and lines of the preview.
    pub width: u16,
    pub height: usize,
    pub show_hidden: bool,
    /// The `[[preview]]` rules.
    pub viewers: Arc<[Rule]>,
    /// Show the contents of zip and tar files.
    pub archives: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Paint {
    pub color: Option<Rgb>,
    pub bold: bool,
    pub italic: bool,
}

pub type Line = Vec<(Paint, String)>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// `├── `, already drawn.
    pub guide: String,
    pub entry: Entry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Text(Vec<Line>),
    Tree(Vec<Branch>),
    Image(Picture),
    /// A file with nothing to show but its description. The message says
    /// what it is.
    Card(&'static str),
    Failed(Text),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub path: PathBuf,
    pub entry: Entry,
    pub body: Body,
}

/// `None` when cancelled.
pub fn compute(
    request: &Request,
    highlighter: &mut Option<Highlighter>,
    cancelled: &dyn Fn() -> bool,
) -> Option<Preview> {
    compute_with(request, highlighter, None, cancelled)
}

/// `compute` in a terminal where images can be drawn.
pub fn compute_with(
    request: &Request,
    highlighter: &mut Option<Highlighter>,
    picker: Option<&Picker>,
    cancelled: &dyn Fn() -> bool,
) -> Option<Preview> {
    use crate::fs::Kind;
    let entry = &request.entry;
    let kind = match &entry.link {
        Some(link) => link.kind,
        None => Some(entry.kind),
    };
    // Nothing but us can read what is inside an archive.
    let (within, packed) = match archive::split(&request.path) {
        Some((_, inner)) if !inner.as_os_str().is_empty() => (true, false),
        Some(_) => (false, request.archives && kind == Some(Kind::File)),
        None => (false, false),
    };
    let viewed = match kind {
        Some(Kind::Dir | Kind::File) if !within && !request.viewers.is_empty() => {
            let search = crate::open::search_path();
            let is_dir = kind == Some(Kind::Dir);
            crate::open::rules_for(&request.path, is_dir, &request.viewers, &search)
                .next()
                .and_then(|rule| external::view(request, &rule.run, cancelled))
        }
        _ => None,
    };
    let body = match kind {
        _ if viewed.is_some() => Ok(viewed.expect("checked")),
        Some(Kind::Dir) => tree(request, cancelled),
        Some(Kind::File) if within => member(request, highlighter, picker, cancelled),
        Some(Kind::File) if packed => packed_tree(request, cancelled)
            .or_else(|_| file(request, highlighter, picker, cancelled)),
        Some(Kind::File) => file(request, highlighter, picker, cancelled),
        Some(Kind::Fifo) => Ok(Body::Card("kind-fifo")),
        Some(Kind::Socket) => Ok(Body::Card("kind-socket")),
        Some(Kind::CharDevice | Kind::BlockDevice) => Ok(Body::Card("kind-device")),
        Some(Kind::Symlink | Kind::Unknown) => Ok(Body::Card("kind-unknown")),
        None => Ok(Body::Card("kind-broken-link")),
    };
    if cancelled() {
        return None;
    }
    Some(Preview {
        path: request.path.clone(),
        entry: entry.clone(),
        body: body.unwrap_or_else(|e| Body::Failed(crate::ops::explain(&e))),
    })
}

fn packed_tree(request: &Request, cancelled: &dyn Fn() -> bool) -> io::Result<Body> {
    let compressed = archive::format_of(&request.entry.name)
        .is_some_and(|f| !matches!(f, archive::Format::Zip | archive::Format::Tar));
    if compressed && std::fs::metadata(&request.path)?.len() > MAX_PACKED {
        return Ok(Body::Card("kind-big-archive"));
    }
    tree(request, cancelled)
}

/// A file inside an archive.
fn member(
    request: &Request,
    highlighter: &mut Option<Highlighter>,
    picker: Option<&Picker>,
    cancelled: &dyn Fn() -> bool,
) -> io::Result<Body> {
    let mut data = archive::head(&request.path, MAX_BYTES)?;
    if infer::is_image(&data) && request.entry.size > MAX_BYTES {
        if request.entry.size > picture::MAX_FILE {
            return Ok(Body::Card("kind-image"));
        }
        data = archive::head(&request.path, picture::MAX_FILE)?;
    }
    let size = data.len() as u64;
    show(request, data, size, None, highlighter, picker, cancelled)
}

fn tree(request: &Request, cancelled: &dyn Fn() -> bool) -> io::Result<Body> {
    let mut lines = Vec::new();
    let read = |path: &std::path::Path| -> io::Result<Vec<Entry>> {
        let mut entries = list(path, Sort::default())?.entries;
        entries.retain(|e| request.show_hidden || !e.is_hidden());
        Ok(entries)
    };
    let top = read(&request.path)?;
    let count = top.len();
    for (i, entry) in top.into_iter().enumerate() {
        if lines.len() >= request.height || cancelled() {
            break;
        }
        let last = i + 1 == count;
        // Links are not entered: they may lead anywhere, even back here.
        let children = if entry.kind == crate::fs::Kind::Dir {
            read(&request.path.join(&entry.name)).unwrap_or_default()
        } else {
            Vec::new()
        };
        lines.push(Branch {
            guide: if last { "└── " } else { "├── " }.into(),
            entry,
        });
        let count = children.len();
        let room = request.height.saturating_sub(lines.len());
        for (i, entry) in children.into_iter().enumerate().take(room) {
            let trunk = if last { "    " } else { "│   " };
            let twig = if i + 1 == count {
                "└── "
            } else {
                "├── "
            };
            lines.push(Branch {
                guide: format!("{trunk}{twig}"),
                entry,
            });
        }
    }
    if lines.is_empty() {
        return Ok(Body::Card("kind-empty-dir"));
    }
    Ok(Body::Tree(lines))
}

fn file(
    request: &Request,
    highlighter: &mut Option<Highlighter>,
    picker: Option<&Picker>,
    cancelled: &dyn Fn() -> bool,
) -> io::Result<Body> {
    // Non-blocking, in case the path became a FIFO since it was listed.
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(&request.path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Ok(Body::Card("kind-not-file"));
    }
    let mut data = Vec::new();
    (&mut file).take(MAX_BYTES).read_to_end(&mut data)?;
    let size = meta.len();
    show(
        request,
        data,
        size,
        Some(file),
        highlighter,
        picker,
        cancelled,
    )
}

/// Draws the start of a file. `rest` gives what follows it.
fn show(
    request: &Request,
    mut data: Vec<u8>,
    size: u64,
    rest: Option<std::fs::File>,
    highlighter: &mut Option<Highlighter>,
    picker: Option<&Picker>,
    cancelled: &dyn Fn() -> bool,
) -> io::Result<Body> {
    if data.is_empty() {
        return Ok(Body::Card("kind-empty-file"));
    }
    // SVG is text and is shown as such.
    if infer::is_image(&data) {
        let picture = picker
            .filter(|_| size <= picture::MAX_FILE && !cancelled())
            .and_then(|picker| {
                if let Some(file) = rest {
                    let mut more = Vec::new();
                    file.take(picture::MAX_FILE).read_to_end(&mut more).ok()?;
                    data.extend(more);
                }
                let height = u16::try_from(request.height).unwrap_or(u16::MAX);
                picture::load(&data, picker, request.width, height)
            });
        return Ok(picture.map_or(Body::Card("kind-image"), Body::Image));
    }
    if is_binary(&data) {
        return Ok(Body::Card("kind-binary"));
    }
    let content = String::from_utf8_lossy(&data);
    let lines: Vec<String> = content
        .lines()
        .take(request.height)
        .map(|l| {
            let mut end = l.len().min(MAX_LINE);
            while !l.is_char_boundary(end) {
                end -= 1;
            }
            text::sanitize_line(&l[..end], TAB)
        })
        .collect();
    if cancelled() {
        return Ok(Body::Text(Vec::new()));
    }
    let highlighter = highlighter.get_or_insert_with(Highlighter::new);
    Ok(Body::Text(highlighter.highlight(
        &request.path,
        &lines,
        cancelled,
    )))
}

/// NUL bytes, or too much that is not UTF-8 and yet not Latin-1 text.
pub(crate) fn is_binary(data: &[u8]) -> bool {
    let head = &data[..data.len().min(8192)];
    if head.contains(&0) {
        return true;
    }
    let odd = head
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b | 0x08))
        .count();
    odd * 10 > head.len()
}

/// Handle to the preview thread.
pub struct Worker {
    requests: Sender<(u64, Request)>,
    latest: Arc<AtomicU64>,
}

impl Worker {
    pub fn start(picker: Option<Picker>, done: impl Fn(Preview) + Send + 'static) -> Self {
        let (requests, inbox) = mpsc::channel::<(u64, Request)>();
        let latest = Arc::new(AtomicU64::new(0));
        let current = latest.clone();
        let _ = std::thread::Builder::new()
            .name("preview".into())
            .spawn(move || {
                let mut highlighter = None;
                while let Ok(mut next) = inbox.recv() {
                    loop {
                        match inbox.recv_timeout(DEBOUNCE) {
                            Ok(newer) => next = newer,
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    let (id, request) = next;
                    let cancelled = || current.load(Ordering::Relaxed) != id;
                    let picker = picker.as_ref();
                    if let Some(preview) =
                        compute_with(&request, &mut highlighter, picker, &cancelled)
                    {
                        done(preview);
                    }
                }
            });
        Self { requests, latest }
    }

    /// Replaces whatever was being computed.
    pub fn request(&self, request: Request) {
        let id = self.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.requests.send((id, request));
    }

    pub fn cancel(&self) {
        self.latest.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn preview(dir: &Path, name: &str) -> Body {
        let entry = list(dir, Sort::default())
            .unwrap()
            .entries
            .into_iter()
            .find(|e| e.name == name)
            .unwrap();
        let request = Request {
            path: dir.join(name),
            entry,
            width: 40,
            height: 5,
            show_hidden: false,
            viewers: Arc::from([]),
            archives: true,
        };
        compute(&request, &mut None, &|| false).unwrap().body
    }

    fn plain(line: &Line) -> String {
        line.iter().map(|(_, t)| t.as_str()).collect()
    }

    #[test]
    fn text_has_colors_and_no_escapes() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("a.toml"),
            "[package]\n\tname = \"\x1b[31mx\"\n3\n4\n5\n6\n7\n",
        )
        .unwrap();
        let Body::Text(lines) = preview(tmp.path(), "a.toml") else {
            panic!("not text");
        };
        assert_eq!(lines.len(), 5);
        assert_eq!(plain(&lines[1]), "    name = \"␛[31mx\"");
        assert!(lines[1].iter().any(|(p, _)| p.color != lines[1][0].0.color));
    }

    #[test]
    fn binaries_directories_and_special_files() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("bin"), b"\x7fELF\0\0").unwrap();
        fs::write(tmp.path().join("nada"), b"").unwrap();
        fs::create_dir_all(tmp.path().join("d/e")).unwrap();
        fs::write(tmp.path().join("d/e/f"), b"").unwrap();
        fs::write(tmp.path().join("d/z"), b"").unwrap();
        rustix::fs::mknodat(
            rustix::fs::CWD,
            tmp.path().join("fifo"),
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR,
            0,
        )
        .unwrap();
        assert_eq!(preview(tmp.path(), "bin"), Body::Card("kind-binary"));
        assert_eq!(preview(tmp.path(), "nada"), Body::Card("kind-empty-file"));
        assert_eq!(preview(tmp.path(), "fifo"), Body::Card("kind-fifo"));
        let Body::Tree(lines) = preview(tmp.path(), "d") else {
            panic!("not a tree");
        };
        let shown: Vec<String> = lines
            .iter()
            .map(|b| format!("{}{}", b.guide, b.entry.name.to_string_lossy()))
            .collect();
        assert_eq!(shown, ["├── e", "│   └── f", "└── z"]);
    }

    #[test]
    fn only_the_last_request_is_answered() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..20 {
            fs::write(tmp.path().join(format!("f{i}")), "x\n").unwrap();
        }
        let entries = list(tmp.path(), Sort::default()).unwrap().entries;
        let (tx, rx) = mpsc::channel();
        let worker = Worker::start(None, move |p| {
            let _ = tx.send(p);
        });
        for entry in entries {
            worker.request(Request {
                path: tmp.path().join(&entry.name),
                entry,
                width: 40,
                height: 5,
                show_hidden: false,
                viewers: Arc::from([]),
                archives: true,
            });
        }
        let first = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(first.path.ends_with("f19"));
        assert!(rx.recv_timeout(Duration::from_millis(150)).is_err());
    }
}
