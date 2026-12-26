//! Section 16: the window of Claude inside ferruxe.

mod common;

use common::{Harness, write};
use ferruxe::claude::open::Opened;
use ferruxe::claude::{News, Order};
use ferruxe::config::{Place, View};
use ferruxe::core::layout::{self, Input, Layout, Rect};
use ferruxe::core::{Effect, Message};
use ferruxe::ui::Depth;
use proptest::prelude::*;
use ratatui::buffer::Cell;
use ratatui::style::{Color, Modifier};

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

// --- What it draws ----------------------------------------------------------

fn output(h: &mut Harness, bytes: &[u8]) {
    let bytes = bytes.to_vec();
    news(h, News::Output { id: 1, bytes });
}

/// The cells inside the frame, from the first to the last row.
fn drawn(h: &Harness, depth: Depth) -> Vec<Vec<Cell>> {
    let area = h.state.layout().window.unwrap().area;
    let terminal = h.terminal(depth);
    let buffer = terminal.backend().buffer();
    let columns = area.x + 1..area.x + area.width - 1;
    (area.y + 1..area.y + area.height - 1)
        .map(|y| columns.clone().map(|x| buffer[(x, y)].clone()).collect())
        .collect()
}

fn row(h: &Harness, y: usize) -> String {
    let cells = &drawn(h, Depth::True)[y];
    let text: String = cells.iter().map(|c| c.symbol()).collect();
    text.trim_end().into()
}

#[test]
fn k34_colors_and_attributes() {
    let mut h = sixty((160, 45), "");
    output(
        &mut h,
        b"\x1b[1mB\x1b[0;2mD\x1b[0;3mI\x1b[0;4mU\x1b[0;7mR\x1b[0m.\
          \x1b[38;2;10;20;200mT\x1b[48;5;33mX\x1b[0;31mr\x1b[0m",
    );
    let cells = &drawn(&h, Depth::True)[0];
    let modifiers = [
        Modifier::BOLD,
        Modifier::DIM,
        Modifier::ITALIC,
        Modifier::UNDERLINED,
        Modifier::REVERSED,
        Modifier::empty(),
    ];
    for (cell, modifier) in cells.iter().zip(modifiers) {
        assert_eq!(cell.modifier, modifier, "{cell:?}");
    }
    let plain = (cells[5].fg, cells[5].bg);
    assert_eq!(
        (cells[6].fg, cells[6].bg),
        (Color::Rgb(10, 20, 200), plain.1)
    );
    assert_eq!(cells[7].fg, Color::Rgb(10, 20, 200));
    assert_eq!(cells[7].bg, Color::Indexed(33));
    assert_eq!((cells[8].fg, cells[8].bg), (Color::Indexed(1), plain.1));
    // The colors go down with those of ferruxe.
    let cells = &drawn(&h, Depth::Ansi256)[0];
    assert!(
        matches!(cells[6].fg, Color::Indexed(16..)),
        "{:?}",
        cells[6]
    );
    let cells = &drawn(&h, Depth::None)[0];
    assert!(
        cells
            .iter()
            .all(|c| (c.fg, c.bg) == (Color::Reset, Color::Reset))
    );
    assert_eq!(cells[0].modifier, Modifier::BOLD);
}

#[test]
fn k34_wide_and_combined_characters() {
    let mut h = sixty((160, 45), "");
    output(&mut h, "日本 e\u{301} ❤\u{fe0f}|\r\n".as_bytes());
    let cells = &drawn(&h, Depth::True)[0];
    let symbols: Vec<&str> = cells.iter().take(10).map(|c| c.symbol()).collect();
    assert_eq!((symbols[0], symbols[2]), ("日", "本"));
    assert_eq!((symbols[4], symbols[5], symbols[6]), (" ", "e\u{301}", " "));
    assert_eq!((symbols[7], symbols[9]), ("❤\u{fe0f}", "|"));
    // One that does not fit in the last column goes to the next row.
    output(&mut h, format!("{}日x", "-".repeat(51)).as_bytes());
    assert_eq!(row(&h, 1), "-".repeat(51));
    assert!(row(&h, 2).starts_with('日'));
    // Cut by a change of size, it does not go over the frame.
    output(&mut h, b"\x1b[2J\x1b[H");
    output(&mut h, format!("{}日", "-".repeat(50)).as_bytes());
    h.state.resize((158, 45));
    let width = h.state.window.as_ref().unwrap().size().0;
    for size in (100..158).rev() {
        h.state.resize((size, 45));
        let screen = h.screen();
        for line in screen.lines() {
            let mut frame = line.chars().filter(|c| "│╮╯".contains(*c));
            assert!(frame.next().is_some() || !line.contains('日'), "{line}");
        }
    }
    assert!(width < 52);
}

#[test]
fn k34_the_other_screen_and_the_size() {
    let mut h = sixty((160, 45), "");
    let size = |h: &Harness| h.state.window.as_ref().unwrap().size();
    assert_eq!(size(&h), (52, 19));
    output(&mut h, b"antes\x1b[?1049h\x1b[Hdurante");
    assert_eq!(row(&h, 0), "durante");
    output(&mut h, b"\x1b[?1049l");
    assert_eq!(row(&h, 0), "antes");

    h.others.clear();
    let effects = h.state.resize((200, 60));
    h.carry_out(effects);
    let inside = h.state.layout().window.unwrap().inner();
    assert_eq!(size(&h), inside);
    // The program knows at the same time.
    let told = h.others.iter().filter_map(|e| match e {
        Effect::Claude(Order::Resize(size)) => Some(*size),
        _ => None,
    });
    assert_eq!(told.collect::<Vec<_>>(), [inside]);
    let last = format!("\x1b[{};{}H#", inside.1, inside.0);
    output(&mut h, last.as_bytes());
    let cells = drawn(&h, Depth::True);
    assert_eq!(cells.last().unwrap().last().unwrap().symbol(), "#");
}

