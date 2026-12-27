//! The state and how it changes. Pure: it takes keys and messages and gives
//! back effects for others to carry out.

mod bulk;
mod claude;
mod command;
mod compare;
mod confine;
mod files;
mod finder;
mod launch;
pub mod layout;
mod luggage;
mod operate;
mod pane;
mod source;
pub mod window;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossterm::event::KeyEvent;

use crate::claude::mind::Pick;
use crate::claude::open::Start;
use crate::config::state::{self, PaneState, TabState};
use crate::config::{Config, Diagnostic, Loaded, Place, Rule, Theme, Trouble, View};
use crate::confine::{Limit, Refused};
use crate::find::{Found, Query};
use crate::fs::compare::Comparison;
use crate::fs::{Filter, FsInfo, Kind, Listing, Member, Sort, SortKey, Users};
use crate::i18n::{Catalog, Lang, Text};
use crate::input::{
    Action, CharCommand, Command, Key, KeyCode, LineEdit, LineOutcome, MapMode, Motion, Operator,
    Outcome, Parser, Target, terminal,
};
use crate::multiplexer::{Multiplexer, Spot};
use crate::open::Launch;
use crate::ops::{Conflict, Event, JobView, Journal, Mode as Transfer};
use crate::preview::{Preview, Request};
use bulk::Bulk;
pub use command::{CommandMode, Completion, Run};
use command::{Origin, Reach};
pub use files::{Extent, FileList};
pub use finder::Finder;
use layout::Layout;
pub use luggage::Luggage;
pub use operate::{CHOICES, COMPARE, Held, JobOrder, Question, Rename, UNNAMED, shown};
use operate::{Change, Operation};
pub use pane::{Detour, Goal, History, Pane, Pending};
pub use source::Source;
pub use window::{Hint, Sign, Window};

/// Work for the rest of the program.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    List {
        id: u64,
        dir: PathBuf,
        sort: Sort,
        limit: Option<Limit>,
    },
    /// Read what a path that is being typed may go on with.
    Offer {
        id: u64,
        dir: PathBuf,
        limit: Option<Limit>,
    },
    /// Which of these directories are beyond the limit.
    FindStrays {
        limit: Limit,
        dirs: HashSet<PathBuf>,
    },
    /// Carry out the other one if what these files lead to is within the
    /// limit.
    Admit {
        id: u64,
        limit: Limit,
        paths: Vec<PathBuf>,
        then: Box<Effect>,
    },
    /// Read the files of a list.
    Gather {
        id: u64,
        origin: PathBuf,
        members: Arc<Vec<Member>>,
        sort: Sort,
        limit: Option<Limit>,
    },
    /// Whether some new names are free.
    CheckNames {
        id: u64,
        pairs: Vec<(PathBuf, PathBuf)>,
    },
    FsInfo(PathBuf),
    Preview(Request),
    CancelPreview,
    /// What the fuzzy finder is asked for.
    Find(Query),
    FindStop,
    /// Which programs can open a file, for `gb` and `:file`.
    Programs {
        path: PathBuf,
        purpose: Purpose,
    },
    DirSize(PathBuf),
    /// The whole set of directories to watch.
    Watch(Vec<PathBuf>),
    /// Open with the editor, or hand over to `--choose-file`.
    Open(PathBuf),
    Edit(PathBuf),
    /// Let the editor change a list of names.
    EditNames {
        id: u64,
        text: Vec<u8>,
    },
    /// A file of an archive is wanted outside it, to be opened.
    Extract {
        path: PathBuf,
        then: Then,
    },
    CompareDirs {
        id: u64,
        left: PathBuf,
        right: PathBuf,
        hidden: bool,
    },
    CancelCompare,
    EditAll(Vec<PathBuf>),
    /// Open with the editor in a pane of the multiplexer, or here if ferruxe
    /// is in none.
    Beside {
        paths: Vec<PathBuf>,
        dir: PathBuf,
        spot: Spot,
    },
    /// A shell command of the command line.
    Run(Run),
    ReloadConfig,
    Page(PathBuf),
    Shell(PathBuf),
    /// A shell at the side, or a terminal if ferruxe is in no multiplexer.
    Terminal {
        dir: PathBuf,
        spot: Spot,
    },
    EditConfig,
    /// Warn that what is being copied needs the connection, if there is one.
    IsFragile {
        moving: bool,
    },
    /// Which one to go on in: this, or the first that is installed.
    FindMultiplexer(Option<Multiplexer>),
    /// Go on in a multiplexer.
    Move(Multiplexer),
    Suspend,
    /// Give an operation to the queue.
    Submit {
        id: u64,
        title: Text,
        request: crate::ops::Request,
    },
    Job(JobOrder),
    /// Show the differences between two files.
    Compare(PathBuf, PathBuf),
    Clipboard(Vec<u8>),
    Claude(crate::claude::Order),
    Quit {
        save: bool,
    },
}

/// News from the workers.
#[derive(Debug, Clone)]
pub enum Message {
    Listed {
        id: u64,
        result: Result<Arc<Listing>, Refused>,
    },
    /// The directories that were asked for and are beyond this limit.
    Strays {
        limit: Limit,
        dirs: HashSet<PathBuf>,
    },
    /// Whether an effect can be carried out: what is wrong, if anything.
    Admitted {
        id: u64,
        limit: Limit,
        paths: Vec<PathBuf>,
        then: Box<Effect>,
        wrong: Option<Text>,
    },
    /// What is wrong with the new names, if anything.
    NamesChecked {
        id: u64,
        wrong: Option<(PathBuf, Text)>,
    },
    FsInfo {
        dir: PathBuf,
        info: FsInfo,
    },
    Previewed(Preview),
    Found(Found),
    Resolved {
        path: PathBuf,
        purpose: Purpose,
        choices: Vec<Launch>,
    },
    DirSize {
        dir: PathBuf,
        result: Result<u64, Text>,
    },
    /// Files that have another name in the same directory, old and new.
    Renamed(Vec<(PathBuf, PathBuf)>),
    DirChanged(PathBuf),
    Edited {
        id: u64,
        text: Option<Vec<u8>>,
    },
    Extracted {
        copy: Result<PathBuf, Text>,
        then: Then,
    },
    Compared {
        id: u64,
        result: Result<Comparison, Text>,
    },
    Users(Users),
    Config(Box<Loaded>),
    Notice(Severity, Text),
    /// There was something to look at before this could be carried out.
    Again(Box<Effect>),
    /// It is so, and there is a way out.
    Fragile {
        moving: bool,
    },
    /// The one to go on in, or why not.
    FoundMultiplexer(Result<Multiplexer, Text>),
    Job(Event),
    Claude(crate::claude::News),
    /// What a command with `%m` or `%u` printed.
    Output {
        title: String,
        dir: PathBuf,
        output: crate::input::macros::Output,
        lines: Vec<Vec<u8>>,
        /// It printed more.
        cut: bool,
    },
}

/// What to do with a file once it is out of its archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Open,
    View,
    Edit,
    Beside(Spot),
}

/// Why the programs of a file were asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Open,
    Background,
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub panes: [Pane; 2],
    pub active: usize,
    pub view: View,
    pub miller_preview: bool,
    /// Preview in place of the other pane, outside the Miller view.
    pub quick_preview: bool,
    pub miller_split: i32,
    pub dual_split: i32,
}

impl Tab {
    fn new(panes: [Pane; 2], view: View) -> Self {
        Self {
            panes,
            active: 0,
            view,
            miller_preview: true,
            quick_preview: false,
            miller_split: 0,
            dual_split: 0,
        }
    }

