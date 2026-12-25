//! Zip and tar files read as folders. A path such as `a.tar.gz/dir/file`
//! names what is inside. Nothing here writes to an archive, and nothing
//! written while extracting can leave the directory it was asked for.
//! Blocks: call it from a worker.

use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::list::{Entry, Kind, Link, Listing};
use super::sort::Sort;
use crate::i18n::{Text, carried, failure};
use crate::ops::{cause, explain};

/// Members beyond this are not read: the index lives in memory.
const MAX_MEMBERS: usize = 500_000;
/// Links followed inside an archive before giving up.
const MAX_LINKS: usize = 16;
const MAX_TARGET: u64 = 4096;
/// Memory that the decoder of an xz file may ask for.
const XZ_LIMIT_KB: u32 = 256 * 1024;
const CHUNK: usize = 128 * 1024;
const CACHED: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    TarZst,
}

/// What the name of a file says it is.
pub fn format_of(name: &OsStr) -> Option<Format> {
    let name = name.as_bytes().to_ascii_lowercase();
    let ends = |suffixes: &[&str]| suffixes.iter().any(|s| name.ends_with(s.as_bytes()));
    Some(if ends(&[".zip", ".jar", ".war", ".ear"]) {
        Format::Zip
    } else if ends(&[".tar"]) {
        Format::Tar
    } else if ends(&[".tar.gz", ".tgz"]) {
        Format::TarGz
    } else if ends(&[".tar.bz2", ".tbz2", ".tbz"]) {
        Format::TarBz2
    } else if ends(&[".tar.xz", ".txz"]) {
        Format::TarXz
    } else if ends(&[".tar.zst", ".tzst"]) {
        Format::TarZst
    } else {
        return None;
    })
}

/// The archive that a path goes through, and what comes after it. A path to
/// the archive itself gives an empty rest.
pub fn split(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let found = path
        .ancestors()
        .find_map(|a| Some((a, fs::metadata(a).ok()?)));
    let (archive, meta) = found?;
    if !meta.is_file() || format_of(archive.file_name()?).is_none() {
        return None;
    }
    let inner = path.strip_prefix(archive).ok()?.to_path_buf();
    Some((archive.to_path_buf(), inner))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Dir,
    File,
    Symlink,
    /// Another name of a file of the archive.
    Hardlink,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub kind: NodeKind,
    pub size: u64,
    /// Permissions only.
    pub mode: u32,
    pub mtime: (i64, u32),
    /// Of a link.
    pub target: PathBuf,
    /// Which member of the archive holds its content.
    ordinal: Option<usize>,
    pub children: BTreeMap<OsString, usize>,
}

impl Node {
    fn directory(mtime: (i64, u32)) -> Self {
        Self {
            kind: NodeKind::Dir,
            size: 0,
            mode: 0o755,
            mtime,
            target: PathBuf::new(),
            ordinal: None,
            children: BTreeMap::new(),
        }
    }
}

/// The tree of an archive. The root is the first node.
#[derive(Debug)]
pub struct Index {
    pub nodes: Vec<Node>,
    /// Members that are not shown: their names lead outside, or they are
    /// devices or pipes.
    pub skipped: usize,
}

/// The parts of a member name. `None` if it could lead anywhere else.
fn parts(name: &[u8]) -> Option<Vec<OsString>> {
    if name.first() == Some(&b'/') || name.contains(&0) {
        return None;
    }
    let mut out = Vec::new();
    for part in name.split(|&b| b == b'/') {
        match part {
            b"" | b"." => {}
            b".." => return None,
            part => out.push(OsString::from_vec(part.to_vec())),
        }
    }
    Some(out)
}

impl Index {
    fn new(mtime: (i64, u32)) -> Self {
        Self {
            nodes: vec![Node::directory(mtime)],
            skipped: 0,
        }
    }

