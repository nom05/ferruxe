//! Section 16: the window of Claude inside ferruxe.

mod common;

use common::{Harness, write};
use ferruxe::claude::News;
use ferruxe::claude::open::Opened;
use ferruxe::config::{Place, View};
use ferruxe::core::Message;
use ferruxe::core::layout::{self, Input, Layout, Rect};

fn input(size: (u16, u16), view: View, place: Place) -> Input {
    Input {
        size,
        view,
        active: 0,
        preview: view == View::Miller,
        ratio: [2, 6, 4],
        split: 0,
        jobs: 0,
        window: Some(place),
    }
}

/// Cells inside the frame, and whether it floats.
fn inside(layout: &Layout) -> (u16, u16, bool) {
    let window = layout.window.unwrap();
    let (width, height) = window.inner();
    (width, height, window.floats)
}

/// `f01` to `f60`, with the window open.
fn sixty(size: (u16, u16), config: &str) -> Harness {
    let mut h = files(size, config);
    open(&mut h);
    h
}

fn files(size: (u16, u16), config: &str) -> Harness {
    Harness::new(size, config, |home| {
        for i in 1..=60 {
            write(&home.join(format!("d/f{i:02}")), "");
        }
        home.join("d")
    })
}

fn news(h: &mut Harness, news: News) {
    let effects = h.state.message(Message::Claude(news));
    h.carry_out(effects);
}

/// As if Claude Code had just started.
fn open(h: &mut Harness) {
    news(h, News::Opened(Ok(Opened::Here(1))));
}

// --- Where it goes ----------------------------------------------------------

#[test]
fn k25_k26_the_fixed_place_is_the_lower_half_of_the_right() {
    let l = layout::compute(&input((160, 45), View::Miller, Place::Auto));
    assert_eq!(inside(&l), (52, 19, false));
    let (above, window) = (l.preview.unwrap(), l.window.unwrap().area);
    assert_eq!((above.x, above.width), (window.x, window.width));
    assert_eq!(above.y + above.height, window.y);
    // An odd row is for what is above.
    let l = layout::compute(&input((160, 46), View::Miller, Place::Auto));
    let (above, window) = (l.preview.unwrap(), l.window.unwrap().area);
    assert_eq!((above.height, window.height), (22, 21));

    // Without a preview, the whole column.
    let mut without = input((160, 45), View::Miller, Place::Auto);
    without.preview = false;
    let l = layout::compute(&without);
    let window = l.window.unwrap().area;
    assert_eq!((window.y, window.height, l.preview), (1, 42, None));
    assert_eq!(l.panes[0].1.x + l.panes[0].1.width, window.x);

    let l = layout::compute(&input((160, 45), View::Dual, Place::Auto));
    let window = l.window.unwrap();
    assert_eq!((l.panes[0].1.height, l.panes[1].1.height), (42, 21));
    assert_eq!(
        (window.area.x, window.area.y, window.floats),
        (80, 22, false)
    );
    // The preview takes the side of the pane that is not active.
    for active in [0, 1] {
        let l = layout::compute(&Input {
            active,
            preview: true,
            ..input((160, 45), View::Dual, Place::Auto)
        });
        let (pane, preview) = (l.panes[0].1, l.preview.unwrap());
        let (left, right) = if active == 0 {
            (pane, preview)
        } else {
            (preview, pane)
        };
        assert_eq!((left.height, right.height), (42, 21), "{active}");
    }
}

#[test]
fn k26_the_floating_place_is_in_the_middle() {
    let l = layout::compute(&input((160, 45), View::Miller, Place::Float));
    let window = l.window.unwrap();
    let middle = Rect {
        x: 30,
        y: 7,
        width: 100,
        height: 30,
    };
    assert_eq!((window.area, window.floats), (middle, true));
    assert_eq!(l.panes[0].1.height, 42, "the panes go on as they were");
    let at = |size| {
        let l = layout::compute(&input(size, View::Miller, Place::Float));
        let area = l.window.unwrap().area;
        (area.x, area.y, area.width, area.height)
    };
    assert_eq!(at((90, 30)), (4, 2, 82, 25));
    assert_eq!(at((68, 23)), (4, 2, 60, 18));
    assert_eq!(at((67, 23)), (0, 1, 67, 20));
    assert_eq!(at((68, 22)), (0, 1, 68, 19));
    assert_eq!(at((40, 10)), (0, 1, 40, 7));
    // Alone there is no column at the right.
    for place in [Place::Auto, Place::Panel] {
        let mut single = input((200, 60), View::Single, place);
        assert!(layout::compute(&single).window.unwrap().floats);
        single.preview = true;
        assert!(layout::compute(&single).window.unwrap().floats);
    }
}

