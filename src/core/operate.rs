//! What changes files: operators, registers, undo, and the windows that ask.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use super::{Bulk, Effect, Goal, Mode, Pending, Severity, State};
use crate::input::{Command, Key, KeyCode, LineEdit, LineOutcome, Operator, Target};
use crate::ops::{
    Answer, Choice, Conflict, Event, Item, JobState, JobView, Journal, Mode as Transfer, Report,
    Request, Step, outermost,
};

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
    /// The list of names was wrong.
    EditAgain {
        why: String,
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

/// An operation under way.
#[derive(Debug, Clone)]
pub(super) struct Operation {
    title: String,
    /// `movid`, to agree with how many.
    participle: String,
    after: After,
    /// Keys handled when it began: a window never opens over later ones.
    typed: u64,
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

pub fn files(n: usize) -> String {
    match n {
        1 => "1 fichero".into(),
        n => format!("{n} ficheros"),
    }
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
        b"" => Err("el nombre está vacío"),
        b"." | b".." => Err("ese nombre está reservado"),
        name if name.contains(&b'/') => Err("un nombre no puede llevar «/»"),
        name if name.contains(&0) => Err("un nombre no puede llevar un byte nulo"),
        _ => Ok(()),
    }
}

impl State {
    // --- Choosing files --------------------------------------------------

    /// Files of a range, in the order of the list. Also puts the cursor on
    /// the first one, as Vim does.
    fn take(&mut self, target: Target) -> Result<Vec<PathBuf>, String> {
        let pane = self.pane();
        let last = pane.len().saturating_sub(1);
        let (from, to) = match target {
            Target::Motion(motion, count) => {
                let to = self.resolve(motion, count, false)?;
                (pane.cursor.min(to), pane.cursor.max(to))
            }
            Target::Lines(_) if !pane.marked.is_empty() => {
                let paths = (0..pane.len())
                    .filter_map(|i| pane.entry(i))
                    .filter(|e| pane.marked.contains(&e.name))
                    .map(|e| pane.dir.join(&e.name))
                    .collect::<Vec<_>>();
                if paths.len() < pane.marked.len() {
                    return Err("hay marcados que el filtro oculta: Esc los desmarca".into());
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
        let paths: Vec<PathBuf> = (from..=to)
            .filter_map(|i| pane.entry(i))
            .map(|e| pane.dir.join(&e.name))
            .collect();
        if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
        }
        if paths.is_empty() {
            return Err("no hay ningún fichero".into());
        }
        self.pane_mut().cursor = from;
        Ok(paths)
    }

    /// Those that a command without a range works on.
    pub(super) fn chosen(&mut self) -> Result<Vec<PathBuf>, String> {
        let target = if matches!(self.mode, Mode::Visual) {
            Target::Selection
        } else {
            Target::Lines(1)
        };
        self.take(target)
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
                self.info(format!("{} al registro · p copia, P mueve", files(n)));
            }
            Operator::Delete if self.config.trash => {
                let title = format!("Enviar {} a la papelera", files(n));
                self.submit(
                    title,
                    "a la papelera",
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

    fn held(&self, register: Option<char>) -> Result<Vec<Held>, String> {
        if self
            .operations
            .values()
            .any(|o| matches!(o.after, After::Cut(_)))
        {
            return Err("todavía se está cortando: espera a que acabe".into());
        }
        let name = register.unwrap_or(UNNAMED).to_ascii_lowercase();
        match self.registers.get(&name) {
            Some(held) if !held.is_empty() => Ok(held.clone()),
            _ if name == UNNAMED => Err("no hay nada que pegar".into()),
            _ => Err(format!("el registro {name} está vacío")),
        }
    }

    pub(super) fn put(&mut self, command: Command, register: Option<char>) {
        if self.refuse_in_archive() {
            return;
        }
        let held = match self.held(register) {
            Ok(held) => held,
            Err(message) => return self.warn(message),
        };
        self.last_change = Some(Change::Run(command, register));
        let dir = self.pane().dir.clone();
        let place = self.display_path(&dir);
        if matches!(command, Command::LinkAbsolute | Command::LinkRelative) {
            if held.iter().any(|h| h.trashed) {
                return self.warn("está en la papelera: no se enlaza");
            }
            let items: Vec<_> = held
                .into_iter()
                .map(|h| (h.path, dir.join(h.name)))
                .collect();
            let title = format!("Enlazar {} en {place}", files(items.len()));
            let relative = command == Command::LinkRelative;
            let request = Request::Link { items, relative };
            return self.submit(title, "enlazad", After::Record, request);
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
        items.retain(|i| i.mode == Transfer::Copy || i.from != i.to);
        if items.is_empty() {
            return self.warn("ya está en ese directorio");
        }
        let copies = items.iter().any(|i| i.mode == Transfer::Copy);
        let (verb, participle) = if copies {
            ("Copiar", "copiad")
        } else {
            ("Mover", "movid")
        };
        let n = files(items.len());
        let title = format!("{verb} {n} a {}", self.display_path(dir));
        self.submit(title, participle, After::Record, Request::Transfer(items));
    }

    pub(super) fn send_to_other(&mut self, mode: Transfer) {
        let tab = self.current_tab();
        let other = &tab.panes[1 - tab.active];
        let dir = other.dir.clone();
        if other.is_archive() || (mode == Transfer::Move && self.pane().is_archive()) {
            return self.refuse_archive();
        }
        let paths = match self.chosen() {
            Ok(paths) => paths,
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
            None => self.warn("no hay ninguna operación que repetir"),
        }
    }

    pub(super) fn yank_path(&mut self, whole_dir: bool) {
        let paths = if whole_dir {
            vec![self.pane().dir.clone()]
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
            [path] => format!("al portapapeles: {}", self.display_path(path)),
            _ => format!("{} rutas al portapapeles", paths.len()),
        });
        self.effects.push(Effect::Clipboard(text));
    }

    // --- Undo ------------------------------------------------------------

    pub(super) fn undo(&mut self, redo: bool) {
        if !self.operations.is_empty() {
            return self.warn("hay una operación en marcha: espera o cancélala con Ctrl-w j");
        }
        let stack = if redo {
            &mut self.undone
        } else {
            &mut self.done
        };
        let Some(journal) = stack.pop() else {
            return self.warn(if redo {
                "no hay nada que rehacer"
            } else {
                "no hay nada que deshacer"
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
        title: String,
        participle: &str,
        after: After,
        request: Request,
    ) {
        let id = self.fresh_id();
        self.operations.insert(
            id,
            Operation {
                title: title.clone(),
                participle: participle.into(),
                after,
                typed: self.typed,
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
                self.refresh_windows();
            }
            Event::Done { id, report } => {
                if self.awaited == Some(id) {
                    self.awaited = None;
                }
                if self.script_job == Some(id) {
                    self.script_job = None;
                    if report.failed > 0 || report.cancelled {
                        self.script.clear();
                    }
                }
                if let Some(operation) = self.operations.remove(&id) {
                    self.job_done(operation, *report);
                }
            }
            Event::Synced { path, error } => {
                let path = self.display_path(&path);
                self.notice = Some(match error {
                    None => (
                        Severity::Info,
                        format!("{path}: todo escrito en el disco, ya se puede desmontar"),
                    ),
                    Some(e) => (
                        Severity::Error,
                        format!("{path}: no se ha podido escribir todo: {e}"),
                    ),
                });
            }
        }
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
            After::Emptied => self.forget_trashed(),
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
                let n = files(report.no_trash.len());
                self.warn(format!(
                    "ahí no hay papelera: {n} sin borrar · D borra para siempre"
                ));
            }
        }
    }

    fn announce(&mut self, operation: &Operation, report: &Report, inverted: bool) {
        let place = |path: &Path| {
            if path.as_os_str().is_empty() {
                String::new()
            } else {
                format!("{}: ", self.display_path(path))
            }
        };
        let notice = if let Some((path, error)) = report.errors.first() {
            let more = match report.failed {
                0 | 1 => String::new(),
                n => format!(" (y {} errores más)", n - 1),
            };
            (Severity::Error, format!("{}{error}{more}", place(path)))
        } else if report.cancelled {
            (Severity::Warning, format!("cancelado: {}", operation.title))
        } else if let Some(warning) = report.warnings.first() {
            let more = match report.warnings.len() {
                1 => String::new(),
                n => format!(" (y {} avisos más)", n - 1),
            };
            (Severity::Warning, format!("{warning}{more}"))
        } else if inverted {
            let what = match operation.after {
                After::Undo(_) => "deshecho",
                _ => "rehecho",
            };
            (Severity::Info, format!("{what}: {}", operation.title))
        } else if report.done > 0 {
            let n = report.done as usize;
            let mut text = match operation.participle.as_str() {
                "" => operation.title.clone(),
                whole if whole.contains(' ') => format!("{} {whole}", files(n)),
                stem => format!("{} {stem}{}", files(n), if n == 1 { "o" } else { "os" }),
            };
            if report.skipped > 0 {
                text.push_str(&format!(", {} sin tocar", report.skipped));
            }
            text.push_str(match operation.after {
                After::Cut(_) => " · p pega, u deshace",
                After::Forget => "",
                _ => " · u deshace",
            });
            (Severity::Info, text)
        } else if report.skipped > 0 {
            (
                Severity::Info,
                format!("{} sin tocar", files(report.skipped as usize)),
            )
        } else {
            return;
        };
        self.notice = Some(notice);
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
        let active = (self.tab, self.current_tab().active);
        let follow = operation.typed == self.typed;
        for (t, p) in self.shown.clone() {
            let Some(pane) = self.tabs.get(t).map(|tab| &tab.panes[p]) else {
                continue;
            };
            if pane.is_navigating() || !(forgotten || dirs.contains(&pane.dir.as_path())) {
                continue;
            }
            let goal = report
                .arrived()
                .filter(|path| follow && (t, p) == active && path.parent() == Some(&pane.dir))
                .and_then(Path::file_name)
                .map_or(Goal::Refresh, |name| Goal::Name(name.to_os_string()));
            let dir = pane.dir.clone();
            self.request(
                t,
                p,
                Pending {
                    id: 0,
                    dir,
                    goal,
                    history: None,
                    climb: true,
                },
            );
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
            return self.warn("no hay ningún fichero");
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
                    let title =
                        format!("Renombrar {} a {}", self.display_path(&from), shown(&text));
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
                let path = self.pane().dir.join(name);
                let title = format!("Crear {}", self.display_path(&path));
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

    pub fn question(&self, question: &Question) -> String {
        match question {
            Question::DeleteForever(paths) => {
                let what = match paths.as_slice() {
                    [path] => {
                        let name = path.file_name().unwrap_or(path.as_os_str());
                        format!("«{}»", crate::text::display_name(name))
                    }
                    _ => files(paths.len()),
                };
                format!("¿Borrar {what} para siempre? No se puede deshacer")
            }
            Question::EmptyTrash { .. } => format!(
                "¿Vaciar la papelera? Todo lo que hay en {} y en la de este disco \
                 se borra para siempre. No se puede deshacer",
                self.display_path(&self.trash_dir)
            ),
            Question::EditAgain { why, .. } => format!("{why}. ¿Volver a editar la lista?"),
            Question::Quit { .. } => {
                let n = self.operations.len();
                let what = if n == 1 {
                    "una operación en marcha".into()
                } else {
                    format!("{n} operaciones en marcha")
                };
                format!("Hay {what}. ¿Cancelar y salir?")
            }
        }
    }

    pub(super) fn confirm_key(&mut self, key: Key) {
        let Mode::Confirm(question) = std::mem::replace(&mut self.mode, Mode::Normal) else {
            return;
        };
        if !matches!(key.plain_char(), Some('s' | 'S' | 'y' | 'Y')) {
            return self.info("no se ha hecho nada");
        }
        match question {
            Question::DeleteForever(paths) => {
                let paths = outermost(paths);
                let title = format!("Borrar {} para siempre", files(paths.len()));
                self.submit(title, "para siempre", After::Forget, Request::Delete(paths));
            }
            Question::EmptyTrash { near } => {
                let request = Request::EmptyTrash { near };
                self.submit("Vaciar la papelera".into(), "", After::Emptied, request);
            }
            Question::Quit { save } => self.effects.push(Effect::Quit { save }),
            Question::EditAgain { bulk, text, .. } => self.edit_names(bulk, text),
        }
    }

    // --- Operations panel and conflicts ----------------------------------

    pub fn job(&self, id: u64) -> Option<&JobView> {
        self.jobs.iter().find(|j| j.id == id)
    }

    fn next_conflict(&self, job: &JobView) -> Option<Conflict> {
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
            self.warn("hay conflictos por resolver: Ctrl-w j y Enter");
        }
    }

    pub(super) fn focus_jobs(&mut self) {
        if self.jobs.is_empty() {
            self.info("no hay operaciones en marcha");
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
                    self.warn("solo se reordena lo que está en cola");
                }
            }
            KeyCode::Enter => {
                if let Some(conflict) = self.next_conflict(&job) {
                    self.mode = Mode::Conflict { job: id, conflict };
                } else if job.errors.is_empty() {
                    self.info("sin errores ni conflictos");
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
            return self.info("conflicto sin resolver: Ctrl-w j y Enter para volver");
        }
        let Some(c) = key.plain_char() else { return };
        let choice = match c.to_ascii_lowercase() {
            's' => Choice::Overwrite,
            't' => Choice::Skip,
            'r' => Choice::Rename,
            'm' => Choice::Newest,
            'f' => Choice::Merge,
            'c' => {
                self.effects
                    .push(Effect::Compare(conflict.to, conflict.from));
                return;
            }
            _ => return,
        };
        if !conflict.allows(choice) {
            return self.warn("esa opción no vale para este conflicto");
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