    /// Places a member, making the directories above it. A member below
    /// something that is not a directory is refused: writing it would go
    /// through a link.
    fn add(&mut self, name: &[u8], node: Node) {
        let Some(mut names) = parts(name) else {
            self.skipped += 1;
            return;
        };
        let Some(last) = names.pop() else { return };
        let mtime = self.nodes[0].mtime;
        let mut at = 0;
        for part in names {
            at = match self.nodes[at].children.get(&part) {
                Some(&next) if self.nodes[next].kind == NodeKind::Dir => next,
                Some(_) => {
                    self.skipped += 1;
                    return;
                }
                None => self.insert(at, part, Node::directory(mtime)),
            };
        }
        match self.nodes[at].children.get(&last) {
            // The last one with a name wins, as when extracting with `tar`,
            // but a directory with things in it stays one.
            Some(&old) => {
                if self.nodes[old].children.is_empty() {
                    self.nodes[old] = node;
                } else if node.kind == NodeKind::Dir {
                    let children = std::mem::take(&mut self.nodes[old].children);
                    self.nodes[old] = Node { children, ..node };
                } else {
                    self.skipped += 1;
                }
            }
            None => {
                self.insert(at, last, node);
            }
        }
    }

    fn insert(&mut self, parent: usize, name: OsString, node: Node) -> usize {
        let id = self.nodes.len();
        self.nodes.push(node);
        self.nodes[parent].children.insert(name, id);
        id
    }

    /// The node of a path, following the links to directories on the way.
    pub fn find(&self, inner: &Path) -> Option<usize> {
        let mut at = 0;
        let mut walked: Vec<OsString> = Vec::new();
        for part in inner.components() {
            let Component::Normal(part) = part else {
                return None;
            };
            if self.nodes[at].kind == NodeKind::Symlink {
                at = self.follow(&walked, at)?;
            }
            at = *self.nodes[at].children.get(part)?;
            walked.push(part.to_os_string());
        }
        Some(at)
    }

    /// Where a symbolic link leads, if it stays inside the archive. `path` is
    /// that of the link.
    fn follow(&self, path: &[OsString], link: usize) -> Option<usize> {
        let mut path = path.to_vec();
        let mut at = link;
        for _ in 0..MAX_LINKS {
            if self.nodes[at].kind != NodeKind::Symlink {
                return Some(at);
            }
            path.pop();
            for part in self.nodes[at].target.components() {
                match part {
                    Component::Normal(part) => path.push(part.to_os_string()),
                    Component::ParentDir => {
                        path.pop()?;
                    }
                    Component::CurDir => {}
                    Component::RootDir | Component::Prefix(_) => return None,
                }
            }
            at = 0;
            for part in &path {
                at = *self.nodes[at].children.get(part)?;
            }
        }
        None
    }

    /// The file that a hard link names.
    fn resolved(&self, at: usize) -> Option<&Node> {
        let mut node = &self.nodes[at];
        for _ in 0..MAX_LINKS {
            if node.kind != NodeKind::Hardlink {
                return (node.kind == NodeKind::File).then_some(node);
            }
            let names = parts(node.target.as_os_str().as_bytes())?;
            let mut next = 0;
            for part in &names {
                next = *self.nodes[next].children.get(part)?;
            }
            node = &self.nodes[next];
        }
        None
    }
}

/// Every decompressor of a `.zst` made of several frames, one after another.
struct Zstd<R: Read> {
    frame: Option<ruzstd::decoding::StreamingDecoder<R, ruzstd::decoding::FrameDecoder>>,
    source: Option<R>,
}

impl<R: io::BufRead> Read for Zstd<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        loop {
            if let Some(frame) = &mut self.frame {
                let n = frame.read(out)?;
                if n > 0 || out.is_empty() {
                    return Ok(n);
                }
                self.source = self.frame.take().map(|f| f.into_inner());
            }
            let Some(mut source) = self.source.take() else {
                return Ok(0);
            };
            if source.fill_buf()?.is_empty() {
                return Ok(0);
            }
            let frame = ruzstd::decoding::StreamingDecoder::new(source)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            self.frame = Some(frame);
        }
    }
}

fn tar_reader(file: File, format: Format) -> tar::Archive<Box<dyn Read>> {
    let file = BufReader::with_capacity(CHUNK, file);
    let reader: Box<dyn Read> = match format {
        Format::TarGz => Box::new(flate2::bufread::MultiGzDecoder::new(file)),
        Format::TarBz2 => Box::new(bzip2::bufread::MultiBzDecoder::new(file)),
        Format::TarXz => Box::new(lzma_rust2::XzReader::new_mem_limit(file, true, XZ_LIMIT_KB)),
        Format::TarZst => Box::new(Zstd {
            frame: None,
            source: Some(file),
        }),
        Format::Zip | Format::Tar => Box::new(file),
    };
    tar::Archive::new(reader)
}