    fn preview(&self) -> bool {
        match self.view {
            View::Miller => self.miller_preview,
            View::Dual | View::Single => self.quick_preview,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mark {
    pub dir: PathBuf,
    pub file: Option<OsString>,
}

#[derive(Debug, Clone)]
pub struct SortMenu {
    pub cursor: usize,
    pub sort: Sort,
    pub keys: &'static [SortKey],
}

/// What is asked before opening Claude Code.
#[derive(Debug, Clone)]
pub struct MindMenu {
    pub start: Start,
    pub pick: Pick,
}

#[derive(Debug, Clone)]
pub enum Mode {
    Normal,
    Visual,
    Filter {
        line: LineEdit,
    },
    Menu(SortMenu),
    /// Which model Claude Code is going to use.
    Mind(MindMenu),
    Rename(Rename),
    MakeDir {
        line: LineEdit,
    },
    Confirm(Question),
    /// The operations panel has the focus.
    Jobs {
        /// The first `d` of `dd`.
        cutting: bool,
    },
    Conflict {
        job: u64,
        conflict: Conflict,
    },
    Errors {
        job: u64,
        top: usize,
    },
    Command(CommandMode),
    /// Two directories are being compared.
    Comparing {
        id: u64,
        /// Mark what differs when done.
        mark: bool,
        left: PathBuf,
        right: PathBuf,
    },
    Find(Finder),
    /// The menu of `:file`.
    Programs {
        path: PathBuf,
        choices: Vec<Launch>,
        cursor: usize,
    },
    /// A window of lines: marks, messages, the output of a command.
    List {
        title: String,
        lines: Vec<String>,
        /// Where `Enter` goes on each line.
        paths: Vec<Option<PathBuf>>,
        cursor: usize,
    },
}

pub struct State {
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub mode: Mode,
    pub parser: Parser,
    pub config: Config,
    pub theme: Theme,
    pub lang: Lang,
    pub size: (u16, u16),
    pub home: PathBuf,
    pub users: Users,
    /// `--choose-file`: `Enter` picks an archive instead of going into it.
    pub choosing: bool,
    pub notice: Option<(Severity, String)>,
    /// The notice is to be read whole: it takes the room that it needs, and
    /// only a key takes it away.
    pub insists: bool,
    pub show_hints: bool,
    pub wrap: bool,
    pub preview: Option<Preview>,
    pub dir_sizes: HashMap<PathBuf, u64>,
    config_marks: BTreeMap<char, Mark>,
    /// Marks from the saved state and from this session.
    marks: BTreeMap<char, Mark>,
    last_find: Option<(char, bool)>,
    typeahead: VecDeque<Typed>,
    previewed: Option<Request>,
    watched: Vec<PathBuf>,
    /// Panes on the screen, as tab and side.
    shown: Vec<(usize, usize)>,
    next_id: u64,
    pub registers: BTreeMap<char, Vec<Held>>,
    /// What the panel shows.
    pub jobs: Vec<JobView>,
    pub job_cursor: usize,
    /// Everything given to the queue that is not over.
    operations: HashMap<u64, Operation>,
    done: Vec<Journal>,
    undone: Vec<Journal>,
    last_change: Option<Change>,
    /// Conflicts already answered that the queue still lists.
    answered: HashSet<(u64, u64)>,
    /// The operation, and then the listing, that keys wait for.
    awaited: Option<u64>,
    settling: Option<u64>,
    /// Keys handled so far.
    typed: u64,
    effects: Vec<Effect>,
    /// Where the trash of the user is.
    pub trash_dir: PathBuf,
    /// Where what Claude needs is written.
    pub claude_dir: PathBuf,
    commands: Vec<String>,
    messages: VecDeque<String>,
    search: Option<regex::bytes::Regex>,
    /// What is left of a command line, and what it waits for.
    script: VecDeque<command::Queued>,
    script_job: Option<u64>,
    /// What the finder asked to mark once its directory is shown.
    mark_on_arrival: Option<PathBuf>,
    /// The names that are in the editor.
    renaming: Option<(u64, Bulk)>,
    /// The new names that wait to be checked, and what was typed.
    checking: Option<(u64, bulk::Edited)>,
    /// The lists that some pane shows or can go back to.
    lists: BTreeMap<u64, FileList>,
    /// Directories known to be beyond the limit.
    strays: HashSet<PathBuf>,
    /// The `[[preview]]` rules, shared with each request.
    viewers: Arc<[Rule]>,
    aside: claude::Aside,
    /// Claude Code, if it is open here.
    pub window: Option<Window>,
    /// Where the user has put it with `<c-w>f`, until the end.
    placing: Option<Place>,
    /// The window that is about to open was in another ferruxe: whether it was
    /// shown there.
    returning: Option<bool>,
    /// Keys typed for the files, and how many when Claude Code was asked for.
    pushed: usize,
    opening: Option<usize>,
}

/// What waits for its turn. Whom it is for is decided when it comes.
#[derive(Debug, Clone)]
enum Typed {
    /// As ferruxe understands it, and as the terminal gave it.
    Key(Key, KeyEvent),
    /// Of a binding: it means what it means from the factory.
    Bound(Key),
    Paste(String),
}

impl Typed {
    fn key(&self) -> Option<Key> {
        match self {
            Self::Key(key, _) | Self::Bound(key) => Some(*key),
            Self::Paste(_) => None,
        }
    }
}

impl State {
    pub fn new(loaded: Loaded, home: PathBuf, size: (u16, u16)) -> Self {
        let mut state = Self {
            tabs: Vec::new(),
            tab: 0,
            mode: Mode::Normal,
            parser: Parser::default(),
            config: Config::default(),
            theme: Theme::default(),
            lang: Lang::default(),
            size,
            home,
            users: Users::default(),
            choosing: false,
            notice: None,
            insists: false,
            show_hints: false,
            wrap: false,
            preview: None,
            dir_sizes: HashMap::new(),
            config_marks: BTreeMap::new(),
            marks: BTreeMap::new(),
            last_find: None,
            typeahead: VecDeque::new(),
            previewed: None,
            watched: Vec::new(),
            shown: Vec::new(),
            next_id: 0,
            registers: BTreeMap::new(),
            jobs: Vec::new(),
            job_cursor: 0,
            operations: HashMap::new(),
            done: Vec::new(),
            undone: Vec::new(),
            last_change: None,
            answered: HashSet::new(),
            awaited: None,
            settling: None,
            typed: 0,
            effects: Vec::new(),
            trash_dir: PathBuf::new(),
            claude_dir: PathBuf::new(),
            commands: Vec::new(),
            messages: VecDeque::new(),
            search: None,
            script: VecDeque::new(),
            script_job: None,
            mark_on_arrival: None,
            renaming: None,
            checking: None,
            lists: BTreeMap::new(),
            strays: HashSet::new(),
            viewers: Arc::from([]),
            aside: claude::Aside::default(),
            window: None,
            placing: None,
            returning: None,
            pushed: 0,
            opening: None,
        };
        state.configure(loaded);
        state
    }

    /// Opens the directories given, or what was saved, or `cwd`.
    pub fn start(&mut self, dirs: &[PathBuf], saved: &state::State, cwd: &Path) -> Vec<Effect> {
        self.restore(dirs, saved, cwd);
        self.finish();
        std::mem::take(&mut self.effects)
    }

    fn restore(&mut self, dirs: &[PathBuf], saved: &state::State, cwd: &Path) {
        for (name, mark) in &saved.marks {
            self.marks.insert(
                *name,
                Mark {
                    dir: mark.dir.clone(),
                    file: Some(mark.file.clone().into_os_string()).filter(|f| !f.is_empty()),
                },
            );
        }
        self.commands.clone_from(&saved.commands);
        self.aside.agreed = saved.claude;
        self.aside.pick = Pick::read(&saved.claude_model, &saved.claude_effort);
        for (name, held) in &saved.registers {
            let held = held.iter().filter(|h| h.path.is_absolute());
            self.registers.insert(
                *name,
                held.map(|h| Held {
                    path: h.path.clone(),
                    name: h.name.clone().into_os_string(),
                    trashed: h.trashed,
                })
                .collect(),
            );
        }
        if dirs.is_empty() {
            self.tabs = saved.tabs.iter().filter_map(restore_tab).collect();
            self.tab = saved.active_tab.min(self.tabs.len().saturating_sub(1));
        }
        if self.tabs.is_empty() {
            let first = dirs.first().map_or(cwd, PathBuf::as_path);
            let second = dirs.get(1).map_or(first, PathBuf::as_path);
            let panes = [first, second].map(|d| Pane::new(d.to_path_buf()));
            let mut tab = Tab::new(panes, self.config.view);
            if dirs.len() > 1 {
                tab.view = View::Dual;
            }
            self.tabs.push(tab);
        }
        self.apply_dotfiles();
        self.find_strays();
    }

    /// Whether a tab outlives this session: one to practise in does not.
    fn stays(&self, tab: &Tab) -> bool {
        !tab.panes.iter().any(|p| self.is_practice(p.dir()))
    }

    /// What to save for the next session. The directories to practise in are
    /// of this one.
    pub fn snapshot(&self) -> state::State {
        self.snapshot_with(false)
    }

    fn snapshot_with(&self, practice: bool) -> state::State {
        let stays = |tab: &&Tab| practice || self.stays(tab);
        let left = self.tabs.iter().filter(stays).count();
        let active = self.tabs[..self.tab].iter().filter(stays).count();
        let active = active.min(left.saturating_sub(1));
        let picked =
            |name: fn(Pick) -> &'static str| self.aside.pick.map(name).unwrap_or_default().into();
        state::State {
            active_tab: active,
            claude: self.aside.agreed,
            claude_model: picked(|p| p.model.name()),
            claude_effort: picked(|p| p.effort.name()),
            marks: self
                .marks
                .iter()
                .filter(|(_, mark)| practice || !self.is_practice(&mark.dir))
                .map(|(name, mark)| {
                    let mark = state::Mark {
                        dir: mark.dir.clone(),
                        file: mark.file.clone().unwrap_or_default().into(),
                    };
                    (*name, mark)
                })
                .collect(),
            tabs: self.tabs.iter().filter(stays).map(save_tab).collect(),
            commands: self.commands.clone(),
            registers: self
                .registers
                .iter()
                .map(|(name, held)| {
                    let held = held.iter().map(|h| state::Held {
                        path: h.path.clone(),
                        name: h.name.clone().into(),
                        trashed: h.trashed,
                    });
                    (*name, held.collect())
                })
                .collect(),
        }
    }

    // --- What the screen needs -------------------------------------------

    pub fn current_tab(&self) -> &Tab {
        &self.tabs[self.tab]
    }

    pub fn pane(&self) -> &Pane {
        let tab = self.current_tab();
        &tab.panes[tab.active]
    }

    /// The directories whose changes matter to the screen.
    pub fn watched(&self) -> &[PathBuf] {
        &self.watched
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.tab]
    }

    fn pane_mut(&mut self) -> &mut Pane {
        let tab = self.tab_mut();
        &mut tab.panes[tab.active]
    }

    pub fn layout(&self) -> Layout {
        layout::compute(&self.layout_input())
    }

    /// Rows of the list of the active pane.
    fn rows(&self) -> usize {
        self.layout().rows_of(self.current_tab().active)
    }

    fn layout_input(&self) -> layout::Input {
        let tab = self.current_tab();
        layout::Input {
            size: self.size,
            view: tab.view,
            active: tab.active,
            preview: tab.preview(),
            ratio: self.config.miller,
            jobs: self.jobs.len(),
            window: self.place_of_window(),
            split: match tab.view {
                View::Miller => tab.miller_split,
                View::Dual | View::Single => tab.dual_split,
            },
        }
    }

    pub fn mark(&self, name: char) -> Option<&Mark> {
        self.marks
            .get(&name)
            .or_else(|| self.config_marks.get(&name))
    }

    /// Every mark, for the window that `'` opens.
    pub fn marks(&self) -> BTreeMap<char, &Mark> {
        self.config_marks
            .iter()
            .chain(&self.marks)
            .map(|(name, mark)| (*name, mark))
            .collect()
    }

    /// A path for people: with `~`, and without control characters.
    pub fn display_path(&self, path: &Path) -> String {
        let shown = match path.strip_prefix(&self.home) {
            Ok(rest) if self.home != Path::new("/") => {
                if rest.as_os_str().is_empty() {
                    "~".into()
                } else {
                    format!("~/{}", rest.to_string_lossy())
                }
            }
            _ => path.to_string_lossy().into_owned(),
        };
        crate::text::sanitize(&shown).into_owned()
    }

    // --- Input -----------------------------------------------------------

    pub fn push_key(&mut self, key: Key) {
        self.push(Typed::Key(key, terminal::event(key)));
    }

    /// A key as the terminal gives it.
    pub fn push_event(&mut self, event: KeyEvent) {
        match terminal::key(&event) {
            Some(key) => self.push(Typed::Key(key, event)),
            // ferruxe does not know it, but Claude Code may.
            None if self.is_for_window() => self.type_in_window(&event),
            None => {}
        }
    }

    /// Pasted text is text: it is never run as commands.
    pub fn push_paste(&mut self, text: String) {
        self.push(Typed::Paste(text));
    }

    fn push(&mut self, typed: Typed) {
        // What is for Claude does not make it wait.
        if !self.is_for_window() {
            self.noticed_user();
            self.pushed += 1;
        }
        self.typeahead.push_back(typed);
    }

    /// Whether what is typed now is for Claude Code.
    fn is_for_window(&self) -> bool {
        self.is_in_window() && self.typeahead.is_empty()
    }

    /// Keys typed after `l` belong to the directory being opened, and those
    /// after `dd` to the list without the file: they wait for it, for as long
    /// as the caller is patient.
    pub fn is_waiting(&self) -> bool {
        !self.typeahead.is_empty() && !self.is_in_window() && self.is_busy()
    }

    /// Something is under way that the next key would wait for.
    pub fn is_busy(&self) -> bool {
        let pane = self.pane();
        let settling = |p: &Pending| self.settling == Some(p.id);
        pane.is_navigating()
            || self.awaited.is_some()
            || !self.script.is_empty()
            || matches!(&self.mode, Mode::Command(m) if m.listing.is_some())
            || matches!(&self.mode, Mode::Find(f)
                if self.typeahead.front().and_then(Typed::key).is_some_and(|k| f.must_wait_for(k)))
            || pane.pending.as_ref().is_some_and(settling)
    }

    /// Handles the next key. `None` when there is none, or when it must wait.
    pub fn step(&mut self, patient: bool) -> Option<Vec<Effect>> {
        if self.is_in_window() {
            // Claude Code does not wait for the files.
            let typed = self.typeahead.pop_front()?;
            self.window_typed(typed);
            self.settle();
            return Some(std::mem::take(&mut self.effects));
        }
        if !self.typeahead.is_empty() {
            if self.is_stunned() {
                self.typeahead.pop_front();
                self.show_hints = false;
                self.warn("claude-key-dropped");
                self.settle();
                return Some(std::mem::take(&mut self.effects));
            }
            self.yield_to_user();
        }
        if patient && self.is_waiting() {
            return None;
        }
        let (key, noremap) = match self.typeahead.pop_front()? {
            Typed::Key(key, _) => (key, false),
            Typed::Bound(key) => (key, true),
            Typed::Paste(text) => {
                self.notice = None;
                self.pasted(&text);
                self.settle();
                return Some(std::mem::take(&mut self.effects));
            }
        };
        // Once out of patience, there is no more waiting for the same.
        self.awaited = None;
        self.settling = None;
        // Answers are not work: another question may follow them.
        if !matches!(self.mode, Mode::Conflict { .. }) {
            self.typed += 1;
        }
        self.show_hints = false;
        self.notice = None;
        match self.mode {
            Mode::Normal | Mode::Visual if key == self.config.claude_toggle => {
                self.parser.reset();
                self.toggle_window();
            }
            Mode::Normal | Mode::Visual => {
                let normal = matches!(self.mode, Mode::Normal) && !noremap;
                let typed = normal.then(|| self.typed_in_practice(Some(key)));
                let mut outcomes = self.parser.feed(key, noremap);
                let before = self.last_command();
                if let Some(typed) = typed {
                    self.remember_typed(typed);
                }
                // A binding ends where its keys end: nothing more is coming.
                if noremap && !matches!(self.typeahead.front(), Some(Typed::Bound(_))) {
                    outcomes.extend(self.parser.timeout());
                }
                self.run(outcomes);
                if self.is_in_window() {
                    // Going to tell Claude is not what one was asked to do.
                    self.remember_typed(before);
                }
            }
            Mode::Filter { .. } => self.filter_key(key),
            Mode::Menu(_) => self.menu_key(key),
            Mode::Mind(_) => self.mind_key(key),
            Mode::Rename(_) => self.rename_key(key),
            Mode::MakeDir { .. } => self.make_dir_key(key),
            Mode::Confirm(_) => self.confirm_key(key),
            Mode::Jobs { .. } => self.jobs_key(key),
            Mode::Conflict { .. } => self.conflict_key(key),
            Mode::Errors { .. } => self.errors_key(key),
            Mode::Command(_) => self.command_key(key, noremap),
            Mode::List { .. } => self.list_key(key),
            Mode::Find(_) => self.finder_key(key),
            Mode::Programs { .. } => self.programs_key(key),
            Mode::Comparing { .. } => self.comparing_key(key),
        }
        self.settle();
        self.stir(true);
        Some(std::mem::take(&mut self.effects))
    }

    /// `timeoutlen` passed without another key.
    pub fn timeout(&mut self) -> Vec<Effect> {
        self.show_hints = false;
        let typed = matches!(self.mode, Mode::Normal).then(|| self.typed_in_practice(None));
        let outcomes = self.parser.timeout();
        if let Some(typed) = typed {
            self.remember_typed(typed);
        }
        self.run(outcomes);
        self.settle();
        self.stir(true);
        std::mem::take(&mut self.effects)
    }

    pub fn resize(&mut self, size: (u16, u16)) -> Vec<Effect> {
        self.size = size;
        self.finish();
        std::mem::take(&mut self.effects)
    }

    fn run(&mut self, outcomes: Vec<Outcome>) {
        for outcome in outcomes {
            match outcome {
                Outcome::Action(action) => self.action(action),
                Outcome::Expand(keys) => {
                    for key in keys.into_iter().rev() {
                        self.typeahead.push_front(Typed::Bound(key));
                    }
                }
                // Only a binding of the configuration gives a whole line.
                Outcome::Ex { command, .. } => self.execute(&command, Origin::Config),
                Outcome::Invalid(keys) => {
                    self.warn(Text::new("not-a-command").with("text", keys));
                }
            }
        }
        // Actions may have changed the mode.
        self.parser.set_mode(match self.mode {
            Mode::Visual => MapMode::Visual,
            _ => MapMode::Normal,
        });
    }

    /// The words of the language in use.
    pub fn catalog(&self) -> &'static Catalog {
        self.lang.catalog()
    }

    pub fn notify(&mut self, severity: Severity, text: &Text) {
        let text = self.catalog().text(text);
        if self.insists && self.notice.is_some() && severity != Severity::Error {
            // It waits its turn where they all are.
            self.log(text);
        } else {
            self.insists = false;
            self.notice = Some((severity, text));
        }
    }

    /// Says something long that nobody should miss.
    pub fn insist(&mut self, severity: Severity, text: &Text) {
        self.insists = false;
        self.notify(severity, text);
        self.insists = true;
    }

    fn log(&mut self, text: String) {
        self.messages.push_back(text);
        if self.messages.len() > 100 {
            self.messages.pop_front();
        }
    }

    fn info(&mut self, text: impl Into<Text>) {
        self.notify(Severity::Info, &text.into());
    }

    fn warn(&mut self, text: impl Into<Text>) {
        self.notify(Severity::Warning, &text.into());
    }

    fn error(&mut self, text: impl Into<Text>) {
        self.notify(Severity::Error, &text.into());
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Escape => {
                if matches!(self.mode, Mode::Visual) {
                    self.leave_visual();
                } else {
                    self.pane_mut().marked.clear();
                }
            }
            Action::Move { motion, count } => self.move_cursor(motion, count),
            Action::SetMark(name) => {
                let pane = self.pane();
                let mark = Mark {
                    dir: pane.current_dir().to_path_buf(),
                    file: pane.current().map(|e| e.name.clone()),
                };
                self.marks.insert(name, mark);
                self.info(Text::new("mark-set").with("name", name));
            }
            Action::Operate {
                operator,
                register,
                target,
            } => self.operate(operator, register, target),
            Action::Run {
                command,
                register,
                count,
            } => self.command(command, register, count),
        }
    }

