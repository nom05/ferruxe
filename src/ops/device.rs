use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::fs::mount_of;

/// The disk behind a path, as far as it matters to copy to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The same for every partition of a disk.
    pub id: String,
    /// Better served by one thread: it seeks, or every call is a round trip.
    pub slow: bool,
    /// It may be unplugged as soon as we say that we are done.
    pub removable: bool,
}

const REMOTE: [&str; 10] = [
    "nfs",
    "nfs4",
    "cifs",
    "smb3",
    "9p",
    "ceph",
    "afs",
    "virtiofs",
    "davfs",
    "glusterfs",
];

/// Blocks: call it from a worker.
pub fn device(path: &Path) -> Device {
    let Some(mount) = mount_of(path) else {
        return Device {
            id: "?".into(),
            slow: false,
            removable: false,
        };
    };
    let remote = REMOTE.contains(&mount.kind.as_str()) || mount.kind.starts_with("fuse");
    let block = (!remote)
        .then(|| fs::metadata(&mount.source).ok())
        .flatten()
        .map(|m| m.rdev())
        .filter(|&rdev| rdev != 0)
        .and_then(|rdev| disk(&format!("{}:{}", major(rdev), minor(rdev))));
    match block {
        Some(disk) => Device {
            slow: read(&disk, "queue/rotational") == "1" || is_usb(&disk),
            removable: read(&disk, "removable") == "1" || is_usb(&disk),
            id: disk.to_string_lossy().into_owned(),
        },
        None => Device {
            id: format!("{}:{}", mount.kind, mount.point.display()),
            slow: remote,
            removable: false,
        },
    }
}

fn major(device: u64) -> u32 {
    rustix::fs::major(device)
}

fn minor(device: u64) -> u32 {
    rustix::fs::minor(device)
}

/// The physical disk under a partition, a volume or an encrypted layer.
fn disk(number: &str) -> Option<PathBuf> {
    let mut node = fs::canonicalize(format!("/sys/dev/block/{number}")).ok()?;
    for _ in 0..16 {
        let below = fs::read_dir(node.join("slaves"))
            .ok()
            .and_then(|mut d| d.next())
            .and_then(Result::ok);
        if let Some(below) = below {
            node = fs::canonicalize(below.path()).ok()?;
        } else if node.join("partition").exists() {
            node = node.parent()?.to_path_buf();
        } else {
            break;
        }
    }
    Some(node)
}

fn read(disk: &Path, name: &str) -> String {
    fs::read_to_string(disk.join(name))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn is_usb(disk: &Path) -> bool {
    disk.components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with("usb"))
}