fn zip_error(e: zip::result::ZipError) -> io::Error {
    use zip::result::ZipError as E;
    match e {
        E::UnsupportedArchive(E::PASSWORD_REQUIRED) | E::InvalidPassword => {
            failure("archive-password")
        }
        E::Io(e) => unreadable(e),
        e => unreadable(e.into()),
    }
}

/// What a library says about an archive, in our words. The errors of the disk
/// and those that stop the work go on as they are.
fn unreadable(e: io::Error) -> io::Error {
    let known = cause(&e);
    if known.raw_os_error().is_some() || carried(known).is_some() {
        return e;
    }
    match e.kind() {
        io::ErrorKind::Interrupted => e,
        io::ErrorKind::OutOfMemory => failure("archive-memory"),
        io::ErrorKind::Unsupported => failure("archive-method"),
        _ => failure("archive-damaged"),
    }
}

type Zip = zip::ZipArchive<BufReader<File>>;

fn open_zip(path: &Path) -> io::Result<Zip> {
    zip::ZipArchive::new(BufReader::new(File::open(path)?)).map_err(zip_error)
}

/// Seconds since 1970: the extended field if there is one, or else the local
/// time of MS-DOS.
fn zip_time<R: Read>(member: &zip::read::ZipFile<'_, R>) -> Option<i64> {
    let extended = member.extra_data_fields().find_map(|field| match field {
        zip::ExtraField::ExtendedTimestamp(t) => t.mod_time(),
        _ => None,
    });
    if let Some(seconds) = extended {
        return Some(i64::from(seconds));
    }
    let t = member.last_modified()?;
    let date = jiff::civil::DateTime::new(
        i16::try_from(t.year()).ok()?,
        i8::try_from(t.month()).ok()?,
        i8::try_from(t.day()).ok()?,
        i8::try_from(t.hour()).ok()?,
        i8::try_from(t.minute()).ok()?,
        i8::try_from(t.second()).ok()?,
        0,
    )
    .ok()?;
    let stamp = jiff::tz::TimeZone::system().to_timestamp(date).ok()?;
    Some(stamp.as_second())
}

fn read_zip(path: &Path, index: &mut Index) -> io::Result<()> {
    let mut zip = open_zip(path)?;
    if zip.len() > MAX_MEMBERS {
        return Err(too_many());
    }
    let fallback = index.nodes[0].mtime;
    for i in 0..zip.len() {
        let member = zip.by_index_raw(i).map_err(zip_error)?;
        // Without the flag of UTF-8 most programs of Linux write it anyway.
        let raw = member.name_raw();
        let name = match std::str::from_utf8(raw) {
            Ok(name) => name.as_bytes().to_vec(),
            Err(_) => member.name().map_err(zip_error)?.as_bytes().to_vec(),
        };
        let kind = if member.is_dir() {
            NodeKind::Dir
        } else if member.is_symlink() {
            NodeKind::Symlink
        } else {
            NodeKind::File
        };
        let usual = if kind == NodeKind::Dir { 0o755 } else { 0o644 };
        let mut node = Node {
            kind,
            size: member.size(),
            mode: member.unix_mode().map_or(usual, |m| m & 0o777),
            mtime: zip_time(&member).map_or(fallback, |s| (s, 0)),
            target: PathBuf::new(),
            ordinal: Some(i),
            children: BTreeMap::new(),
        };
        drop(member);
        if kind == NodeKind::Symlink {
            let mut target = Vec::new();
            // An encrypted link is shown broken.
            if let Ok(member) = zip.by_index(i) {
                member.take(MAX_TARGET).read_to_end(&mut target)?;
            }
            node.size = target.len() as u64;
            node.target = OsString::from_vec(target).into();
        }
        index.add(&name, node);
    }
    Ok(())
}

fn too_many() -> io::Error {
    failure("archive-too-many")
}

