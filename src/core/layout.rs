use crate::config::{Place, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// Where each part of the screen goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub too_small: bool,
    pub parent: Option<Rect>,
    /// Index of each pane shown and its place.
    pub panes: Vec<(usize, Rect)>,
    pub preview: Option<Rect>,
    /// The operations panel.
    pub jobs: Option<Rect>,
    /// The window of Claude, that goes over the rest if it floats.
    pub window: Option<Window>,
    /// Rows inside a frame as high as the body.
    pub rows: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub area: Rect,
    pub floats: bool,
}

impl Rect {
    /// Rows inside its frame.
    pub fn rows(&self) -> usize {
        usize::from(self.height.saturating_sub(2))
    }
}

impl Window {
    /// Columns and rows inside its frame.
    pub fn inner(&self) -> (u16, u16) {
        let inside = |n: u16| n.saturating_sub(2);
        (inside(self.area.width), inside(self.area.height))
    }
}

impl Layout {
    /// Rows of the list of a pane. One that is not shown has them all.
    pub fn rows_of(&self, pane: usize) -> usize {
        let shown = self.panes.iter().find(|(p, _)| *p == pane);
        shown.map_or(self.rows, |(_, area)| area.rows())
    }
}

pub const MIN_WIDTH: u16 = 40;
pub const MIN_HEIGHT: u16 = 10;
/// Below these widths the parent and then the preview give up their place.
const PARENT_FROM: u16 = 100;
const PREVIEW_FROM: u16 = 70;
/// Narrowest column that the split can leave.
const MIN_COLUMN: u16 = 16;

pub struct Input {
    pub size: (u16, u16),
    pub view: View,
    pub active: usize,
    pub preview: bool,
    pub ratio: [u16; 3],
    /// Columns that the user moved the split, to the right.
    pub split: i32,
    /// Jobs to show.
    pub jobs: usize,
    /// Where the window of Claude is wanted, if it is shown.
    pub window: Option<Place>,
}

/// What a fixed window must have inside: to be there by itself, and to be
/// there because the user wants it.
const ROOM: (u16, u16) = (40, 12);
const TIGHT: (u16, u16) = (30, 8);
/// The largest that floats, and the least that the panes must have for it to
/// leave something around.
const FLOATING: (u16, u16) = (100, 30);
const AROUND: (u16, u16) = (68, 20);

/// Most jobs that the panel shows at once.
const MAX_JOBS: usize = 5;
/// Rows that the lists keep, frame included.
const MIN_LIST: u16 = 5;

/// Moves a boundary, keeping both sides usable.
fn shift(at: u16, split: i32, total: u16) -> u16 {
    let max = i32::from(total.saturating_sub(MIN_COLUMN).max(MIN_COLUMN));
    (i32::from(at) + split).clamp(i32::from(MIN_COLUMN), max) as u16
}

pub fn compute(input: &Input) -> Layout {
    let Some(place) = input.window else {
        return arrange(input, false);
    };
    let least = match place {
        Place::Auto => ROOM,
        Place::Panel => TIGHT,
        Place::Float => (u16::MAX, u16::MAX),
    };
    let fixed = arrange(input, true);
    let fits = |window: Window| {
        let (width, height) = window.inner();
        width >= least.0 && height >= least.1
    };
    if fixed.too_small || fixed.window.is_some_and(fits) {
        return fixed;
    }
    Layout {
        window: Some(floating(input.size)),
        ..arrange(input, false)
    }
}

/// In the middle of what is between the tabs and the status line.
fn floating((width, height): (u16, u16)) -> Window {
    let body = height - 3;
    let (w, h) = if width < AROUND.0 || body < AROUND.1 {
        (width, body)
    } else {
        (FLOATING.0.min(width - 8), FLOATING.1.min(body - 2))
    };
    Window {
        area: Rect {
            x: (width - w) / 2,
            y: 1 + (body - h) / 2,
            width: w,
            height: h,
        },
        floats: true,
    }
}

/// The upper part of a column, and the lower one for the window.
fn halve(column: Rect) -> (Rect, Window) {
    let height = column.height / 2;
    let above = Rect {
        height: column.height - height,
        ..column
    };
    let area = Rect {
        y: above.y + above.height,
        height,
        ..column
    };
    let floats = false;
    (above, Window { area, floats })
}

