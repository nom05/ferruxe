//! What changes files: operators, registers, undo, and the windows that ask.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Bulk, Effect, Goal, Mode, Pending, Severity, State, Then};
use crate::claude::open::Start;
use crate::fs::{Entry, Kind};
use crate::i18n::Text;
use crate::input::{Command, Key, KeyCode, LineEdit, LineOutcome, Operator, Target};
use crate::multiplexer::Spot;
use crate::ops::{
    Answer, Choice, Conflict, Event, Item, JobState, JobView, Journal, Mode as Transfer, Report,
    Request, Step, outermost, told_apart,
};

/// What a conflict offers, with the message that has its name and its key.
pub const CHOICES: [(Choice, &str); 5] = [
    (Choice::Overwrite, "choice-overwrite"),
    (Choice::Skip, "choice-skip"),
    (Choice::Rename, "choice-rename"),
    (Choice::Newest, "choice-newest"),
    (Choice::Merge, "choice-merge"),
];
pub const COMPARE: &str = "choice-compare";

/// The register that every operation writes to.
pub const UNNAMED: char = '"';

/// A file in a register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub path: PathBuf,
    /// The name it had: the one in the trash may be another.
    pub name: OsString,
    /// Cut: putting it takes it out of the trash.
    pub trashed: bool,
}

/// Orders for the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobOrder {
    TogglePause(u64),
    Cancel(u64),
    Shift { id: u64, up: bool },
    Answer(u64, Answer),
    Dismiss(u64),
}

/// What a yes would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    DeleteForever(Vec<PathBuf>),
    /// The trash of the user, and that of the file system of `near`.
    EmptyTrash {
        near: PathBuf,
    },
    Quit {
        save: bool,
    },
    /// What Claude looks at leaves the machine.
    Claude(Start),
    /// Some would land on others of the same operation. A yes gives them the
    /// numbers that the request already has.
    SameNames {
        n: usize,
        name: OsString,
        title: Text,
        done: &'static str,
        request: Request,
    },
    /// The list of names was wrong.
    EditAgain {
        why: Text,
        bulk: Bulk,
        text: Vec<u8>,
    },
}

#[derive(Debug, Clone)]
pub struct Rename {
    pub from: PathBuf,
    pub line: LineEdit,
    /// Extension that is not being edited.
    pub suffix: String,
}

/// Before this, how long an operation will take is not known.
const SETTLED: Duration = Duration::from_secs(5);
/// What has more than this to go is worth a warning.
const LONG: Duration = Duration::from_secs(60);

/// An operation under way.
#[derive(Debug, Clone)]
pub(super) struct Operation {
    title: Text,
    /// The message for when it is over; its title does if there is none.
    done: Option<&'static str>,
    after: After,
    /// Keys handled when it began: a window never opens over later ones.
    typed: u64,
    /// The files that it gives another name.
    pub(super) renames: HashSet<PathBuf>,
    /// If it copies files, or moves them.
    moves: Option<bool>,
    /// Since when it is seen running.
    since: Option<Duration>,
    /// The user knows that it needs the connection.
    warned: bool,
}

#[derive(Debug, Clone)]
pub(super) enum After {
    /// Fill the registers.
    Cut(Option<char>),
    Record,
    /// Nothing to undo.
    Forget,
    /// The trash is gone.
    Emptied,
    Undo(Journal),
    Redo(Journal),
}

/// What `.` does again.
#[derive(Debug, Clone, Copy)]
pub(super) enum Change {
    Operate(Operator, Option<char>, Target),
    Run(Command, Option<char>),
}

/// Bytes that are not UTF-8 are edited as characters of a private plane, and
/// come back as they were. Those characters themselves go byte by byte.
const PRIVATE: u32 = 0x10_FF00;

fn is_private(c: char) -> bool {
    u32::from(c) >= PRIVATE
}

pub fn editable(name: &OsStr) -> String {
    let escape = |b: u8| char::from_u32(PRIVATE + u32::from(b)).expect("inside the last plane");
    let mut out = String::new();
    for chunk in name.as_bytes().utf8_chunks() {
        for c in chunk.valid().chars() {
            if is_private(c) {
                out.extend(c.encode_utf8(&mut [0; 4]).bytes().map(escape));
            } else {
                out.push(c);
            }
        }
        out.extend(chunk.invalid().iter().map(|b| escape(*b)));
    }
    out
}

fn name_of(text: &str) -> OsString {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        if is_private(c) {
            out.push((u32::from(c) - PRIVATE) as u8);
        } else {
            out.extend(c.encode_utf8(&mut [0; 4]).bytes());
        }
    }
    OsString::from_vec(out)
}

/// What is being typed, for the screen.
pub fn shown(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if is_private(c) { '\u{fffd}' } else { c })
        .collect();
    crate::text::sanitize(&text).into_owned()
}

pub(super) fn check_name(name: &OsStr) -> Result<(), &'static str> {
    match name.as_bytes() {
        b"" => Err("name-empty"),
        b"." | b".." => Err("name-reserved"),
        name if name.contains(&b'/') => Err("name-slash"),
        name if name.contains(&0) => Err("name-nul"),
        _ => Ok(()),
    }
}

