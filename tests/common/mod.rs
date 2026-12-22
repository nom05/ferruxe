//! Drives the state as the program does, but one effect after another and
//! only inside a temporary directory.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use ferruxe::config::{self, Loaded, state as saved};
use ferruxe::core::{Effect, Message, State};
use ferruxe::fs::{FsInfo, Kind, Users, list};
use ferruxe::input::parse_keys;
use ferruxe::preview;
use ferruxe::ui::{self, Depth, Screen};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;

pub struct Harness {
    pub state: State,
    pub home: PathBuf,
    /// Effects that belong to the rest of the program.
    pub others: Vec<Effect>,
    tmp: TempDir,
}

/// 2026/12/21 10:00:00 UTC.
pub const TIME: u64 = 1_797_847_200;

pub fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = fs::File::create(path).unwrap();
    std::io::Write::write_all(&mut &file, content.as_bytes()).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(TIME))
        .unwrap();
}

impl Harness {
    /// `f01` to `f20`, with the cursor on `f01`.
    pub fn twenty() -> Self {
        Self::new((120, 40), "", |home| {
            for i in 1..=20 {
                write(&home.join(format!("d/f{i:02}")), &format!("fichero {i}\n"));
            }
            home.join("d")
        })
    }

    pub fn new(size: (u16, u16), config: &str, fill: impl FnOnce(&Path) -> PathBuf) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap().join("nom05");
        fs::create_dir(&home).unwrap();
        let start = fill(&home);
        let (config, diagnostics) = config::parse(config, Path::new("config.toml"), &home);
        let loaded = Loaded {
            config,
            diagnostics,
            ..Loaded::default()
        };
        let mut state = State::new(loaded, home.clone(), size);
        state.users = Users::parse(b"nom05:x:1000:1000::/:/bin/sh", b"nom05:x:1000:");
        let effects = state.start(&[start], &saved::State::default(), &home);
        let mut harness = Self {
            state,
            home,
            others: Vec::new(),
            tmp,
        };
        harness.carry_out(effects);
        harness
    }

    pub fn carry_out(&mut self, effects: Vec<Effect>) {
        let mut queue = VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            let message = match effect {
                Effect::List { id, dir, sort } => {
                    let result = list(&dir, sort).map_err(|e| e.to_string()).map(|mut l| {
                        // What depends on the machine that runs the test.
                        for e in &mut l.entries {
                            (e.uid, e.gid) = (1000, 1000);
                            if e.kind == Kind::Symlink {
                                e.mtime = (TIME as i64, 0);
                            }
                            if e.kind == Kind::Dir {
                                e.size = 4096;
                                e.mode = 0o040_755;
                                e.mtime = (TIME as i64, 0);
                            } else if e.kind == Kind::File {
                                let run = e.mode & 0o100 != 0;
                                e.mode = if run { 0o100_755 } else { 0o100_644 };
                            }
                        }
                        Arc::new(l)
                    });
                    Message::Listed { id, result }
                }
                Effect::FsInfo(dir) => Message::FsInfo {
                    dir,
                    info: FsInfo {
                        kind: "btrfs".into(),
                        free: 412_000_000_000,
                    },
                },
                Effect::Preview(request) => Message::Previewed(
                    preview::compute(&request, &mut None, &|| false).expect("not cancelled"),
                ),
                Effect::Watch(_) | Effect::CancelPreview => continue,
                other => {
                    self.others.push(other);
                    continue;
                }
            };
            queue.extend(self.state.message(message));
        }
    }

    pub fn keys(&mut self, text: &str) -> &mut Self {
        for key in parse_keys(text).unwrap() {
            self.state.push_key(key);
            while let Some(effects) = self.state.step(true) {
                self.carry_out(effects);
            }
        }
        self
    }

    pub fn timeout(&mut self) -> &mut Self {
        let effects = self.state.timeout();
        self.carry_out(effects);
        self
    }

    pub fn changed(&mut self, dir: &Path) {
        let effects = self.state.message(Message::DirChanged(dir.to_path_buf()));
        self.carry_out(effects);
    }

    pub fn cursor(&self) -> String {
        self.state
            .pane()
            .current()
            .map(|e| e.name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The directory shown, from the home of the test.
    pub fn dir(&self) -> String {
        self.state.display_path(&self.state.pane().dir)
    }

    pub fn notice(&self) -> String {
        self.state
            .notice
            .as_ref()
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    }

    pub fn terminal(&self, depth: Depth) -> Terminal<TestBackend> {
        let (width, height) = self.state.size;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let screen = Screen {
            depth,
            zone: jiff::tz::TimeZone::UTC,
        };
        terminal
            .draw(|frame| ui::draw(frame, &self.state, &screen))
            .unwrap();
        terminal
    }

    pub fn screen(&self) -> String {
        self.terminal(Depth::True).backend().to_string()
    }
}