    // --- Movement --------------------------------------------------------

    /// Where a motion leads. The error is the message for the user.
    fn resolve(&self, motion: Motion, count: Option<usize>, alone: bool) -> Result<usize, Text> {
        let pane = self.pane();
        let last = pane.len().saturating_sub(1);
        let n = count.unwrap_or(1);
        let rows = self.rows();
        let down = |by: usize| pane.cursor.saturating_add(by).min(last);
        Ok(match motion {
            Motion::Down => down(n),
            Motion::Up => pane.cursor.saturating_sub(n),
            Motion::First => count.map_or(0, |n| (n - 1).min(last)),
            Motion::Last => count.map_or(last, |n| (n - 1).min(last)),
            Motion::HalfPageDown => down(n.saturating_mul((rows / 2).max(1))),
            Motion::PageDown => down(n.saturating_mul(rows)),
            Motion::PageUp => pane.cursor.saturating_sub(n.saturating_mul(rows)),
            Motion::Find { c, backward } => self.find(c, backward, n, alone)?,
            Motion::RepeatFind { reverse } => {
                let (c, backward) = self.last_find.ok_or("no-last-find")?;
                self.find(c, backward != reverse, n, alone)?
            }
            Motion::SearchNext { reverse } => self.search_from(reverse, n)?,
            Motion::Mark(name) => {
                let mark = self
                    .mark(name)
                    .ok_or_else(|| Text::new("mark-missing").with("name", name))?;
                if pane.is_list() {
                    let file = mark.file.as_ref().map(|file| mark.dir.join(file));
                    return file
                        .and_then(|path| pane.position(&path))
                        .ok_or_else(|| Text::new("mark-not-listed").with("name", name));
                }
                if mark.dir != pane.dir() {
                    return Err(Text::new("mark-elsewhere").with("name", name));
                }
                match &mark.file {
                    Some(file) => pane
                        .position(&mark.dir.join(file))
                        .ok_or_else(|| Text::new("mark-file-gone").with("name", name))?,
                    None => pane.cursor,
                }
            }
        })
    }