#[test]
fn k34_the_cursor_is_where_the_program_leaves_it() {
    let mut h = sixty((160, 45), "");
    let area = h.state.layout().window.unwrap().area;
    let at = |h: &Harness| {
        let mut terminal = h.terminal(Depth::True);
        let visible = terminal.backend().cursor_visible();
        let at = terminal.get_cursor_position().unwrap();
        visible.then_some((at.x, at.y))
    };
    output(&mut h, b"ab\x1b[3;5H");
    assert_eq!(at(&h), Some((area.x + 5, area.y + 3)));
    output(&mut h, b"\x1b[?25l");
    assert_eq!(at(&h), None);
    output(&mut h, b"\x1b[?25h");
    h.state.focus_files();
    assert_eq!(at(&h), None, "the keys are not for it");
}

#[test]
fn k35_what_is_drawn_carries_no_orders() {
    let mut h = sixty((160, 45), "");
    let title = "\x1b]0;otro\x07\x07\x1b[8;5;5t\x1b[c\x1b[6n\x1b]8;;http://x\x07y\x1b]8;;\x07";
    output(&mut h, title.as_bytes());
    output(&mut h, "a\u{202e}b\u{200f}\u{9b}31m\x7f".as_bytes());
    assert_eq!(row(&h, 0), "yab31m");
    // What `sanitize` puts in its place does not push the frame.
    output(&mut h, "\x1b[2;52Hz\u{202e}\u{202e}".as_bytes());
    let line = h.screen().lines().nth(24).unwrap().to_string();
    assert!(line.ends_with("z│\""), "{line}");
    assert!(!h.others.iter().any(|e| matches!(e, Effect::Clipboard(_))));
}

#[test]
fn k40_a_text_without_end_does_not_grow() {
    let mut h = sixty((160, 45), "");
    output(&mut h, b"uno\r\n\x1b]0;");
    for _ in 0..64 {
        output(&mut h, &[b'x'; 64 * 1024]);
    }
    assert_eq!(row(&h, 0), "uno");
    // It ends at last, in any of the ways there are.
    output(&mut h, b"\x07dos\r\n\x1b]0;");
    output(&mut h, &[b'x'; 3 * 1024 * 1024]);
    output(&mut h, b"\x1b");
    output(&mut h, b"\\tres");
    assert_eq!((row(&h, 1), row(&h, 2)), ("dos".into(), "tres".into()));
}

fn piece() -> impl Strategy<Value = Vec<u8>> {
    let text = |t: &'static str| Just(t.as_bytes().to_vec());
    prop_oneof![
        4 => proptest::collection::vec(any::<u8>(), 0..40),
        3 => "\\PC{0,30}".prop_map(String::into_bytes),
        3 => (proptest::collection::vec(0_u16..400, 0..4), "[@-~]").prop_map(|(n, end)| {
            let n: Vec<String> = n.iter().map(ToString::to_string).collect();
            format!("\x1b[{}{end}", n.join(";")).into_bytes()
        }),
        2 => (0_u16..3000, prop_oneof![Just('h'), Just('l')])
            .prop_map(|(n, end)| format!("\x1b[?{n}{end}").into_bytes()),
        1 => text("\x1b[?1049h"),
        1 => text("\x1b[?1049l"),
        1 => text("\x1b[?6h\x1b[3;7r"),
        1 => text("\x1b]0;tit\x1b\\"),
        2 => text("日本語❤\u{fe0f}👨‍👩‍👧e\u{301}"),
        1 => text("\r\n\n\n\x08\t\x1bM"),
        1 => text("\x1bc"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    #[test]
    fn k35_nothing_that_comes_goes_out_of_the_window(
        pieces in proptest::collection::vec(piece(), 1..30),
        cuts in proptest::collection::vec(1_usize..50, 1..20),
        sizes in proptest::collection::vec((40_u16..180, 10_u16..60), 1..6),
    ) {
        let mut h = files((160, 45), "");
        open(&mut h);
        let bytes: Vec<u8> = pieces.concat();
        let (mut rest, mut turn) = (bytes.as_slice(), 0);
        while !rest.is_empty() {
            let (now, after) = rest.split_at(cuts[turn % cuts.len()].min(rest.len()));
            output(&mut h, now);
            rest = after;
            if turn % 4 == 3 {
                let effects = h.state.resize(sizes[turn / 4 % sizes.len()]);
                h.carry_out(effects);
            }
            turn += 1;
            if turn % 8 != 0 && !rest.is_empty() {
                continue;
            }
            let terminal = h.terminal(Depth::True);
            let with = terminal.backend().buffer().clone();
            for cell in with.content() {
                prop_assert!(!cell.symbol().chars().any(char::is_control), "{cell:?}");
            }
            // The rest of the screen is as if it had written nothing.
            let area = h.state.layout().window.unwrap().area;
            let mut empty = files(h.state.size, "");
            open(&mut empty);
            let terminal = empty.terminal(Depth::True);
            let without = terminal.backend().buffer();
            for y in 0..h.state.size.1 {
                for x in 0..h.state.size.0 {
                    let inside = (area.x + 1..area.x + area.width - 1).contains(&x)
                        && (area.y + 1..area.y + area.height - 1).contains(&y);
                    if !inside {
                        prop_assert_eq!(&with[(x, y)], &without[(x, y)], "{:?}", (x, y));
                    }
                }
            }
        }
    }
}