/// Everything but a floating window. `fixed` is whether there is one at the
/// right, however small it is.
fn arrange(input: &Input, fixed: bool) -> Layout {
    let (width, height) = input.size;
    if width < MIN_WIDTH || height < MIN_HEIGHT {
        return Layout {
            too_small: true,
            rows: 1,
            ..Layout::default()
        };
    }
    // Tab bar above; status and message lines below.
    let body = height - 3;
    let wanted = match input.jobs {
        0 => 0,
        n => n.min(MAX_JOBS) as u16 + 2,
    };
    let jobs = wanted.min(body.saturating_sub(MIN_LIST));
    let jobs = if jobs < 3 { 0 } else { jobs };
    let body = body - jobs;
    let column = |x: u16, width: u16| Rect {
        x,
        y: 1,
        width,
        height: body,
    };
    let mut layout = Layout {
        rows: usize::from(body - 2),
        jobs: (jobs > 0).then_some(Rect {
            x: 0,
            y: 1 + body,
            width,
            height: jobs,
        }),
        ..Layout::default()
    };
    let other = 1 - input.active;
    match input.view {
        View::Miller => {
            let preview = input.preview && width >= PREVIEW_FROM;
            let [a, b, c] = input.ratio.map(u32::from);
            let parts = |n: u32, of: u32| (u32::from(width) * n / of.max(1)) as u16;
            let right = preview || fixed;
            let left = match (width >= PARENT_FROM, right) {
                (true, true) => parts(a, a + b + c),
                (true, false) => parts(a, a + b + c).min(width / 3),
                _ => 0,
            };
            if left > 0 {
                layout.parent = Some(column(0, left));
            }
            let rest = width - left;
            if right {
                let list = (u32::from(rest) * b / (b + c).max(1)) as u16;
                let list = shift(list, input.split, rest);
                layout.panes.push((input.active, column(left, list)));
                let place = column(left + list, rest - list);
                if preview && fixed {
                    let (above, window) = halve(place);
                    layout.preview = Some(above);
                    layout.window = Some(window);
                } else if fixed {
                    let (area, floats) = (place, false);
                    layout.window = Some(Window { area, floats });
                } else {
                    layout.preview = Some(place);
                }
            } else {
                layout.panes.push((input.active, column(left, rest)));
            }
        }
        View::Dual | View::Single => {
            let two = input.view == View::Dual || input.preview;
            if !two {
                layout.panes.push((input.active, column(0, width)));
                return layout;
            }
            let first = shift(width / 2, input.split, width);
            let mut halves = [column(0, first), column(first, width - first)];
            if input.view == View::Single {
                layout.panes.push((input.active, halves[0]));
                layout.preview = Some(halves[1]);
                return layout;
            }
            if fixed {
                let (above, window) = halve(halves[1]);
                halves[1] = above;
                layout.window = Some(window);
            }
            layout.panes.push((input.active, halves[input.active]));
            if input.preview {
                layout.preview = Some(halves[other]);
            } else {
                layout.panes.push((other, halves[other]));
            }
            layout.panes.sort_by_key(|(i, _)| *i);
        }
    }
    layout
}

/// How far the split can move from its place, so that it does not wind up
/// beyond the edge.
pub fn clamp_split(input: &Input) -> i32 {
    // A window that stops fitting, or starts to, does not count: the edge is
    // the one that there would be with it at the right.
    let at = |split: i32| compute(&Input { split, ..*input }).window;
    let fixed = |window: Option<Window>| window.is_some_and(|w| !w.floats);
    let fixed = fixed(at(0)) || fixed(at(input.split));
    let edge = |split: i32| {
        let layout = arrange(&Input { split, ..*input }, fixed);
        layout.panes.first().map(|(_, r)| {
            let right = input.view != View::Miller && r.x > 0;
            i32::from(if right { r.x } else { r.x + r.width })
        })
    };
    match (edge(0), edge(input.split)) {
        (Some(from), Some(to)) => to - from,
        _ => 0,
    }
}