    /// `f` and `F` wrap around on their own, but not when they select.
    fn find(&self, c: char, backward: bool, n: usize, wrap: bool) -> Result<usize, Text> {
        let pane = self.pane();
        let matches: Vec<usize> = (0..pane.len())
            .filter(|&i| {
                pane.entry(i)
                    .is_some_and(|e| e.name.to_string_lossy().starts_with(c))
            })
            .collect();
        let missing = || Text::new("no-name-starts").with("c", c);
        if matches.is_empty() {
            return Err(missing());
        }
        // Position in `matches` of the first one beyond the cursor.
        let (ahead, start) = if backward {
            let before = matches.partition_point(|&i| i < pane.cursor);
            (before, before.wrapping_sub(1))
        } else {
            let first = matches.partition_point(|&i| i <= pane.cursor);
            (matches.len() - first, first)
        };
        if !wrap && n > ahead {
            return Err(missing());
        }
        let len = matches.len();
        let step = (n - 1) % len;
        let at = if backward {
            // `start` wraps to the end when nothing lies before the cursor.
            let start = if ahead == 0 { len - 1 } else { start };
            (start + len - step) % len
        } else {
            (start + step) % len
        };
        Ok(matches[at])
    }

    fn move_cursor(&mut self, motion: Motion, count: Option<usize>) {
        if let Motion::Find { c, backward } = motion {
            self.last_find = Some((c, backward));
        }
        let visual = matches!(self.mode, Mode::Visual);
        if let Motion::Mark(name) = motion
            && !visual
            && let Some(mark) = self.mark(name).cloned()
            && !self.shows_mark(&mark)
        {
            let goal = match mark.file {
                Some(file) => Goal::File(mark.dir.join(file)),
                None => Goal::Remembered,
            };
            self.navigate(mark.dir, goal);
            return;
        }
        match self.resolve(motion, count, !visual) {
            Ok(to) => {
                let pane = self.pane_mut();
                // Paging moves the window as well as the cursor.
                match motion {
                    Motion::PageDown | Motion::HalfPageDown => pane.top += to - pane.cursor,
                    Motion::PageUp => pane.top = pane.top.saturating_sub(pane.cursor - to),
                    _ => {}
                }
                pane.cursor = to;
            }
            Err(message) => self.warn(message),
        }
    }

    /// Whether a mark is a place in what is shown.
    fn shows_mark(&self, mark: &Mark) -> bool {
        let pane = self.pane();
        if !pane.is_list() {
            return mark.dir == pane.dir();
        }
        let file = mark.file.as_ref().map(|file| mark.dir.join(file));
        file.is_some_and(|path| pane.position(&path).is_some())
    }

    fn navigate(&mut self, place: impl Into<Source>, goal: Goal) {
        let active = self.current_tab().active;
        self.request(self.tab, active, Pending::new(place, goal));
    }

    fn request(&mut self, tab: usize, pane: usize, mut pending: Pending) {
        let limit = self.config.confine.clone();
        let dir = pending.source.dir();
        if limit.as_ref().is_some_and(|l| l.is_under(dir)) {
            // No need to ask: there are no links on the way.
            return self.refused(tab, pane, pending);
        }
        pending.id = self.fresh_id();
        let pane = &mut self.tabs[tab].panes[pane];
        let sort = pane.sort_for(&pending.source);
        let list = pending.source.list().and_then(|id| self.lists.get(&id));
        self.effects.push(match list {
            Some(list) => Effect::Gather {
                id: pending.id,
                origin: pending.source.dir().to_path_buf(),
                members: list.members().clone(),
                sort,
                limit,
            },
            None => Effect::List {
                id: pending.id,
                dir: pending.source.dir().to_path_buf(),
                sort,
                limit,
            },
        });
        pane.pending = Some(pending);
        pane.stale = false;
    }

    fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn go_to_parent(&mut self, count: usize) {
        let dir = self.pane().dir();
        // The way out of a list is one level.
        let count = if self.pane().is_list() {
            count - 1
        } else {
            count
        };
        if count == 0 {
            let origin = dir.to_path_buf();
            let active = self.current_tab().active;
            let pending = Pending::climbing(origin, Goal::Remembered);
            return self.request(self.tab, active, pending);
        }
        // `ancestors` starts with the directory itself. The limit is the last.
        let limit = self.config.confine.as_ref();
        let top = dir
            .ancestors()
            .position(|d| limit.is_some_and(|l| l.is_itself(d)));
        let levels = top.unwrap_or(usize::MAX).min(count);
        let chain: Vec<&Path> = dir.ancestors().take(levels.saturating_add(1)).collect();
        if chain.len() < 2 {
            if top.is_some() {
                self.at_the_top();
            }
            return;
        }
        let target = chain[chain.len() - 1].to_path_buf();
        let goal = Goal::File(chain[chain.len() - 2].to_path_buf());
        let active = self.current_tab().active;
        let pending = Pending {
            detour: Detour::Lower,
            ..Pending::new(target, goal)
        };
        self.request(self.tab, active, pending);
    }