/// The first name that several files wanted, and how many wanted one that was
/// not only theirs.
pub(super) fn first_renamed(
    pairs: &[(PathBuf, PathBuf)],
    apart: &[PathBuf],
) -> Option<(OsString, usize)> {
    let renamed = pairs.iter().zip(apart).filter(|((_, to), new)| to != *new);
    let wanted: HashSet<&PathBuf> = renamed.map(|((_, to), _)| to).collect();
    let mut all = pairs.iter().filter(|(_, to)| wanted.contains(to));
    let (_, first) = all.next()?;
    let name = first.file_name().unwrap_or_default().to_os_string();
    Some((name, 1 + all.count()))
}

impl State {
    // --- Choosing files --------------------------------------------------

    /// Files of a range, in the order of the list. Also puts the cursor on
    /// the first one, as Vim does.
    pub(super) fn take(&mut self, target: Target) -> Result<Vec<PathBuf>, Text> {
        let taken = self.take_with_kinds(target)?;
        Ok(taken.into_iter().map(|(path, _)| path).collect())
    }

    /// With what each one is or leads to, if it leads to something.
    fn take_with_kinds(&mut self, target: Target) -> Result<Vec<(PathBuf, Option<Kind>)>, Text> {
        let pane = self.pane();
        let last = pane.len().saturating_sub(1);
        let with_kind = |e: &Entry| {
            (
                pane.path_of(e),
                e.link.as_ref().map_or(Some(e.kind), |l| l.kind),
            )
        };
        let (from, to) = match target {
            Target::Motion(motion, count) => {
                let to = self.resolve(motion, count, false)?;
                (pane.cursor.min(to), pane.cursor.max(to))
            }
            Target::Lines(_) if !pane.marked.is_empty() => {
                let paths: Vec<_> = pane.marked_entries().map(with_kind).collect();
                if paths.len() < pane.marked.len() {
                    return Err("marked-hidden".into());
                }
                self.pane_mut().marked.clear();
                return Ok(paths);
            }
            Target::Lines(n) => {
                let n = n.max(1);
                (pane.cursor, pane.cursor.saturating_add(n - 1).min(last))
            }
            Target::Selection => pane.selection().unwrap_or((pane.cursor, pane.cursor)),
        };
        let entries = (from..=to).filter_map(|i| pane.entry(i));
        let paths: Vec<_> = entries.map(with_kind).collect();
        if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
        }
        if paths.is_empty() {
            return Err("no-file".into());
        }
        self.pane_mut().cursor = from;
        Ok(paths)
    }

    /// Those that a command without a range works on.
    pub(super) fn chosen(&mut self) -> Result<Vec<PathBuf>, Text> {
        let target = if matches!(self.mode, Mode::Visual) {
            Target::Selection
        } else {
            Target::Lines(1)
        };
        self.take(target)
    }

    // --- The editor at the side ------------------------------------------

    pub(super) fn edit_beside(&mut self, count: usize, spot: Spot) {
        if self.choosing {
            return self.open_current();
        }
        if self.pane().is_archive() {
            let pane = self.pane();
            let file = pane.current().filter(|e| e.kind == Kind::File);
            return match file.map(|e| pane.path_of(e)) {
                Some(path) => self.open(Effect::Extract {
                    path,
                    then: Then::Beside(spot),
                }),
                None => self.warn("not-regular"),
            };
        }
        let target = if matches!(self.mode, Mode::Visual) {
            Target::Selection
        } else {
            Target::Lines(count)
        };
        let taken = match self.take_with_kinds(target) {
            Ok(taken) => taken,
            Err(why) => return self.warn(why),
        };
        let only_dirs = taken.iter().all(|(_, kind)| *kind == Some(Kind::Dir));
        let files = taken
            .into_iter()
            .filter(|(_, kind)| *kind == Some(Kind::File));
        let paths: Vec<PathBuf> = files.map(|(path, _)| path).collect();
        if !paths.is_empty() {
            let dir = self.pane().dir().to_path_buf();
            self.open(Effect::Beside { paths, dir, spot });
        } else if only_dirs {
            self.warn("beside-directories");
        } else {
            self.warn("not-regular");
        }
    }

    // --- Operators -------------------------------------------------------

    pub(super) fn operate(&mut self, operator: Operator, register: Option<char>, target: Target) {
        if operator != Operator::Yank && self.refuse_in_archive() {
            return;
        }
        let selected = match target {
            Target::Selection => self.pane().selection().map_or(1, |(a, b)| b - a + 1),
            _ => 1,
        };
        let paths = match self.take(target) {
            Ok(paths) => paths,
            Err(message) => return self.warn(message),
        };
        if operator != Operator::Yank {
            // As in Vim, a selection is repeated by its size.
            let again = match target {
                Target::Selection => Target::Lines(selected),
                other => other,
            };
            self.last_change = Some(Change::Operate(operator, register, again));
        }
        // A directory takes along what it holds.
        let paths = outermost(paths);
        self.apply(operator, register, paths);
    }

    pub(super) fn apply(
        &mut self,
        operator: Operator,
        register: Option<char>,
        paths: Vec<PathBuf>,
    ) {
        let n = paths.len();
        match operator {
            Operator::Yank => {
                let held = paths
                    .into_iter()
                    .map(|path| Held {
                        name: path.file_name().unwrap_or_default().to_os_string(),
                        trashed: false,
                        path,
                    })
                    .collect();
                self.store(register, held);
                self.info(Text::new("yanked").with("n", n));
            }
            Operator::Delete if self.config.trash => {
                let title = Text::new("job-trash").with("n", n);
                self.submit(
                    title,
                    "done-trash",
                    After::Cut(register),
                    Request::Trash(paths),
                );
            }
            Operator::Delete | Operator::DeleteForever => {
                self.mode = Mode::Confirm(Question::DeleteForever(paths));
            }
        }
    }

    fn store(&mut self, register: Option<char>, held: Vec<Held>) {
        let held = match register {
            Some(name) if name.is_ascii_uppercase() => {
                let name = name.to_ascii_lowercase();
                let mut all = self.registers.get(&name).cloned().unwrap_or_default();
                all.retain(|old| !held.iter().any(|new| new.path == old.path));
                all.extend(held);
                all
            }
            _ => held,
        };
        if let Some(name) = register.filter(|c| *c != UNNAMED) {
            self.registers
                .insert(name.to_ascii_lowercase(), held.clone());
        }
        self.registers.insert(UNNAMED, held);
    }

    fn held(&self, register: Option<char>) -> Result<Vec<Held>, Text> {
        if self
            .operations
            .values()
            .any(|o| matches!(o.after, After::Cut(_)))
        {
            return Err("still-cutting".into());
        }
        let name = register.unwrap_or(UNNAMED).to_ascii_lowercase();
        match self.registers.get(&name) {
            Some(held) if !held.is_empty() => Ok(held.clone()),
            _ if name == UNNAMED => Err("nothing-to-put".into()),
            _ => Err(Text::new("register-empty").with("name", name)),
        }
    }

    pub(super) fn put(&mut self, command: Command, register: Option<char>) {
        if self.refuse_in_archive() || self.refuse_in_list() {
            return;
        }
        let held = match self.held(register) {
            Ok(held) => held,
            Err(message) => return self.warn(message),
        };
        self.last_change = Some(Change::Run(command, register));
        let dir = self.pane().dir().to_path_buf();
        let place = self.display_path(&dir);
        if matches!(command, Command::LinkAbsolute | Command::LinkRelative) {
            if held.iter().any(|h| h.trashed) {
                return self.warn("no-link-to-trash");
            }
            let mut items: Vec<_> = held
                .into_iter()
                .map(|h| (h.path, dir.join(h.name)))
                .collect();
            let apart = told_apart(&items, false);
            let repeated = apart.as_ref().and_then(|to| first_renamed(&items, to));
            for (item, to) in items.iter_mut().zip(apart.unwrap_or_default()) {
                item.1 = to;
            }
            let title = Text::new("job-link")
                .with("n", items.len())
                .with("place", place);
            let relative = command == Command::LinkRelative;
            let request = Request::Link { items, relative };
            return self.submit_apart(repeated, title, "done-link", request);
        }
        let all = command == Command::PutMove;
        let items: Vec<Item> = held
            .into_iter()
            .map(|h| Item {
                from: h.path,
                to: dir.join(h.name),
                mode: if all || h.trashed {
                    Transfer::Move
                } else {
                    Transfer::Copy
                },
            })
            .collect();
        self.transfer(items, &dir);
    }

    fn transfer(&mut self, mut items: Vec<Item>, dir: &Path) {
        let moves = items.iter().all(|i| i.mode == Transfer::Move);
        let pairs: Vec<_> = (items.iter().map(|i| (i.from.clone(), i.to.clone()))).collect();
        let apart = told_apart(&pairs, moves);
        let repeated = apart.as_ref().and_then(|to| first_renamed(&pairs, to));
        for (item, to) in items.iter_mut().zip(apart.unwrap_or_default()) {
            item.to = to;
        }
        items.retain(|i| i.mode == Transfer::Copy || i.from != i.to);
        if items.is_empty() {
            return self.warn("already-there");
        }
        let copies = items.iter().any(|i| i.mode == Transfer::Copy);
        let (title, done) = if copies {
            ("job-copy", "done-copy")
        } else {
            ("job-move", "done-move")
        };
        let title = Text::new(title)
            .with("n", items.len())
            .with("place", self.display_path(dir));
        self.submit_apart(repeated, title, done, Request::Transfer(items));
    }

    /// Starts at once, or asks if some names had to change. `repeated` is one
    /// of those names, and how many there are.
    pub(super) fn submit_apart(
        &mut self,
        repeated: Option<(OsString, usize)>,
        title: Text,
        done: &'static str,
        request: Request,
    ) {
        match repeated {
            None => self.submit(title, done, After::Record, request),
            Some((name, n)) => {
                self.mode = Mode::Confirm(Question::SameNames {
                    n,
                    name,
                    title,
                    done,
                    request,
                });
            }
        }
    }

    pub(super) fn send_to_other(&mut self, mode: Transfer) {
        let tab = self.current_tab();
        let other = &tab.panes[1 - tab.active];
        let dir = other.dir().to_path_buf();
        if other.is_archive() || (mode == Transfer::Move && self.pane().is_archive()) {
            return self.refuse_archive();
        }
        if other.is_list() {
            return self.refuse_list();
        }
        let paths = match self.chosen() {
            Ok(paths) => outermost(paths),
            Err(message) => return self.warn(message),
        };
        let items = paths
            .into_iter()
            .map(|from| Item {
                to: dir.join(from.file_name().unwrap_or_default()),
                from,
                mode,
            })
            .collect();
        self.transfer(items, &dir);
    }

    pub(super) fn repeat(&mut self, count: Option<usize>) {
        match self.last_change {
            Some(Change::Operate(operator, register, target)) => {
                let target = match (target, count) {
                    (Target::Lines(_), Some(n)) => Target::Lines(n),
                    (Target::Motion(motion, _), Some(n)) => Target::Motion(motion, Some(n)),
                    (target, _) => target,
                };
                self.operate(operator, register, target);
            }
            Some(Change::Run(command, register)) => self.put(command, register),
            None => self.warn("nothing-to-repeat"),
        }
    }

    pub(super) fn yank_path(&mut self, whole_dir: bool) {
        let paths = if whole_dir {
            vec![self.pane().current_dir().to_path_buf()]
        } else {
            match self.chosen() {
                Ok(paths) => paths,
                Err(message) => return self.warn(message),
            }
        };
        let text = paths
            .iter()
            .map(|p| p.as_os_str().as_bytes())
            .collect::<Vec<_>>()
            .join(&b'\n');
        self.info(match paths.as_slice() {
            [path] => Text::new("clipboard-path").with("path", self.display_path(path)),
            _ => Text::new("clipboard-paths").with("n", paths.len()),
        });
        self.effects.push(Effect::Clipboard(text));
    }

    // --- Undo ------------------------------------------------------------

    pub(super) fn undo(&mut self, redo: bool) {
        if !self.operations.is_empty() {
            return self.warn("undo-busy");
        }
        let stack = if redo {
            &mut self.undone
        } else {
            &mut self.done
        };
        let Some(journal) = stack.pop() else {
            return self.warn(if redo {
                "nothing-to-redo"
            } else {
                "nothing-to-undo"
            });
        };
        let title = journal.title.clone();
        let request = Request::Invert(journal.clone());
        let after = if redo {
            After::Redo(journal)
        } else {
            After::Undo(journal)
        };
        self.submit(title, "", after, request);
    }

    /// The other steps recognise what came back from another disk.
    fn follow(&mut self, old: &Journal, new: &Journal) {
        let renewed = old.renewed(&new.steps);
        for journal in self.done.iter_mut().chain(&mut self.undone) {
            journal.follow(&renewed);
        }
    }

    fn record(&mut self, journal: Journal) {
        self.done.push(journal);
        let extra = self.done.len().saturating_sub(self.config.undo_levels);
        self.done.drain(..extra);
    }

    // --- The queue -------------------------------------------------------

    pub(super) fn submit(
        &mut self,
        title: Text,
        done: &'static str,
        after: After,
        request: Request,
    ) {
        // What a list shows may be old: another program may have deleted it.
        let paths = if self.pane().is_list() {
            request.sources()
        } else {
            Vec::new()
        };
        let request = if paths.is_empty() {
            request
        } else {
            Request::Checked {
                paths,
                request: Box::new(request),
            }
        };
        // The one that there is now: a job in the queue keeps it.
        let request = match self.config.confine.clone() {
            Some(limit) => Request::Confined {
                limit,
                request: Box::new(request),
            },
            None => request,
        };
        let id = self.fresh_id();
        self.operations.insert(
            id,
            Operation {
                title: title.clone(),
                done: Some(done).filter(|id| !id.is_empty()),
                after,
                typed: self.typed,
                renames: request.renamed(),
                moves: request.moves(),
                since: None,
                warned: false,
            },
        );
        self.awaited = Some(id);
        self.effects.push(Effect::Submit { id, title, request });
    }

    /// No key was typed after the operation, nor is there any waiting: what
    /// comes next answers to what the user sees.
    fn is_attentive(&self, typed: u64) -> bool {
        typed == self.typed
            && self.typeahead.is_empty()
            && !self.parser.is_pending()
            && matches!(self.mode, Mode::Normal)
    }

    pub(super) fn job_event(&mut self, event: Event) {
        match event {
            Event::Jobs(jobs) => {
                self.jobs = jobs;
                self.look_for_long_ones();
                self.refresh_windows();
            }
            Event::Done { id, report } => {
                if self.awaited == Some(id) {
                    self.awaited = None;
                }
                if self.script_job == Some(id) {
                    self.script_job = None;
                    if report.failed > 0 || report.cancelled || !report.missing.is_empty() {
                        self.script.clear();
                    }
                }
                if let Some(operation) = self.operations.remove(&id) {
                    self.job_done(operation, *report);
                }
            }
            Event::Synced { path, error } => {
                let path = self.display_path(&path);
                match error {
                    None => self.info(Text::new("synced").with("path", path)),
                    Some(e) => {
                        self.error(Text::new("sync-failed").with("path", path).with("why", e));
                    }
                }
            }
        }
    }

    /// Whether some copy will last so long that the connection may be lost
    /// before its end. The rest of what has to be known is for a worker.
    fn look_for_long_ones(&mut self) {
        let now = self.aside.now;
        // Over what is being typed, it would not be read.
        let reads = matches!(self.mode, Mode::Normal | Mode::Visual) && !self.is_in_window();
        for job in self.jobs.iter().filter(|j| j.state == JobState::Running) {
            let Some(operation) = self.operations.get_mut(&job.id) else {
                continue;
            };
            let since = *operation.since.get_or_insert(now);
            let long = now >= since + SETTLED && job.left.is_some_and(|left| left > LONG);
            if let Some(moving) = operation
                .moves
                .filter(|_| long && reads && !operation.warned)
            {
                operation.warned = true;
                self.effects.push(Effect::IsFragile { moving });
            }
        }
    }

    /// It is lost with the connection.
    pub(super) fn is_fragile(&mut self, moving: bool) {
        let text = if moving {
            "fragile-move"
        } else {
            "fragile-copy"
        };
        self.insist(Severity::Warning, &text.into());
    }

    fn job_done(&mut self, operation: Operation, report: Report) {
        for moved in report.moved() {
            for held in self.registers.values_mut().flatten() {
                if let Ok(rest) = held.path.strip_prefix(&moved.from) {
                    let whole = rest.as_os_str().is_empty();
                    held.path = if whole {
                        moved.to.clone()
                    } else {
                        moved.to.join(rest)
                    };
                    held.trashed = moved.trashed;
                    if whole && !moved.trashed {
                        held.name = moved.to.file_name().unwrap_or_default().to_os_string();
                    }
                }
            }
        }
        let moved: Vec<_> = report.moved().collect();
        self.follow_in_lists(&moved);
        let inverted = matches!(operation.after, After::Undo(_) | After::Redo(_));
        let journal = Journal {
            title: operation.title.clone(),
            steps: report.steps.clone(),
        };
        let changed = !journal.steps.is_empty();
        match operation.after.clone() {
            After::Cut(register) => {
                let held: Vec<Held> = report
                    .moved()
                    .map(|m| Held {
                        name: m.from.file_name().unwrap_or_default().to_os_string(),
                        path: m.to,
                        trashed: true,
                    })
                    .collect();
                if !held.is_empty() {
                    self.store(register, held);
                }
                if changed {
                    self.undone.clear();
                    self.record(journal);
                }
            }
            After::Record if changed => {
                self.undone.clear();
                self.record(journal);
            }
            After::Record | After::Forget => {}
            // The limit left it as it was.
            After::Emptied if report.refused => {}
            After::Emptied => self.forget_trashed(&report.spared),
            // What could not be undone is still there to be undone.
            After::Undo(old) if !changed => self.done.push(old),
            After::Redo(old) if !changed => self.undone.push(old),
            After::Undo(old) => {
                self.follow(&old, &journal);
                self.undone.push(journal);
            }
            After::Redo(old) => {
                self.follow(&old, &journal);
                self.record(journal);
            }
        }
        self.announce(&operation, &report, inverted);
        self.show_changes(&operation, &report);
        if !report.no_trash.is_empty() {
            if self.is_attentive(operation.typed) {
                self.mode = Mode::Confirm(Question::DeleteForever(report.no_trash));
            } else {
                self.warn(Text::new("no-trash-there").with("n", report.no_trash.len()));
            }
        }
    }

    fn announce(&mut self, operation: &Operation, report: &Report, inverted: bool) {
        let title = operation.title.clone();
        if let Some(path) = report.missing.first() {
            let text = Text::new("list-missing")
                .with("n", report.missing.len())
                .with("path", self.display_path(path));
            self.warn(text);
        } else if let Some((path, error)) = report.errors.first() {
            let mut text = error.clone();
            if !path.as_os_str().is_empty() {
                let path = self.display_path(path);
                text = Text::new("error-at").with("path", path).with("why", text);
            }
            if report.failed > 1 {
                text = Text::new("more-errors")
                    .with("what", text)
                    .with("n", report.failed - 1);
            }
            self.error(text);
        } else if report.cancelled {
            self.warn(Text::new("done-cancelled").with("what", title));
        } else if let Some(warning) = report.warnings.first() {
            let mut text = warning.clone();
            if report.warnings.len() > 1 {
                text = Text::new("more-warnings")
                    .with("what", text)
                    .with("n", report.warnings.len() - 1);
            }
            self.warn(text);
        } else if inverted {
            let id = match operation.after {
                After::Undo(_) => "done-undone",
                _ => "done-redone",
            };
            self.info(Text::new(id).with("what", title));
        } else if report.done > 0 {
            let mut text = match operation.done {
                Some(id) => Text::new(id).with("n", report.done),
                None => title,
            };
            if report.skipped > 0 {
                text = Text::new("done-and-skipped")
                    .with("what", text)
                    .with("n", report.skipped);
            }
            self.info(match operation.after {
                After::Cut(_) => Text::new("done-cut").with("what", text),
                After::Forget => text,
                _ => Text::new("done-undoable").with("what", text),
            });
        } else if report.skipped > 0 {
            self.info(Text::new("done-only-skipped").with("n", report.skipped));
        }
    }

    /// Reads again the lists that changed. The cursor goes to what appeared
    /// unless the user is already elsewhere.
    fn show_changes(&mut self, operation: &Operation, report: &Report) {
        let mut dirs: Vec<&Path> = Vec::new();
        for step in &report.steps {
            match step {
                Step::Move { from, to, .. } => {
                    dirs.extend(from.parent().into_iter().chain(to.parent()))
                }
                Step::Create { path, .. }
                | Step::RemoveDir { path, .. }
                | Step::MakeDir { path, .. } => dirs.extend(path.parent()),
            }
        }
        let forgotten = matches!(operation.after, After::Forget) && report.done > 0;
        let any = forgotten || !report.missing.is_empty();
        let active = (self.tab, self.current_tab().active);
        let follow = operation.typed == self.typed;
        for (t, p) in self.shown.clone() {
            let Some(pane) = self.tabs.get(t).map(|tab| &tab.panes[p]) else {
                continue;
            };
            let touched = if pane.is_list() {
                !dirs.is_empty()
            } else {
                dirs.contains(&pane.dir())
            };
            if pane.is_navigating() || !(any || touched) {
                continue;
            }
            let list = pane.source.list().and_then(|id| self.file_list(id));
            let here = |path: &&Path| match list {
                Some(list) => list.remembers(path),
                None => path.parent() == Some(pane.dir()),
            };
            let goal = report
                .arrived()
                .filter(|path| follow && (t, p) == active && here(path))
                .map_or(Goal::Refresh, |path| Goal::File(path.to_path_buf()));
            let place = pane.source.clone();
            self.request(t, p, Pending::climbing(place, goal));
            if (t, p) == active {
                self.settling = Some(self.next_id);
            }
        }
    }

    // --- Names -----------------------------------------------------------

    pub(super) fn begin_rename(&mut self, command: Command) {
        if self.refuse_in_archive() {
            return;
        }
        let pane = self.pane();
        let several = pane.selection().is_some_and(|(a, b)| a != b) || pane.marked.len() > 1;
        if several {
            return match self.chosen() {
                Ok(paths) => self.begin_bulk(paths, command == Command::RenameStem),
                Err(message) => self.warn(message),
            };
        }
        let (Some(entry), Some(from)) = (pane.current(), pane.current_path()) else {
            return self.warn("no-file");
        };
        let name = editable(&entry.name);
        let dot = name
            .rfind('.')
            .filter(|&i| i > 0 && command == Command::RenameStem && !entry.is_dir())
            .unwrap_or(name.len());
        let (stem, suffix) = name.split_at(dot);
        let mut line = LineEdit::new(if command == Command::RenameEmpty {
            ""
        } else {
            stem
        });
        if command == Command::RenameStart {
            line.feed(Key::new(KeyCode::Home));
        }
        let suffix = suffix.to_string();
        if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
        }
        self.mode = Mode::Rename(Rename { from, line, suffix });
    }

    pub(super) fn rename_key(&mut self, key: Key) {
        let Mode::Rename(rename) = &mut self.mode else {
            return;
        };
        match rename.line.feed(key) {
            LineOutcome::Cancel => self.mode = Mode::Normal,
            LineOutcome::Accept => {
                let text = format!("{}{}", rename.line.text(), rename.suffix);
                let name = name_of(&text);
                let from = rename.from.clone();
                if let Err(message) = check_name(&name) {
                    return self.warn(message);
                }
                self.mode = Mode::Normal;
                let to = from.with_file_name(&name);
                if to != from {
                    let title = Text::new("job-rename-to")
                        .with("path", self.display_path(&from))
                        .with("name", shown(&text));
                    self.submit(title, "", After::Record, Request::Rename { from, to });
                }
            }
            LineOutcome::Changed | LineOutcome::Moved | LineOutcome::Ignored => {}
        }
    }

    pub(super) fn make_dir_key(&mut self, key: Key) {
        let Mode::MakeDir { line } = &mut self.mode else {
            return;
        };
        match line.feed(key) {
            LineOutcome::Cancel => self.mode = Mode::Normal,
            LineOutcome::Accept => {
                let name = OsString::from(line.text());
                if let Err(message) = check_name(&name) {
                    return self.warn(message);
                }
                self.mode = Mode::Normal;
                let path = self.pane().dir().join(name);
                let title = Text::new("job-create").with("path", self.display_path(&path));
                let request = Request::MakeDir {
                    paths: vec![path],
                    parents: false,
                };
                self.submit(title, "", After::Record, request);
            }
            LineOutcome::Changed | LineOutcome::Moved | LineOutcome::Ignored => {}
        }
    }

    /// Characters may be typed or pasted.
    pub fn is_typing(&self) -> bool {
        matches!(
            self.mode,
            Mode::Filter { .. }
                | Mode::Rename(_)
                | Mode::MakeDir { .. }
                | Mode::Command(_)
                | Mode::Find(_)
        )
    }

    // --- Questions -------------------------------------------------------

    pub(super) fn quit(&mut self, save: bool) {
        if self.operations.is_empty() {
            self.effects.push(Effect::Quit { save });
        } else {
            self.mode = Mode::Confirm(Question::Quit { save });
        }
    }

    /// The question, with a name cut to `room` columns.
    pub fn question(&self, question: &Question, room: usize) -> Text {
        match question {
            Question::DeleteForever(paths) => match paths.as_slice() {
                [path] => {
                    let name = path.file_name().unwrap_or(path.as_os_str());
                    let name = crate::text::display_name(name);
                    let name = crate::text::truncate_name(&name, room);
                    Text::new("ask-delete-one").with("name", name)
                }
                _ => Text::new("ask-delete-many").with("n", paths.len()),
            },
            Question::EmptyTrash { .. } => match &self.config.confine {
                Some(limit) => Text::new("ask-empty-trash-inside").with("limit", limit.shown()),
                None => {
                    Text::new("ask-empty-trash").with("path", self.display_path(&self.trash_dir))
                }
            },
            Question::SameNames { n, name, .. } => {
                let name = crate::text::display_name(name);
                let name = crate::text::truncate_name(&name, room);
                Text::new("ask-same-names").with("n", *n).with("name", name)
            }
            Question::EditAgain { why, .. } => Text::new("ask-edit-again").with("why", why.clone()),
            Question::Claude(_) => "ask-claude".into(),
            Question::Quit { .. } => Text::new("ask-quit").with("n", self.operations.len()),
        }
    }

    pub(super) fn confirm_key(&mut self, key: Key) {
        let Mode::Confirm(question) = std::mem::replace(&mut self.mode, Mode::Normal) else {
            return;
        };
        // `y` is understood in every language.
        let yes = self.catalog().key("confirm-yes");
        let typed = key.plain_char().map(|c| c.to_ascii_lowercase());
        if typed.is_none() || (typed != yes && typed != Some('y')) {
            return self.info("nothing-done");
        }
        match question {
            Question::DeleteForever(paths) => {
                let paths = outermost(paths);
                let title = Text::new("job-delete").with("n", paths.len());
                self.submit(title, "done-delete", After::Forget, Request::Delete(paths));
            }
            Question::EmptyTrash { near } => {
                let request = Request::EmptyTrash { near };
                self.submit("job-empty-trash".into(), "", After::Emptied, request);
            }
            Question::Quit { save } => self.effects.push(Effect::Quit { save }),
            Question::Claude(start) => self.agree_with_claude(start),
            Question::SameNames {
                title,
                done,
                request,
                ..
            } => self.submit(title, done, After::Record, request),
            Question::EditAgain { bulk, text, .. } => self.edit_names(bulk, text),
        }
    }

    // --- Operations panel and conflicts ----------------------------------

    pub fn job(&self, id: u64) -> Option<&JobView> {
        self.jobs.iter().find(|j| j.id == id)
    }

    pub(super) fn next_conflict(&self, job: &JobView) -> Option<Conflict> {
        let open = |c: &&Conflict| !self.answered.contains(&(job.id, c.id));
        job.conflicts.iter().find(open).cloned()
    }

    /// After the queue changed: keeps the windows true to it.
    fn refresh_windows(&mut self) {
        let jobs = &self.jobs;
        self.answered.retain(|(id, conflict)| {
            jobs.iter()
                .any(|j| j.id == *id && j.conflicts.iter().any(|c| c.id == *conflict))
        });
        match &self.mode {
            Mode::Jobs { .. } if self.jobs.is_empty() => self.mode = Mode::Normal,
            Mode::Conflict { job, conflict } => {
                let there = self
                    .job(*job)
                    .is_some_and(|j| j.conflicts.iter().any(|c| c.id == conflict.id));
                if !there {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Errors { job, .. } if self.job(*job).is_none() => self.mode = Mode::Normal,
            _ => {}
        }
        self.job_cursor = self.job_cursor.min(self.jobs.len().saturating_sub(1));
        let asking = self
            .jobs
            .iter()
            .find_map(|j| Some((j.id, self.next_conflict(j)?)));
        let Some((id, conflict)) = asking else { return };
        // Keys go on: the job no longer holds them.
        let awaited = self.awaited == Some(id);
        if awaited {
            self.awaited = None;
        }
        let typed = self.operations.get(&id).map(|o| o.typed);
        if typed.is_some_and(|t| self.is_attentive(t)) {
            self.mode = Mode::Conflict { job: id, conflict };
        } else if awaited {
            self.warn("conflicts-waiting");
        }
    }

    pub(super) fn focus_jobs(&mut self) {
        if self.jobs.is_empty() {
            self.info("no-jobs");
        } else {
            self.mode = Mode::Jobs { cutting: false };
        }
    }

    pub(super) fn jobs_key(&mut self, key: Key) {
        let Mode::Jobs { cutting } = self.mode else {
            return;
        };
        self.mode = Mode::Jobs { cutting: false };
        let last = self.jobs.len().saturating_sub(1);
        let Some(job) = self.jobs.get(self.job_cursor).cloned() else {
            self.mode = Mode::Normal;
            return;
        };
        let id = job.id;
        let mut order = |order| self.effects.push(Effect::Job(order));
        match key.code {
            KeyCode::Char('c' | 'w') if key.ctrl => self.mode = Mode::Normal,
            KeyCode::Char('d') if !cutting => self.mode = Mode::Jobs { cutting: true },
            KeyCode::Char('d') if job.state.is_over() => order(JobOrder::Dismiss(id)),
            KeyCode::Char('d') => order(JobOrder::Cancel(id)),
            KeyCode::Char('p') => order(JobOrder::TogglePause(id)),
            KeyCode::Char('j') | KeyCode::Down => self.job_cursor = (self.job_cursor + 1).min(last),
            KeyCode::Char('k') | KeyCode::Up => self.job_cursor = self.job_cursor.saturating_sub(1),
            KeyCode::Char(c @ ('J' | 'K')) => {
                if job.state == JobState::Queued {
                    let up = c == 'K';
                    order(JobOrder::Shift { id, up });
                    // The cursor goes with the job, if the job can move.
                    let queued = |i: &usize| self.jobs[*i].state == JobState::Queued;
                    let to = if up {
                        (0..self.job_cursor).rev().find(queued)
                    } else {
                        (self.job_cursor + 1..self.jobs.len()).find(queued)
                    };
                    self.job_cursor = to.unwrap_or(self.job_cursor);
                } else {
                    self.warn("only-queued-move");
                }
            }
            KeyCode::Enter => {
                if let Some(conflict) = self.next_conflict(&job) {
                    self.mode = Mode::Conflict { job: id, conflict };
                } else if job.errors.is_empty() {
                    self.info("no-errors");
                } else {
                    self.mode = Mode::Errors { job: id, top: 0 };
                }
            }
            KeyCode::Esc | KeyCode::Tab | KeyCode::Char('q') => self.mode = Mode::Normal,
            _ => {}
        }
    }

    pub(super) fn errors_key(&mut self, key: Key) {
        let Mode::Errors { job, top } = self.mode else {
            return;
        };
        let last = self
            .job(job)
            .map_or(0, |j| j.errors.len().saturating_sub(1));
        let top = match key.code {
            KeyCode::Char('j') | KeyCode::Down => (top + 1).min(last),
            KeyCode::Char('k') | KeyCode::Up => top.saturating_sub(1),
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                self.mode = Mode::Jobs { cutting: false };
                return;
            }
            _ => top,
        };
        self.mode = Mode::Errors { job, top };
    }

    pub(super) fn conflict_key(&mut self, key: Key) {
        let Mode::Conflict { job, conflict } = &self.mode else {
            return;
        };
        let (job, conflict) = (*job, conflict.clone());
        if key.code == KeyCode::Esc || (key.ctrl && key.code == KeyCode::Char('c')) {
            self.mode = Mode::Normal;
            // Closed on purpose: it does not come back on its own.
            if let Some(operation) = self.operations.get_mut(&job) {
                operation.typed = u64::MAX;
            }
            return self.info("conflict-left");
        }
        let Some(c) = key.plain_char() else { return };
        let typed = Some(c.to_ascii_lowercase());
        let catalog = self.catalog();
        if typed == catalog.key(COMPARE) {
            return self.compare_conflict(conflict);
        }
        let chosen = CHOICES.iter().find(|(_, id)| catalog.key(id) == typed);
        let Some(&(choice, _)) = chosen else { return };
        if !conflict.allows(choice) {
            return self.warn("choice-refused");
        }
        let all = c.is_ascii_uppercase();
        let answer = Answer {
            conflict: conflict.id,
            choice,
            all,
        };
        self.effects
            .push(Effect::Job(JobOrder::Answer(job, answer)));
        self.answered.insert((job, conflict.id));
        self.mode = Mode::Normal;
        let Some(view) = self.job(job).cloned() else {
            return;
        };
        if all {
            let settled = view.conflicts.iter().filter(|c| c.allows(choice));
            self.answered.extend(settled.map(|c| (job, c.id)));
        }
        if let Some(conflict) = self.next_conflict(&view) {
            self.mode = Mode::Conflict { job, conflict };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_name_survives_the_editor() {
        for name in [
            &b"a\xff\xfeb\n"[..],
            "ñ\u{10ff41}\u{10ffff}".as_bytes(),
            b"\xf4\x8f\xbd",
        ] {
            let name = OsStr::from_bytes(name);
            assert_eq!(name_of(&editable(name)), name);
        }
        assert_eq!(shown(&editable(OsStr::from_bytes(b"a\xff"))), "a\u{fffd}");
    }
}
