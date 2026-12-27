#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Delete,
    Yank,
    DeleteForever,
}

/// Vertical movements over the list. All are linewise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Down,
    Up,
    /// `gg`: position n, or the first.
    First,
    /// `G`: position n, or the last.
    Last,
    HalfPageDown,
    PageDown,
    PageUp,
    Find {
        c: char,
        backward: bool,
    },
    RepeatFind {
        reverse: bool,
    },
    SearchNext {
        reverse: bool,
    },
    Mark(char),
}

/// Commands that wait for one more character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharCommand {
    FindForward,
    FindBackward,
    SetMark,
    GoToMark,
}

/// Everything a key sequence can mean besides counts, registers and motions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Operator(Operator),
    Motion(Motion),
    Char(CharCommand),
    Parent,
    Open,
    ScrollTop,
    ScrollMiddle,
    ScrollBottom,
    HistoryBack,
    HistoryForward,
    Put,
    PutMove,
    LinkAbsolute,
    LinkRelative,
    Visual,
    ReselectVisual,
    ToggleMark,
    Undo,
    Redo,
    Repeat,
    RenameEnd,
    RenameStart,
    RenameEmpty,
    RenameStem,
    /// To the directory where a file of a list is.
    RealDir,
    /// Out of the list, without touching the files.
    DropEntries,
    ToggleHidden,
    Filter,
    FuzzyFind,
    CommandLine,
    OtherPane,
    PaneLeft,
    PaneRight,
    PaneJobs,
    /// To the window of Claude.
    WindowFocus,
    /// The window of Claude at the right or floating.
    WindowPlace,
    SwapPanes,
    OnlyPane,
    TwoPanes,
    SplitLeft,
    SplitRight,
    TabNew,
    TabClose,
    TabPrevious,
    TabNext,
    ViewDual,
    ViewMiller,
    TogglePreview,
    SyncOther,
    SyncOtherToCursor,
    SyncOtherAndFocus,
    YankPath,
    YankDir,
    Shell,
    Terminal,
    TerminalTab,
    EditBeside,
    EditTab,
    SortMenu,
    OpenBackground,
    DirSize,
    EditConfig,
    ToggleWrap,
    ViewFile,
    EditFile,
    CopyToOther,
    MoveToOther,
    MakeDir,
    TrashFile,
    QuitSave,
    QuitDiscard,
    Suspend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Operator plus motion, both ends included.
    Motion(Motion, Option<usize>),
    /// Doubled operator: n files from the cursor.
    Lines(usize),
    /// The Visual selection.
    Selection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Move {
        motion: Motion,
        count: Option<usize>,
    },
    Operate {
        operator: Operator,
        register: Option<char>,
        target: Target,
    },
    SetMark(char),
    Run {
        command: Command,
        register: Option<char>,
        count: Option<usize>,
    },
    /// `Esc` with nothing pending.
    Escape,
}