    fn open_current(&mut self) {
        let pane = self.pane();
        let (Some(entry), Some(path)) = (pane.current(), pane.current_path()) else {
            return;
        };
        let kind = match &entry.link {
            Some(link) => link.kind,
            None => Some(entry.kind),
        };
        let archive = self.config.archives
            && !self.choosing
            && !pane.is_archive()
            && kind == Some(Kind::File)
            && crate::fs::archive::format_of(&entry.name).is_some();
        if entry.is_dir() || archive {
            // Joining the name of a link keeps its path, as `cd` does.
            self.navigate(path, Goal::Remembered);
            return;
        }
        match kind {
            Some(Kind::File) if pane.is_archive() => self.open(Effect::Extract {
                path,
                then: Then::Open,
            }),
            Some(Kind::File | Kind::Unknown) => self.open(Effect::Open(path)),
            None => self.warn("link-broken"),
            Some(_) => self.warn("not-openable"),
        }
    }

    fn history(&mut self, steps: usize, back: bool) {
        self.history_of(self.tab, self.current_tab().active, steps, back);
    }

    fn history_of(&mut self, tab: usize, pane: usize, steps: usize, back: bool) {
        let history = &self.tabs[tab].panes[pane].history;
        let inside = |place: &Source| !self.strays.contains(place.dir());
        match history.peek_among(steps, back, inside) {
            Some((at, place)) => {
                let pending = Pending {
                    history: Some(at),
                    detour: Detour::History { steps, back },
                    ..Pending::new(place, Goal::Remembered)
                };
                self.request(tab, pane, pending);
            }
            None => match history.peek(1, back).and(self.config.confine.as_ref()) {
                Some(limit) => self.warn(limit.refusal()),
                None => self.warn("no-more-history"),
            },
        }
    }

    // --- Commands --------------------------------------------------------

    fn command(&mut self, command: Command, register: Option<char>, count: Option<usize>) {
        let n = count.unwrap_or(1);
        match command {
            // The parser turns these into other actions.
            Command::Operator(_) | Command::Motion(_) | Command::Char(_) => {}
            Command::Parent => self.go_to_parent(n),
            Command::Open => self.open_current(),
            Command::ScrollTop => {
                let pane = self.pane_mut();
                pane.top = pane.cursor;
            }
            Command::ScrollMiddle => {
                let rows = self.rows();
                let pane = self.pane_mut();
                pane.top = pane.cursor.saturating_sub(rows / 2);
            }
            Command::ScrollBottom => {
                let rows = self.rows();
                let pane = self.pane_mut();
                pane.top = (pane.cursor + 1).saturating_sub(rows);
            }
            Command::HistoryBack => self.history(n, true),
            Command::HistoryForward => self.history(n, false),
            Command::Visual => {
                if matches!(self.mode, Mode::Visual) {
                    self.leave_visual();
                } else if !self.pane().is_empty() {
                    let pane = self.pane_mut();
                    pane.anchor = Some(pane.cursor);
                    self.mode = Mode::Visual;
                }
            }
            Command::ReselectVisual => self.reselect(),
            Command::ToggleMark => self.toggle_mark(),
            Command::RealDir => self.go_to_real_dir(),
            Command::DropEntries => self.drop_entries(n),
            Command::ToggleHidden if self.pane().is_list() => self.warn("list-shows-hidden"),
            Command::ToggleHidden => {
                self.pane_mut()
                    .update_filter(|p| p.show_hidden = !p.show_hidden);
            }
            Command::Filter => {
                let line = LineEdit::new(self.pane().filter.text());
                self.mode = Mode::Filter { line };
            }
            Command::OtherPane => self.focus(1 - self.current_tab().active),
            Command::PaneLeft => self.focus(0),
            Command::PaneRight => self.pane_right(),
            Command::WindowFocus => self.focus_window(),
            Command::WindowPlace => self.move_window(),
            Command::SwapPanes => self.tab_mut().panes.swap(0, 1),
            Command::OnlyPane => {
                let tab = self.tab_mut();
                tab.view = View::Single;
                tab.quick_preview = false;
            }
            Command::TwoPanes | Command::ViewDual => {
                let tab = self.tab_mut();
                tab.view = View::Dual;
                tab.quick_preview = false;
            }
            Command::ViewMiller => self.tab_mut().view = View::Miller,
            Command::SplitLeft => self.move_split(n, -5),
            Command::SplitRight => self.move_split(n, 5),
            Command::TabNew => {
                let mut tab = self.current_tab().clone();
                tab.panes = [tab.panes[0].duplicate(), tab.panes[1].duplicate()];
                self.tab += 1;
                self.tabs.insert(self.tab, tab);
            }
            Command::TabClose => {
                if self.tabs.len() == 1 {
                    self.quit(true);
                } else {
                    self.tabs.remove(self.tab);
                    self.tab = self.tab.min(self.tabs.len() - 1);
                }
            }
            Command::TabPrevious => {
                let len = self.tabs.len();
                self.tab = (self.tab + len - n % len) % len;
            }
            Command::TabNext => self.tab = (self.tab + n % self.tabs.len()) % self.tabs.len(),
            Command::TogglePreview => {
                let tab = self.tab_mut();
                match tab.view {
                    View::Miller => tab.miller_preview = !tab.miller_preview,
                    View::Dual | View::Single => tab.quick_preview = !tab.quick_preview,
                }
            }
            Command::SyncOther => {
                let pane = self.pane();
                let dir = pane.current_dir().to_path_buf();
                let goal = pane.current_path().map_or(Goal::Remembered, Goal::File);
                self.sync(dir, goal);
            }
            Command::SyncOtherToCursor => self.sync_to_cursor(),
            Command::SyncOtherAndFocus => {
                self.sync_to_cursor();
                self.focus(1 - self.current_tab().active);
            }
            Command::Shell | Command::Terminal | Command::TerminalTab if !self.may(Reach::Open) => {
                self.warn("shell-off");
            }
            Command::Shell | Command::Terminal | Command::TerminalTab
                if self.refuse_in_archive() => {}
            Command::FuzzyFind if self.pane().is_archive() => {
                self.warn("no-finder-in-archive");
            }
            Command::OpenBackground if self.pane().is_archive() => {
                self.warn("open-inside-with-enter");
            }
            Command::MakeDir if self.refuse_in_archive() || self.refuse_in_list() => {}
            Command::Shell => {
                let dir = self.pane().dir().to_path_buf();
                self.effects.push(Effect::Shell(dir));
            }
            Command::Terminal | Command::TerminalTab => {
                let dir = self.pane().dir().to_path_buf();
                let spot = match command {
                    Command::Terminal => Spot::Beside,
                    _ => Spot::Tab,
                };
                self.effects.push(Effect::Terminal { dir, spot });
            }
            Command::SortMenu => {
                let sort = self.pane().sort;
                let keys = SortKey::offered(self.pane().is_list());
                let cursor = keys.iter().position(|k| *k == sort.key);
                self.mode = Mode::Menu(SortMenu {
                    cursor: cursor.unwrap_or(0),
                    sort,
                    keys,
                });
            }
            Command::DirSize => {
                let pane = self.pane();
                let dir = match pane.current() {
                    Some(e) if e.kind == Kind::Dir => pane.path_of(e),
                    _ => pane.current_dir().to_path_buf(),
                };
                self.info(Text::new("measuring").with("path", self.display_path(&dir)));
                self.effects.push(Effect::DirSize(dir));
            }
            Command::EditConfig => self.effects.push(Effect::EditConfig),
            Command::ToggleWrap => {
                self.wrap = !self.wrap;
                self.info(if self.wrap { "wrap-on" } else { "wrap-off" });
            }
            Command::ViewFile | Command::EditFile => {
                let pane = self.pane();
                if let (Some(entry), Some(path)) = (pane.current(), pane.current_path()) {
                    let kind = entry.link.as_ref().map_or(Some(entry.kind), |l| l.kind);
                    if kind == Some(Kind::File) && pane.is_archive() {
                        let then = match command {
                            Command::ViewFile => Then::View,
                            _ => Then::Edit,
                        };
                        self.open(Effect::Extract { path, then });
                    } else if kind == Some(Kind::File) {
                        self.open(match command {
                            Command::ViewFile => Effect::Page(path),
                            _ => Effect::Edit(path),
                        });
                    } else {
                        self.warn("not-regular");
                    }
                }
            }
            Command::EditBeside => self.edit_beside(n, Spot::Beside),
            Command::EditTab => self.edit_beside(n, Spot::Tab),
            Command::QuitSave => self.quit(true),
            Command::QuitDiscard => self.quit(false),
            Command::Suspend => self.effects.push(Effect::Suspend),
            Command::OpenBackground => self.ask_programs(Purpose::Background),
            Command::FuzzyFind => self.open_finder(),
            Command::CommandLine => self.open_command_line(count),
            Command::Put | Command::PutMove | Command::LinkAbsolute | Command::LinkRelative => {
                self.put(command, register);
            }
            Command::Undo => self.undo(false),
            Command::Redo => self.undo(true),
            Command::Repeat => self.repeat(count),
            Command::RenameEnd
            | Command::RenameStart
            | Command::RenameEmpty
            | Command::RenameStem => self.begin_rename(command),
            Command::PaneJobs => self.focus_jobs(),
            Command::YankPath => self.yank_path(false),
            Command::YankDir => self.yank_path(true),
            Command::CopyToOther => self.send_to_other(Transfer::Copy),
            Command::MoveToOther => self.send_to_other(Transfer::Move),
            Command::MakeDir => {
                self.mode = Mode::MakeDir {
                    line: LineEdit::default(),
                };
            }
            Command::TrashFile => {
                let target = if matches!(self.mode, Mode::Visual) {
                    Target::Selection
                } else {
                    Target::Lines(n)
                };
                self.operate(Operator::Delete, register, target);
            }
        }
    }