fn read_tar(path: &Path, format: Format, index: &mut Index) -> io::Result<()> {
    let mut archive = tar_reader(File::open(path)?, format);
    for (ordinal, member) in archive.entries()?.enumerate() {
        if ordinal >= MAX_MEMBERS {
            return Err(too_many());
        }
        let member = member?;
        let header = member.header();
        let kind = match header.entry_type() {
            tar::EntryType::Regular | tar::EntryType::Continuous | tar::EntryType::GNUSparse => {
                NodeKind::File
            }
            tar::EntryType::Directory => NodeKind::Dir,
            tar::EntryType::Symlink => NodeKind::Symlink,
            tar::EntryType::Link => NodeKind::Hardlink,
            tar::EntryType::XGlobalHeader => continue,
            _ => {
                index.skipped += 1;
                continue;
            }
        };
        let target = member
            .link_name_bytes()
            .map(|t| PathBuf::from(OsStr::from_bytes(&t)))
            .unwrap_or_default();
        let node = Node {
            kind,
            size: member.size(),
            mode: header.mode().unwrap_or(0o644) & 0o777,
            mtime: (
                header
                    .mtime()
                    .ok()
                    .and_then(|t| t.try_into().ok())
                    .unwrap_or(0),
                0,
            ),
            target,
            ordinal: Some(ordinal),
            children: BTreeMap::new(),
        };
        index.add(&member.path_bytes(), node);
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
struct Stamp {
    path: PathBuf,
    dev: u64,
    ino: u64,
    size: u64,
    mtime: (i64, i64),
}

static CACHE: Mutex<Vec<(Stamp, Arc<Index>)>> = Mutex::new(Vec::new());

/// The tree of an archive, read again only if the file has changed.
pub fn index(archive: &Path) -> io::Result<Arc<Index>> {
    let meta = fs::metadata(archive)?;
    let format = archive.file_name().and_then(format_of);
    let format = format.ok_or_else(|| failure("archive-not-one"))?;
    let stamp = Stamp {
        path: archive.to_path_buf(),
        dev: meta.dev(),
        ino: meta.ino(),
        size: meta.size(),
        mtime: (meta.mtime(), meta.mtime_nsec()),
    };
    let cache = || CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, found)) = cache().iter().find(|(s, _)| *s == stamp) {
        return Ok(found.clone());
    }
    let mut index = Index::new((meta.mtime(), 0));
    match format {
        Format::Zip => read_zip(archive, &mut index),
        _ => read_tar(archive, format, &mut index),
    }
    .map_err(unreadable)?;
    let index = Arc::new(index);
    let mut cache = cache();
    cache.retain(|(s, _)| s.path != stamp.path);
    cache.truncate(CACHED - 1);
    cache.insert(0, (stamp, index.clone()));
    Ok(index)
}

fn missing() -> io::Error {
    io::Error::from_raw_os_error(rustix::io::Errno::NOENT.raw_os_error())
}

fn not_a_directory() -> io::Error {
    io::Error::from_raw_os_error(rustix::io::Errno::NOTDIR.raw_os_error())
}

fn entry_of(
    index: &Index,
    names: &[OsString],
    name: &OsStr,
    at: usize,
    owner: (u32, u32),
) -> Entry {
    let node = &index.nodes[at];
    let file = index.resolved(at);
    let (kind, format) = match node.kind {
        NodeKind::Dir => (Kind::Dir, 0o040_000),
        NodeKind::File | NodeKind::Hardlink => (Kind::File, 0o100_000),
        NodeKind::Symlink => (Kind::Symlink, 0o120_000),
    };
    let link = (node.kind == NodeKind::Symlink).then(|| {
        let mut path = names.to_vec();
        path.push(name.to_os_string());
        let kind = index
            .follow(&path, at)
            .map(|to| match index.nodes[to].kind {
                NodeKind::Dir => Kind::Dir,
                _ => Kind::File,
            });
        Box::new(Link {
            target: node.target.clone(),
            kind,
        })
    });
    Entry {
        name: name.to_os_string(),
        dir: None,
        sign: None,
        kind,
        size: file.map_or(node.size, |f| f.size),
        mode: format | node.mode,
        uid: owner.0,
        gid: owner.1,
        mtime: node.mtime,
        link,
    }
}

/// A directory of an archive, or the archive itself, as a listing.
pub fn list(path: &Path, sort: Sort) -> io::Result<Listing> {
    let (archive, inner) = split(path).ok_or_else(not_a_directory)?;
    let meta = fs::metadata(&archive)?;
    let index = index(&archive)?;
    let mut at = index.find(&inner).ok_or_else(missing)?;
    let names: Vec<OsString> = inner.iter().map(OsStr::to_os_string).collect();
    if index.nodes[at].kind == NodeKind::Symlink {
        at = index.follow(&names, at).ok_or_else(missing)?;
    }
    if index.nodes[at].kind != NodeKind::Dir {
        return Err(not_a_directory());
    }
    let owner = (meta.uid(), meta.gid());
    let mut entries: Vec<Entry> = index.nodes[at]
        .children
        .iter()
        .map(|(name, &child)| entry_of(&index, &names, name, child, owner))
        .collect();
    sort.apply(&mut entries);
    Ok(Listing {
        dir: path.to_path_buf(),
        entries,
        sort,
        archive: Some(archive),
        outside: Vec::new(),
    })
}

