//! The copy engine without the interface, for `scripts/bench.sh` and for the
//! tests that kill it or limit its disk.
//!
//! copy [--move] [--no-clone] [--no-range] [--threads N] [--slow MS] FROM... DIR TRASH

use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ferruxe::i18n::Lang;
use ferruxe::ops::{Control, Engine, Item, Mode, Request, Sys, Trash};
use rustix::io::Errno;

#[derive(Default)]
struct Limited {
    no_clone: bool,
    no_range: bool,
    slow: u64,
}

impl Sys for Limited {
    fn clone_file(&self, from: &File, to: &File) -> io::Result<()> {
        if self.no_clone {
            return Err(Errno::OPNOTSUPP.into());
        }
        Ok(rustix::fs::ioctl_ficlone(to, from)?)
    }

    fn copy_range(&self, from: &File, to: &File, offset: u64, len: usize) -> io::Result<usize> {
        if self.no_range {
            return Err(Errno::OPNOTSUPP.into());
        }
        let (mut a, mut b) = (offset, offset);
        let done = rustix::fs::copy_file_range(from, Some(&mut a), to, Some(&mut b), len)?;
        Ok(done)
    }

    fn write(&self, to: &File, data: &[u8], offset: u64) -> io::Result<()> {
        if self.slow > 0 {
            std::thread::sleep(Duration::from_millis(self.slow));
        }
        std::os::unix::fs::FileExt::write_all_at(to, data, offset)
    }
}

fn main() {
    let mut sys = Limited::default();
    let mut mode = Mode::Copy;
    let mut threads = 4;
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || {
            let value = args.next().expect("a number");
            value
                .to_str()
                .and_then(|v| v.parse().ok())
                .expect("a number")
        };
        match arg.to_str() {
            Some("--move") => mode = Mode::Move,
            Some("--no-clone") => sys.no_clone = true,
            Some("--no-range") => sys.no_range = true,
            Some("--threads") => threads = number() as usize,
            Some("--slow") => sys.slow = number(),
            _ => paths.push(arg.into()),
        }
    }
    let trash = paths.pop().expect("FROM... DIR TRASH");
    let dir = paths.pop().expect("FROM... DIR TRASH");
    let items = paths
        .into_iter()
        .map(|from| Item {
            to: dir.join(from.file_name().expect("a name")),
            from,
            mode,
        })
        .collect();
    let engine = Engine {
        sys: Arc::new(sys),
        trash: Trash::new(trash),
        threads,
    };
    let report = engine.run(&Request::Transfer(items), &Control::default());
    let words = Lang::Es.catalog();
    for (path, error) in &report.errors {
        eprintln!("{}: {}", path.display(), words.text(error));
    }
    for warning in &report.warnings {
        eprintln!("aviso: {}", words.text(warning));
    }
    println!("{} hechos, {} fallos", report.done, report.failed);
    std::process::exit(i32::from(report.failed > 0));
}