    fn leave_visual(&mut self) {
        let pane = self.pane_mut();
        if let Some(anchor) = pane.anchor.take() {
            pane.last_visual = pane.path(anchor).zip(pane.current_path());
        }
        self.mode = Mode::Normal;
    }

    fn reselect(&mut self) {
        let pane = self.pane();
        let ends = pane
            .last_visual
            .as_ref()
            .and_then(|(a, c)| pane.position(a).zip(pane.position(c)));
        match ends {
            Some((anchor, cursor)) => {
                let pane = self.pane_mut();
                pane.anchor = Some(anchor);
                pane.cursor = cursor;
                self.mode = Mode::Visual;
            }
            None => self.warn("no-last-selection"),
        }
    }

    fn toggle_mark(&mut self) {
        let pane = self.pane_mut();
        let (from, to) = pane.selection().unwrap_or((pane.cursor, pane.cursor));
        let paths: Vec<PathBuf> = (from..=to).filter_map(|i| pane.path(i)).collect();
        for path in paths {
            if !pane.marked.remove(&path) {
                pane.marked.insert(path);
            }
        }
        if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
        }
    }

    fn focus(&mut self, pane: usize) {
        self.tab_mut().active = pane;
    }

    fn sync(&mut self, place: impl Into<Source>, goal: Goal) {
        let other = 1 - self.current_tab().active;
        self.request(self.tab, other, Pending::new(place, goal));
    }

    /// A file stands for the directory it is in.
    fn sync_to_cursor(&mut self) {
        let pane = self.pane();
        match (pane.current(), pane.current_path()) {
            (Some(e), Some(path)) if e.is_dir() => self.sync(path, Goal::Remembered),
            (Some(e), Some(path)) => {
                let dir = pane.dir_of(e).to_path_buf();
                self.sync(dir, Goal::File(path));
            }
            _ => self.sync(pane.dir().to_path_buf(), Goal::Remembered),
        }
    }

    fn move_split(&mut self, n: usize, by: i32) {
        let mut input = self.layout_input();
        let far = i32::from(u16::MAX);
        let by = i32::try_from(n).unwrap_or(far).min(far) * by;
        input.split = input.split.saturating_add(by);
        let split = layout::clamp_split(&input);
        let tab = self.tab_mut();
        match tab.view {
            View::Miller => tab.miller_split = split,
            View::Dual | View::Single => tab.dual_split = split,
        }
    }

    // --- Other modes -----------------------------------------------------

    fn filter_key(&mut self, key: Key) {
        let Mode::Filter { line } = &mut self.mode else {
            return;
        };
        match line.feed(key) {
            LineOutcome::Changed => {
                let filter = Filter::new(line.text());
                self.pane_mut().update_filter(|p| p.filter = filter);
            }
            LineOutcome::Accept => self.mode = Mode::Normal,
            LineOutcome::Cancel => {
                self.mode = Mode::Normal;
                self.pane_mut()
                    .update_filter(|p| p.filter = Filter::default());
            }
            LineOutcome::Moved | LineOutcome::Ignored => {}
        }
    }

    fn menu_key(&mut self, key: Key) {
        let Mode::Menu(menu) = &mut self.mode else {
            return;
        };
        let last = menu.keys.len() - 1;
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => menu.cursor = (menu.cursor + 1).min(last),
            KeyCode::Char('k') | KeyCode::Up => menu.cursor = menu.cursor.saturating_sub(1),
            KeyCode::Char('g') | KeyCode::Home => menu.cursor = 0,
            KeyCode::Char('G') | KeyCode::End => menu.cursor = last,
            KeyCode::Char('r') => menu.sort.reverse = !menu.sort.reverse,
            KeyCode::Enter | KeyCode::Char('l') => {
                let sort = Sort {
                    key: menu.keys[menu.cursor],
                    reverse: menu.sort.reverse,
                };
                self.mode = Mode::Normal;
                let pane = self.pane_mut();
                if pane.sort != sort {
                    pane.sort = sort;
                    self.refresh(self.tab, self.current_tab().active);
                }
            }
            KeyCode::Esc | KeyCode::Char('q' | 'S') => self.mode = Mode::Normal,
            KeyCode::Char('c') if key.ctrl => self.mode = Mode::Normal,
            _ => {}
        }
    }

    // --- Messages --------------------------------------------------------

    pub fn message(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Edited { id, text } => self.edited(id, text),
            Message::Extracted { copy, then } => match copy {
                Ok(copy) => {
                    self.info("read-only-copy");
                    self.effects.push(match then {
                        Then::Open => Effect::Open(copy),
                        Then::View => Effect::Page(copy),
                        Then::Edit => Effect::Edit(copy),
                        Then::Beside(spot) => Effect::Beside {
                            paths: vec![copy],
                            dir: self.pane().outer_dir().to_path_buf(),
                            spot,
                        },
                    });
                }
                Err(e) => self.error(e),
            },
            Message::Compared { id, result } => self.compared(id, result),
            Message::Listed { id, result } => {
                if !self.completed(id, &result) {
                    self.listed(id, result);
                }
            }
            Message::Strays { limit, dirs } => self.strays_found(&limit, dirs),
            Message::Admitted {
                id,
                limit,
                paths,
                then,
                wrong,
            } => self.admitted(id, &limit, paths, *then, wrong),
            Message::NamesChecked { id, wrong } => self.names_checked(id, wrong),
            Message::Output {
                title,
                dir,
                output,
                lines,
                cut,
            } => self.command_output(title, &dir, output, lines, cut),
            Message::FsInfo { dir, info } => {
                for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
                    if pane.dir() == dir {
                        pane.info = Some(info.clone());
                    }
                }
            }
            Message::Found(found) => self.found(found),
            Message::Resolved {
                path,
                purpose,
                choices,
            } => self.resolved(path, purpose, choices),
            Message::Previewed(preview) => {
                // A late answer may be for a file already left behind.
                if self
                    .previewed
                    .as_ref()
                    .is_some_and(|r| r.path == preview.path)
                {
                    self.preview = Some(preview);
                }
            }
            Message::DirSize { dir, result } => match result {
                Ok(size) => {
                    let text = crate::text::human_size(size);
                    self.info(Text::raw(format!("{}: {text}", self.display_path(&dir))));
                    self.dir_sizes.insert(dir, size);
                }
                Err(e) => {
                    let path = self.display_path(&dir);
                    self.error(Text::new("error-at").with("path", path).with("why", e));
                }
            },
            Message::Renamed(pairs) => self.renamed_outside(pairs),
            Message::DirChanged(dir) => {
                for t in 0..self.tabs.len() {
                    for p in 0..2 {
                        let pane = &mut self.tabs[t].panes[p];
                        let coming = |w: &Pending| match w.source.list() {
                            Some(_) => pane.shows(&dir),
                            None => w.source.dir() == dir,
                        };
                        if pane.pending.as_ref().is_some_and(coming) {
                            pane.stale = true;
                        } else if (pane.shows(&dir) || pane.archive_dir() == Some(&dir))
                            && pane.pending.is_none()
                            && pane.listing.is_some()
                        {
                            self.refresh(t, p);
                        }
                        let pane = &mut self.tabs[t].panes[p];
                        if pane.above() == Some(&dir) {
                            // Asked for again if it is on the screen.
                            pane.parent_pending = None;
                            if t == self.tab {
                                self.request_parent(t, p);
                            }
                        }
                    }
                }
                // The tree of a directory under the cursor.
                if self.previewed.as_ref().is_some_and(|r| r.path == dir) {
                    self.previewed = None;
                }
            }
            Message::Users(users) => self.users = users,
            Message::Config(loaded) => {
                self.configure(*loaded);
                if self.notice.is_none() {
                    self.info("config-reloaded");
                }
            }
            Message::Notice(severity, text) => self.notify(severity, &text),
            Message::Again(effect) => self.effects.push(*effect),
            Message::Fragile { moving } => self.is_fragile(moving),
            Message::FoundMultiplexer(Ok(one)) => self.move_into(one),
            Message::FoundMultiplexer(Err(why)) => self.warn(why),
            Message::Job(event) => self.job_event(event),
            Message::Claude(news) => self.claude_news(news),
        }
        self.follow_claude();
        self.settle();
        self.stir(false);
        std::mem::take(&mut self.effects)
    }

    fn configure(&mut self, loaded: Loaded) {
        self.viewers = Arc::from(loaded.config.preview.as_slice());
        let changed_view = loaded.config.view != self.config.view;
        // Saving the file for something else does not undo `za`.
        let changed_dotfiles = loaded.config.dotfiles != self.config.dotfiles;
        let before = self.config.confine.take();
        self.lang = loaded.lang;
        self.config = loaded.config;
        let first = |kind| loaded.diagnostics.iter().find(|d| d.kind == kind);
        let wrong = first(Trouble::Limit);
        if wrong.is_some() || first(Trouble::Unread).is_some() {
            // Whoever set a limit counts on it.
            self.config.confine.clone_from(&before);
        }
        if self.config.confine != before && !self.tabs.is_empty() {
            self.limit_changed();
        }
        self.theme = loaded.theme;
        self.parser
            .set_keymaps(self.config.normal.clone(), self.config.visual.clone());
        self.config_marks = self
            .config
            .marks
            .iter()
            .map(|(name, dir)| {
                // `~/bin/` and `~/bin` are the same place.
                let dir = dir.components().collect();
                (*name, Mark { dir, file: None })
            })
            .collect();
        if changed_view && !self.tabs.is_empty() {
            self.tab_mut().view = self.config.view;
        }
        if changed_dotfiles {
            self.apply_dotfiles();
        }
        if let Some(first) = wrong.or(loaded.diagnostics.first()) {
            let more = loaded.diagnostics.len() - 1;
            let mut text = self.describe(first);
            text = match (first.kind, &self.config.confine) {
                (Trouble::Limit, Some(limit)) => Text::new("config-confine-kept")
                    .with("what", text)
                    .with("limit", limit.shown()),
                (Trouble::Limit, None) => Text::new("config-confine-none").with("what", text),
                (Trouble::Unread, _) => Text::new("config-defaults").with("what", text),
                (Trouble::Value | Trouble::Syntax, _) => text,
            };
            if more > 0 {
                text = Text::new("and-more").with("what", text).with("n", more);
            }
            self.error(text);
        }
    }

    /// What the configuration says about hidden files, if it does.
    fn apply_dotfiles(&mut self) {
        if let Some(shown) = self.config.dotfiles {
            for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
                pane.update_filter(|p| p.show_hidden = shown);
            }
        }
    }

    fn describe(&self, d: &Diagnostic) -> Text {
        let line = d.line.map(|l| format!(":{l}")).unwrap_or_default();
        Text::new("error-at")
            .with("path", format!("{}{line}", self.display_path(&d.file)))
            .with("why", d.message.clone())
    }

    fn refresh(&mut self, tab: usize, pane: usize) {
        let place = self.tabs[tab].panes[pane].source.clone();
        self.request(tab, pane, Pending::climbing(place, Goal::Refresh));
    }

    fn listed(&mut self, id: u64, result: Result<Arc<Listing>, Refused>) {
        let matches = |p: &Pane| p.pending.as_ref().is_some_and(|w| w.id == id);
        for t in 0..self.tabs.len() {
            for p in 0..2 {
                let pane = &mut self.tabs[t].panes[p];
                if pane.parent_pending.as_ref().is_some_and(|(i, _)| *i == id) {
                    pane.parent_pending = None;
                    // An unreadable parent is shown empty, not asked for again.
                    if let Some(dir) = pane.above().map(Path::to_path_buf) {
                        pane.parent = Some(result.clone().unwrap_or_else(|_| {
                            Arc::new(Listing {
                                dir,
                                entries: Vec::new(),
                                sort: Sort::default(),
                                archive: None,
                                outside: Vec::new(),
                            })
                        }));
                    }
                    return;
                }
                if !matches(pane) {
                    continue;
                }
                let pending = pane.pending.take().expect("checked above");
                match result {
                    Ok(listing) => {
                        let stale = std::mem::take(&mut pane.stale);
                        let Some(listing) = (match pending.source.list() {
                            Some(id) => self.gathered(id, listing, stale),
                            None => Some(listing),
                        }) else {
                            return;
                        };
                        let pane = &mut self.tabs[t].panes[p];
                        let sort = pane.sort_for(&pending.source);
                        let stale = stale || listing.sort != sort;
                        let left = pane.source != pending.source;
                        let dir = pending.source.dir().to_path_buf();
                        pane.accept(listing, pending);
                        pane.sort = sort;
                        self.strays.remove(&dir);
                        let pane = &mut self.tabs[t].panes[p];
                        let here = |p: &mut PathBuf| p.parent() == Some(dir.as_path());
                        if let Some(path) = self.mark_on_arrival.take_if(here)
                            && pane.position(&path).is_some()
                        {
                            pane.marked.insert(path);
                        }
                        if left && (t, p) == (self.tab, self.current_tab().active) {
                            // What was being done belonged to the old place.
                            if self.is_typing() || matches!(self.mode, Mode::Visual | Mode::Menu(_))
                            {
                                self.mode = Mode::Normal;
                            }
                            self.parser.set_mode(MapMode::Normal);
                        }
                        if let Mode::Rename(rename) = &self.mode
                            && (t, p) == (self.tab, self.current_tab().active)
                            && self.pane().position(&rename.from).is_none()
                        {
                            self.mode = Mode::Normal;
                            self.warn("file-gone");
                        }
                        self.effects.push(Effect::FsInfo(dir));
                        if stale {
                            self.refresh(t, p);
                        }
                    }
                    Err(Refused::Outside) => self.refused(t, p, pending),
                    Err(Refused::Failed(e)) => self.list_failed(t, p, pending, e),
                }
                return;
            }
        }
    }

    fn list_failed(&mut self, tab: usize, pane: usize, pending: Pending, error: Text) {
        let path = self.display_path(pending.source.dir());
        self.error(Text::new("error-at").with("path", path).with("why", error));
        // The rest of a command line was meant for that directory.
        self.script.clear();
        let never_listed = self.tabs[tab].panes[pane].listing.is_none();
        if !pending.climb && !never_listed {
            return;
        }
        let dir = pending.source.dir().to_path_buf();
        let limit = self.config.confine.as_ref();
        let top = limit.is_some_and(|l| l.is_itself(&dir));
        if let Some(parent) = dir.parent().filter(|_| !top).map(Path::to_path_buf) {
            self.request(tab, pane, Pending::climbing(parent, Goal::File(dir)));
        } else {
            // Not even `/`, or the limit, can be read.
            self.show_empty(tab, pane, pending);
        }
    }

    fn show_empty(&mut self, tab: usize, pane: usize, pending: Pending) {
        let listing = Listing {
            dir: pending.source.dir().to_path_buf(),
            entries: Vec::new(),
            sort: self.tabs[tab].panes[pane].sort,
            archive: None,
            outside: Vec::new(),
        };
        self.tabs[tab].panes[pane].accept(Arc::new(listing), pending);
    }

    // --- After every change ----------------------------------------------

    fn settle(&mut self) {
        if !self.script.is_empty() {
            self.advance();
        }
        if let Some((_, text)) = &self.notice
            && self.messages.back() != Some(text)
            && !(self.insists && self.messages.contains(text))
        {
            self.log(text.clone());
        }
        self.finish();
    }

    fn request_parent(&mut self, tab: usize, pane: usize) {
        let pane_shown = &self.tabs[tab].panes[pane];
        let Some(dir) = self.above(pane_shown).map(Path::to_path_buf) else {
            return;
        };
        let id = self.fresh_id();
        self.tabs[tab].panes[pane].parent_pending = Some((id, dir.clone()));
        self.effects.push(Effect::List {
            id,
            dir,
            sort: Sort::default(),
            limit: self.config.confine.clone(),
        });
    }

    /// Keeps cursors on screen and asks for whatever the screen lacks.
    fn finish(&mut self) {
        let layout = self.layout();
        self.fit_window(&layout);
        let scrolloff = self.config.scrolloff;
        let tab = self.tab;
        let mut watch = Vec::new();
        for &(p, area) in &layout.panes {
            let pane = &mut self.tabs[tab].panes[p];
            pane.scroll(area.rows(), scrolloff);
            if pane.listing.is_some() && pane.pending.is_none() && !self.shown.contains(&(tab, p)) {
                // Nobody watched it while it was hidden.
                self.refresh(tab, p);
            }
            let pane = &self.tabs[tab].panes[p];
            if pane.listing.is_none() && pane.pending.is_none() {
                let place = pane.source.clone();
                self.request(tab, p, Pending::climbing(place, Goal::Remembered));
            }
            let pane = &self.tabs[tab].panes[p];
            if pane.is_list() {
                // Only those of the rows on the screen: there may be too many.
                let rows = pane.top..pane.top + area.rows();
                let dirs = rows.map_while(|i| pane.entry(i)).map(|e| pane.dir_of(e));
                watch.extend(dirs.map(Path::to_path_buf));
            } else {
                // Inside an archive there is nothing to watch but its file.
                watch.push(pane.outer_dir().to_path_buf());
            }
            // Watched before it is read, so that no change is missed.
            let coming = pane.pending.as_ref().map(|w| &w.source);
            let coming = coming.filter(|place| place.list().is_none());
            watch.extend(coming.map(|place| place.dir().to_path_buf()));
        }
        self.shown = layout.panes.iter().map(|(p, _)| (tab, *p)).collect();
        if layout.parent.is_some() {
            let active = self.current_tab().active;
            let pane = &self.tabs[tab].panes[active];
            if let Some(dir) = self.above(pane).filter(|_| pane.listing.is_some()) {
                watch.push(dir.to_path_buf());
                let have = pane.parent.as_ref().is_some_and(|l| l.dir == dir);
                let asked = pane.parent_pending.as_ref().is_some_and(|(_, d)| d == dir);
                if !have && !asked {
                    self.request_parent(tab, active);
                }
            }
        }
        self.update_preview(&layout, &mut watch);
        watch.sort();
        watch.dedup();
        if watch != self.watched {
            self.watched.clone_from(&watch);
            self.effects.push(Effect::Watch(watch));
        }
    }

    fn update_preview(&mut self, layout: &Layout, watch: &mut Vec<PathBuf>) {
        let pane = self.pane();
        let wanted = match &self.mode {
            // The finder has its own preview, of the chosen result.
            Mode::Find(finder) => finder.current().map(|hit| Request {
                path: finder.root.join(&hit.path),
                entry: hit.entry.clone(),
                // The right half of the screen, inside its frame.
                width: (self.size.0 - self.size.0 / 2).saturating_sub(4),
                height: layout.rows,
                show_hidden: finder.hidden,
                viewers: self.viewers.clone(),
                archives: self.config.archives,
            }),
            _ => layout.preview.and_then(|area| {
                Some(Request {
                    path: pane.current_path()?,
                    entry: pane.current()?.clone(),
                    width: area.width.saturating_sub(4),
                    height: area.rows(),
                    show_hidden: pane.show_hidden,
                    viewers: self.viewers.clone(),
                    archives: self.config.archives,
                })
            }),
        };
        if let Some(request) = wanted.as_ref().filter(|r| r.entry.is_dir()) {
            watch.push(request.path.clone());
        }
        if wanted == self.previewed {
            return;
        }
        match &wanted {
            Some(request) => self.effects.push(Effect::Preview(request.clone())),
            None => {
                self.preview = None;
                self.effects.push(Effect::CancelPreview);
            }
        }
        self.previewed = wanted;
    }

    /// Something ran in the foreground and may have changed anything.
    pub fn returned(&mut self) -> Vec<Effect> {
        self.noticed_user();
        // The terminal may have forgotten the pictures it had.
        self.previewed = None;
        for (p, _) in self.layout().panes {
            if self.current_tab().panes[p].pending.is_none() {
                self.refresh(self.tab, p);
            }
        }
        self.finish();
        std::mem::take(&mut self.effects)
    }

    /// The window that explains a pending prefix: keys and descriptions.
    pub fn hints(&self) -> Vec<(String, String)> {
        if !self.parser.wants_hints() {
            return Vec::new();
        }
        if self.parser.awaiting_char() == Some(CharCommand::GoToMark) {
            let marks = self.marks();
            if !marks.is_empty() {
                return marks
                    .into_iter()
                    .map(|(name, mark)| {
                        let path = match &mark.file {
                            Some(file) => mark.dir.join(file),
                            None => mark.dir.clone(),
                        };
                        (name.to_string(), self.display_path(&path))
                    })
                    .collect();
            }
        }
        let catalog = self.catalog();
        let shell = self.may(Reach::Open);
        let window = self.window.is_some();
        let offered = |c| match c {
            Command::Shell | Command::Terminal | Command::TerminalTab => shell,
            Command::WindowFocus | Command::WindowPlace => window,
            _ => true,
        };
        let keys = self.parser.continuations(offered).into_iter();
        keys.map(|(keys, what)| (keys, catalog.text(&what)))
            .collect()
    }

    /// Warns, and leaves Visual, if the pane shows the inside of an archive.
    fn refuse_in_archive(&mut self) -> bool {
        let inside = self.pane().is_archive();
        if inside {
            self.refuse_archive();
        }
        inside
    }

    fn refuse_archive(&mut self) {
        if matches!(self.mode, Mode::Visual) {
            self.leave_visual();
        }
        self.warn("archives-read-only");
    }

    /// Name of the first component of a tab, for the tab bar.
    pub fn tab_title(&self, tab: usize) -> String {
        let tab = &self.tabs[tab];
        let source = &tab.panes[tab.active].source;
        if let Some(list) = source.list().and_then(|id| self.lists.get(&id)) {
            return self.catalog().text(&list.what);
        }
        let dir = source.dir();
        if dir == self.home {
            return "~".into();
        }
        match dir.file_name() {
            Some(name) => crate::text::display_name(name),
            None => "/".into(),
        }
    }

    fn prompt(&self, id: &'static str) -> String {
        format!("{} ", self.catalog().get(id))
    }

    /// What is typed in the last line, split at the cursor, after its label.
    pub fn typed_line(&self) -> Option<(String, &str, &str)> {
        let (label, line) = match &self.mode {
            Mode::Filter { line } => ("=".into(), line),
            Mode::MakeDir { line } => (self.prompt("prompt-mkdir"), line),
            Mode::Command(mode) => (":".into(), &mode.line),
            Mode::Find(finder) => (self.prompt("prompt-find"), &finder.line),
            _ => return None,
        };
        Some((label, line.before_cursor(), line.after_cursor()))
    }
}