#[test]
fn k26_each_place_wants_its_cells() {
    // In two panes the half at the right is as wide as it seems, and the
    // window is half as high as the body.
    let floats = |width: u16, height: u16, place| {
        let size = ((width + 2) * 2, (height + 2) * 2 + 3);
        let (w, h, floats) = inside(&layout::compute(&input(size, View::Dual, place)));
        assert!(floats || (w, h) == (width, height));
        floats
    };
    for (place, width, height) in [(Place::Auto, 40, 12), (Place::Panel, 30, 8)] {
        assert!(!floats(width, height, place));
        assert!(floats(width - 1, height, place));
        assert!(floats(width, height - 1, place));
    }
    assert!(floats(60, 30, Place::Float));
}

fn apart(a: Rect, b: Rect) -> bool {
    a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y
}

#[test]
fn k26_nothing_overlaps_at_any_size() {
    for width in 1..=300 {
        for height in 1..=100 {
            for view in [View::Miller, View::Dual, View::Single] {
                for place in [Place::Auto, Place::Panel, Place::Float] {
                    for (active, preview, jobs) in [(0, true, 0), (1, false, 3), (1, true, 9)] {
                        let l = layout::compute(&Input {
                            active,
                            preview,
                            jobs,
                            ..input((width, height), view, place)
                        });
                        let Some(window) = l.window else {
                            assert!(l.too_small);
                            continue;
                        };
                        let mut all: Vec<Rect> = l.panes.iter().map(|(_, r)| *r).collect();
                        all.extend([l.parent, l.preview, l.jobs].into_iter().flatten());
                        if !window.floats {
                            all.push(window.area);
                        }
                        let at = (width, height, view, place);
                        for (i, a) in all.iter().chain([&window.area]).enumerate() {
                            assert!(a.width >= 2 && a.height >= 2, "{at:?}");
                            assert!(a.x + a.width <= width, "{at:?}");
                            assert!(a.y >= 1 && a.y + a.height <= height - 2, "{at:?}");
                            assert!(all[..i.min(all.len())].iter().all(|b| {
                                window.floats && i == all.len() || a == b || apart(*a, *b)
                            }));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn k26_it_moves_with_whatever_changes_the_place() {
    let floats = |h: &Harness| h.state.layout().window.unwrap().floats;
    let mut h = sixty((160, 45), "");
    assert!(!floats(&h));
    h.state.resize((100, 30));
    assert!(floats(&h), "40 cells do not fit there");
    h.state.resize((160, 45));
    assert!(!floats(&h));
    h.configure("[claude]\nwindow = \"float\"\n");
    assert!(floats(&h));
    h.configure("[claude]\nwindow = \"panel\"\n");
    h.state.resize((100, 30));
    assert!(!floats(&h));
}

// --- Rows of each pane ------------------------------------------------------

#[test]
fn k27_each_pane_scrolls_by_its_own_rows() {
    let mut h = sixty((160, 45), "[ui]\nview = \"dual\"\nscrolloff = 0\n");
    news(&mut h, News::Opened(Ok(Opened::Listening)));
    let visible = |h: &Harness, side: usize| {
        let pane = &h.state.current_tab().panes[side];
        let rows = h.state.layout().rows_of(side);
        assert!((pane.top..pane.top + rows).contains(&pane.cursor));
        (pane.top, pane.cursor, rows)
    };
    h.state.focus_files();
    h.keys("G");
    assert_eq!(visible(&h, 0), (20, 59, 40));
    h.keys("gg<c-d>");
    assert_eq!(visible(&h, 0).1, 20);
    h.keys("<tab>G");
    assert_eq!(visible(&h, 1), (41, 59, 19));
    h.keys("gg<c-d>");
    assert_eq!(visible(&h, 1).1, 9);
    h.keys("gg<c-f>");
    assert_eq!(visible(&h, 1), (19, 19, 19));
    h.keys("gg29jzb");
    assert_eq!(visible(&h, 1), (11, 29, 19));
    h.keys("zz");
    assert_eq!(visible(&h, 1), (20, 29, 19));
    // The one at the left uses all its rows, whoever has the focus.
    h.keys("<tab>gg39j");
    assert_eq!(visible(&h, 0), (0, 39, 40));
}

// --- On the screen ----------------------------------------------------------

const SIZES: [(u16, u16); 3] = [(160, 45), (90, 30), (60, 20)];

#[test]
fn k25_screens() {
    for (width, height) in SIZES {
        for (view, keys) in [("miller", ""), ("dual", "M"), ("single", "<c-w>o")] {
            for place in ["panel", "float"] {
                let config = format!("[claude]\nwindow = \"{place}\"\n");
                let mut h = files((width, height), &config);
                h.keys(keys);
                open(&mut h);
                let floats = h.state.layout().window.unwrap().floats;
                if floats == (place == "panel") {
                    // It does not fit: it is the other one.
                    continue;
                }
                let name = format!("{view}_{place}_{width}x{height}");
                insta::assert_snapshot!(name.clone(), h.screen());
                if (width, height) == (160, 45) {
                    h.state.focus_files();
                    insta::assert_snapshot!(format!("{name}_apart"), h.screen());
                }
            }
        }
    }
}