/// Cancels, or waits while paused. It gets the bytes just written.
pub type Progress<'a> = dyn FnMut(u64) -> io::Result<()> + 'a;

/// What an extraction could not do.
#[derive(Debug, Default)]
pub struct Extracted {
    /// The destination asked for, and why.
    pub errors: Vec<(PathBuf, Text)>,
}

/// A file to write: where, with what permissions and date.
type Place = (PathBuf, u32, (i64, u32));

#[derive(Default)]
struct Plan {
    /// Parents first.
    dirs: Vec<Place>,
    /// Where each member goes.
    files: HashMap<usize, Vec<Place>>,
    links: Vec<(PathBuf, PathBuf)>,
    errors: Vec<(PathBuf, Text)>,
}

impl Plan {
    fn add(&mut self, index: &Index, at: usize, dest: PathBuf) {
        let mut todo = vec![(at, dest)];
        while let Some((at, dest)) = todo.pop() {
            let node = &index.nodes[at];
            match node.kind {
                NodeKind::Dir => {
                    self.dirs.push((dest.clone(), node.mode, node.mtime));
                    for (name, &child) in node.children.iter().rev() {
                        todo.push((child, dest.join(name)));
                    }
                }
                NodeKind::Symlink => self.links.push((node.target.clone(), dest)),
                NodeKind::File | NodeKind::Hardlink => {
                    match index.resolved(at).and_then(|f| f.ordinal) {
                        Some(ordinal) => {
                            let place = (dest, node.mode, node.mtime);
                            self.files.entry(ordinal).or_default().push(place);
                        }
                        None => self.errors.push((dest, "archive-dangling-link".into())),
                    }
                }
            }
        }
    }
}

fn time(mtime: (i64, u32)) -> Option<SystemTime> {
    let seconds = Duration::new(mtime.0.try_into().ok()?, mtime.1);
    SystemTime::UNIX_EPOCH.checked_add(seconds)
}

/// The failure is of the member, or of the whole extraction.
enum Failure {
    Member(io::Error),
    Stop(io::Error),
}

fn write_member(
    content: &mut dyn Read,
    places: &[Place],
    progress: &mut Progress<'_>,
) -> Result<(), Failure> {
    let (first, rest) = places.split_first().expect("at least one place");
    let create = |path: &Path| {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
    };
    let finish = |file: File, mode: u32, mtime| -> io::Result<()> {
        if let Some(mtime) = time(mtime) {
            file.set_times(FileTimes::new().set_modified(mtime))?;
        }
        // Readable by its owner whatever the archive says, and never setuid.
        file.set_permissions(fs::Permissions::from_mode(mode & 0o777 | 0o400))
    };
    let mut out = create(&first.0).map_err(Failure::Stop)?;
    let mut buffer = vec![0; CHUNK];
    loop {
        let n = match content.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                let _ = fs::remove_file(&first.0);
                return Err(Failure::Member(e));
            }
        };
        out.write_all(&buffer[..n]).map_err(Failure::Stop)?;
        progress(n as u64).map_err(Failure::Stop)?;
    }
    for (path, mode, mtime) in rest {
        let mut copy = create(path).map_err(Failure::Stop)?;
        let mut source = File::open(&first.0).map_err(Failure::Stop)?;
        io::copy(&mut source, &mut copy).map_err(Failure::Stop)?;
        finish(copy, *mode, *mtime).map_err(Failure::Stop)?;
    }
    finish(out, first.1, first.2).map_err(Failure::Stop)
}