fn save_tab(tab: &Tab) -> TabState {
    TabState {
        view: match tab.view {
            View::Miller => "miller",
            View::Dual => "dual",
            View::Single => "single",
        }
        .into(),
        active_pane: tab.active,
        miller_preview: tab.miller_preview,
        quick_preview: tab.quick_preview,
        panes: tab
            .panes
            .iter()
            .map(|pane| (pane, pane.history.dirs()))
            .map(|(pane, (history, history_at))| PaneState {
                // Of a list, the directory it was made from.
                dir: pane.dir().to_path_buf(),
                cursor: pane.dir_cursor().map(PathBuf::from).unwrap_or_default(),
                sort: pane.dir_sort().key.id().into(),
                reverse: pane.dir_sort().reverse,
                hidden: pane.show_hidden,
                history_at,
                history,
            })
            .collect(),
    }
}

/// `None` when the saved tab makes no sense.
fn restore_tab(saved: &TabState) -> Option<Tab> {
    let pane = |s: &PaneState| {
        if !s.dir.is_absolute() {
            return None;
        }
        let mut pane = Pane::new(s.dir.clone());
        pane.sort = Sort {
            key: SortKey::from_id(&s.sort).unwrap_or(SortKey::Name),
            reverse: s.reverse,
        };
        pane.show_hidden = s.hidden;
        pane.history = History::new(s.history.clone(), s.history_at);
        if !s.cursor.as_os_str().is_empty() {
            pane.remember(s.dir.clone(), s.cursor.clone().into_os_string());
        }
        Some(pane)
    };
    let [first, second] = saved.panes.as_slice() else {
        return None;
    };
    let mut tab = Tab::new(
        [pane(first)?, pane(second)?],
        match saved.view.as_str() {
            "dual" => View::Dual,
            "single" => View::Single,
            _ => View::Miller,
        },
    );
    tab.active = saved.active_pane.min(1);
    tab.miller_preview = saved.miller_preview;
    tab.quick_preview = saved.quick_preview;
    Some(tab)
}
