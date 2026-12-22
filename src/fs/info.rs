use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// The file system behind a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsInfo {
    pub kind: String,
    pub free: u64,
}

/// A line of the mount table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    pub point: PathBuf,
    pub kind: String,
    pub source: PathBuf,
}

/// Blocks, perhaps for long on a dead network mount: call it from a worker.
pub fn fs_info(dir: &Path) -> Option<FsInfo> {
    let mount = mount_of(dir)?;
    let stat = rustix::fs::statvfs(dir).ok()?;
    Some(FsInfo {
        kind: mount.kind,
        free: stat.f_bavail.saturating_mul(stat.f_frsize),
    })
}

/// The mount that holds a path.
pub fn mount_of(path: &Path) -> Option<Mount> {
    let real = fs::canonicalize(path).ok()?;
    find_mount(&fs::read("/proc/self/mountinfo").ok()?, &real)
}

/// The deepest mount that holds `path`; the last one wins when several share
/// the mount point. Device numbers are no use here: btrfs subvolumes have
/// their own.
fn find_mount(mounts: &[u8], path: &Path) -> Option<Mount> {
    let mut best: Option<Mount> = None;
    for line in mounts.split(|&b| b == b'\n') {
        let mut fields = line.split(|&b| b == b' ');
        let Some(point) = fields.nth(4).map(unescape) else {
            continue;
        };
        let mut rest = fields.skip_while(|f| *f != b"-").skip(1);
        let (Some(kind), Some(source)) = (rest.next(), rest.next()) else {
            continue;
        };
        let depth = |p: &Path| p.as_os_str().len();
        if path.starts_with(&point)
            && best
                .as_ref()
                .is_none_or(|b| depth(&point) >= depth(&b.point))
        {
            best = Some(Mount {
                point,
                kind: String::from_utf8_lossy(kind).into_owned(),
                source: unescape(source),
            });
        }
    }
    best
}

/// mountinfo writes blanks and backslashes as octal escapes.
fn unescape(field: &[u8]) -> PathBuf {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        if field[i] == b'\\'
            && let Some(code) = field.get(i + 1..i + 4)
            && let Some(byte) = std::str::from_utf8(code)
                .ok()
                .and_then(|c| u8::from_str_radix(c, 8).ok())
        {
            out.push(byte);
            i += 4;
        } else {
            out.push(field[i]);
            i += 1;
        }
    }
    PathBuf::from(OsString::from_vec(out))
}

/// User and group names from `/etc`.
#[derive(Debug, Clone, Default)]
pub struct Users {
    users: HashMap<u32, String>,
    groups: HashMap<u32, String>,
}

impl Users {
    pub fn load() -> Self {
        let read = |path: &str| fs::read(path).unwrap_or_default();
        Self::parse(&read("/etc/passwd"), &read("/etc/group"))
    }

    pub fn parse(passwd: &[u8], group: &[u8]) -> Self {
        Self {
            users: parse_ids(passwd),
            groups: parse_ids(group),
        }
    }

    pub fn user(&self, id: u32) -> String {
        self.users.get(&id).cloned().unwrap_or(id.to_string())
    }

    pub fn group(&self, id: u32) -> String {
        self.groups.get(&id).cloned().unwrap_or(id.to_string())
    }
}

fn parse_ids(data: &[u8]) -> HashMap<u32, String> {
    let mut ids = HashMap::new();
    for line in String::from_utf8_lossy(data).lines() {
        let mut fields = line.split(':');
        if let (Some(name), Some(id)) = (fields.next(), fields.nth(1))
            && let Ok(id) = id.parse()
        {
            ids.entry(id)
                .or_insert_with(|| crate::text::sanitize(name).into_owned());
        }
    }
    ids
}

/// The sum of the sizes under a directory, without following links.
pub fn directory_size(dir: &Path) -> std::io::Result<u64> {
    let mut total = 0;
    let mut stack: Vec<PathBuf> = vec![dir.to_path_buf()];
    let mut first = true;
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if first => return Err(e),
            Err(_) => continue,
        };
        first = false;
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deepest_mount_wins() {
        let mounts = b"1 0 0:1 / / rw shared:1 - ext4 /dev/a rw\n\
            2 1 0:2 / /run/mi\\040disco rw - btrfs /dev/b rw\n";
        let kind = |p: &str| find_mount(mounts, Path::new(p)).unwrap().kind;
        assert_eq!(kind("/home"), "ext4");
        assert_eq!(kind("/run/mi disco/x"), "btrfs");
        assert_eq!(kind("/run/mi disco2"), "ext4");
    }

    #[test]
    fn sizes_add_up_without_following_links() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("d")).unwrap();
        fs::write(tmp.path().join("a"), [0; 10]).unwrap();
        fs::write(tmp.path().join("d/b"), [0; 5]).unwrap();
        std::os::unix::fs::symlink("/", tmp.path().join("raiz")).unwrap();
        assert_eq!(directory_size(tmp.path()).unwrap(), 16);
    }
}