/// Writes what is at each inner path to its destination, which must not
/// exist. One pass over the archive, whatever is asked for.
pub fn extract(
    archive: &Path,
    wanted: &[(PathBuf, PathBuf)],
    progress: &mut Progress<'_>,
) -> io::Result<Extracted> {
    let index = index(archive)?;
    let mut plan = Plan::default();
    for (inner, dest) in wanted {
        match index.find(inner) {
            Some(at) => plan.add(&index, at, dest.clone()),
            None => plan.errors.push((dest.clone(), "error-not-found".into())),
        }
    }
    // Directories first and links last: nothing is ever written through one.
    for (dir, ..) in &plan.dirs {
        fs::DirBuilder::new().mode(0o700).create(dir)?;
    }
    let format = archive.file_name().and_then(format_of);
    let mut errors = std::mem::take(&mut plan.errors);
    let mut files = std::mem::take(&mut plan.files);
    let mut wanted_members: Vec<usize> = files.keys().copied().collect();
    wanted_members.sort_unstable();
    let mut take = |ordinal: usize, content: io::Result<&mut dyn Read>| -> io::Result<()> {
        let Some(places) = files.remove(&ordinal) else {
            return Ok(());
        };
        let result = match content {
            Ok(content) => write_member(content, &places, progress),
            Err(e) => Err(Failure::Member(e)),
        };
        match result {
            Ok(()) => Ok(()),
            Err(Failure::Member(e)) => {
                let why = explain(&unreadable(e));
                errors.extend(places.into_iter().map(|(p, ..)| (p, why.clone())));
                Ok(())
            }
            Err(Failure::Stop(e)) => Err(e),
        }
    };
    match format {
        Some(Format::Zip) => {
            let mut zip = open_zip(archive)?;
            // Only what is asked for: a zip can be read in any order.
            for ordinal in wanted_members {
                match zip.by_index(ordinal) {
                    Ok(mut member) => take(ordinal, Ok(&mut member))?,
                    Err(e) => take(ordinal, Err(zip_error(e)))?,
                }
            }
        }
        Some(format) => {
            let mut tar = tar_reader(File::open(archive)?, format);
            for (ordinal, member) in tar.entries().map_err(unreadable)?.enumerate() {
                take(ordinal, Ok(&mut member.map_err(unreadable)?))?;
            }
        }
        None => return Err(failure("archive-not-one")),
    }
    for places in files.into_values() {
        errors.extend(
            places
                .into_iter()
                .map(|(p, ..)| (p, "archive-changed".into())),
        );
    }
    for (target, link) in &plan.links {
        if let Err(e) = symlink(target, link) {
            errors.push((link.clone(), explain(&e)));
        }
    }
    for (dir, mode, mtime) in plan.dirs.iter().rev() {
        let file = File::open(dir)?;
        if let Some(mtime) = time(*mtime) {
            file.set_times(FileTimes::new().set_modified(mtime))?;
        }
        // Its owner can always empty it.
        file.set_permissions(fs::Permissions::from_mode(mode & 0o777 | 0o700))?;
    }
    Ok(Extracted { errors })
}

/// Size in bytes and number of files of what would be extracted.
pub fn measure(archive: &Path, inner: &Path) -> io::Result<(u64, u64)> {
    let index = index(archive)?;
    let mut todo = vec![index.find(inner).ok_or_else(missing)?];
    let (mut files, mut bytes) = (0, 0u64);
    while let Some(at) = todo.pop() {
        match index.nodes[at].kind {
            NodeKind::Dir => todo.extend(index.nodes[at].children.values()),
            _ => {
                files += 1;
                bytes = bytes.saturating_add(index.resolved(at).map_or(0, |f| f.size));
            }
        }
    }
    Ok((files, bytes))
}

/// The start of a file inside an archive, for the preview.
pub fn head(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let (archive, inner) = split(path).ok_or_else(missing)?;
    let index = index(&archive)?;
    let at = index.find(&inner).ok_or_else(missing)?;
    let file = index
        .resolved(at)
        .and_then(|f| f.ordinal)
        .ok_or_else(|| failure("archive-not-file"))?;
    head_of(&archive, file, limit).map_err(unreadable)
}

fn head_of(archive: &Path, file: usize, limit: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    match archive.file_name().and_then(format_of) {
        Some(Format::Zip) => {
            let mut zip = open_zip(archive)?;
            let member = zip.by_index(file).map_err(zip_error)?;
            member.take(limit).read_to_end(&mut data)?;
        }
        Some(format) => {
            let mut tar = tar_reader(File::open(archive)?, format);
            let member = tar.entries()?.nth(file).ok_or_else(missing)?;
            member?.take(limit).read_to_end(&mut data)?;
        }
        None => return Err(not_a_directory()),
    }
    Ok(data)
}
