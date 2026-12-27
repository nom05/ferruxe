//! Section 16: the window of Claude inside ferruxe.

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::{Harness, write};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ferruxe::claude::mind::{Effort, Model};
use ferruxe::claude::open::{Opened, Start};
use ferruxe::claude::{News, Order};
use ferruxe::config::{Images, Place, View, parse};
use ferruxe::core::layout::{self, Input, Layout, Rect};
use ferruxe::core::{Effect, Message, Mode};
use ferruxe::i18n::{Lang, Text};
use ferruxe::input::parse_keys;
use ferruxe::ops::{Conflict, Event, JobState, JobView, Progress, Stat};
use ferruxe::preview;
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

/// The user goes on with the files while it opens.
fn open_apart(h: &mut Harness) {
    h.keys(":claude<cr>s<cr><esc>");
    open(h);
}

/// What the program has been given since the last time.
fn typed(h: &mut Harness) -> String {
    let mut bytes = Vec::new();
    h.others.retain(|effect| match effect {
        Effect::Claude(Order::Type(more)) => {
            bytes.extend(more);
            false
        }
        _ => true,
    });
    String::from_utf8(bytes).unwrap()
}

fn focused(h: &Harness) -> bool {
    h.state.is_in_window()
}

fn visible(h: &Harness) -> bool {
    h.state.window.as_ref().unwrap().visible
}

fn floats(h: &Harness) -> bool {
    h.state.layout().window.unwrap().floats
}

fn active(h: &Harness) -> usize {
    h.state.current_tab().active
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
    let visible = |h: &Harness, side: usize| {
        let pane = &h.state.current_tab().panes[side];
        let rows = h.state.layout().rows_of(side);
        assert!((pane.top..pane.top + rows).contains(&pane.cursor));
        (pane.top, pane.cursor, rows)
    };
    h.keys("<c-w>hG");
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
                if floats(&h) == (place == "panel") {
                    // It does not fit: it is the other one.
                    continue;
                }
                let name = format!("{view}_{place}_{width}x{height}");
                insta::assert_snapshot!(name.clone(), h.screen());
                if (width, height) == (160, 45) {
                    let mut h = files((width, height), &config);
                    h.keys(keys);
                    open_apart(&mut h);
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
    h.keys("<c-w>w");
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

// --- Whom the keys are for --------------------------------------------------

#[test]
fn k28_with_the_focus_everything_is_for_the_program() {
    let mut h = sixty((160, 45), "[keys.normal]\nx = \"<c-w>ldd\"\n");
    let before = h.names("d");
    h.keys("dd<esc><tab>:q<cr><c-c>G'a");
    assert_eq!(typed(&mut h), "dd\x1b\t:q\r\x03G'a");
    assert_eq!((h.names("d"), h.cursor()), (before, "f01".into()));
    assert!(focused(&h) && h.others.iter().all(|e| matches!(e, Effect::Claude(_))));

    h.keys("<c-w>h");
    typed(&mut h);
    h.keys("jjdd:marks<cr><esc>");
    assert_eq!((typed(&mut h).as_str(), h.names("d").len()), ("", 59));
    // What is left of a binding is not for it either.
    h.keys("x");
    assert!(focused(&h));
    assert_eq!((typed(&mut h).as_str(), h.names("d").len()), ("", 59));
}

#[test]
fn k28_each_key_goes_to_whoever_has_the_focus_when_its_turn_comes() {
    let mut h = sixty((160, 45), "");
    h.keys("<c-w>h");
    typed(&mut h);
    // All at once, before anything is handled.
    for key in parse_keys("j<c-w>lhola<c-w>hj").unwrap() {
        h.state.push_key(key);
    }
    h.state.push_paste("no se pega".into());
    while let Some(effects) = h.state.step(true) {
        h.carry_out(effects);
    }
    assert_eq!(
        (typed(&mut h).as_str(), h.cursor().as_str()),
        ("hola", "f03")
    );
    assert_eq!(h.notice(), "lo pegado se ignora fuera de un texto");
}

#[test]
fn k29_from_the_files_in_miller() {
    let mut h = sixty((160, 45), "");
    h.keys("<c-w>h");
    for _ in 0..2 {
        assert!(!focused(&h));
        h.keys("<c-w>l");
        assert_eq!((focused(&h), active(&h)), (true, 0), "always to Claude");
        h.keys("<c-w>w");
    }
    h.keys("<c-w>b");
    assert!(focused(&h));
    h.keys("<c-w><c-w><a-c>");
    assert_eq!((focused(&h), visible(&h)), (false, false));
    // Hidden, there is only the other pane.
    h.keys("<c-w>l");
    assert_eq!((focused(&h), active(&h)), (false, 1));
    h.keys("<c-w>b");
    assert!(
        !focused(&h) && h.notice().contains("Alt-c"),
        "{}",
        h.notice()
    );
    h.keys("<a-c>");
    assert_eq!((focused(&h), visible(&h), active(&h)), (true, true, 1));
    // Out of the grammar: what was half typed is forgotten.
    h.keys("<c-w>h2d<a-c>");
    assert!(!visible(&h) && h.names("d").len() == 60);
    h.keys("d<esc><a-c>");
    // In Visual too, and the selection is still there.
    h.keys("<c-w>hvj<c-w>l");
    assert!(focused(&h) && matches!(h.state.mode, Mode::Visual));
    h.keys("<c-w>h<c-w>f");
    assert!(!focused(&h) && floats(&h) && matches!(h.state.mode, Mode::Visual));
    h.keys("<c-w>f<a-c><a-c>");
    assert!(focused(&h) && !floats(&h));
}

#[test]
fn k29_from_the_files_in_two_panes() {
    let mut h = sixty((160, 45), "");
    h.keys("<c-w>hM");
    h.keys("<c-w>l");
    assert_eq!((focused(&h), active(&h)), (false, 1));
    h.keys("<c-w>l");
    assert_eq!((focused(&h), active(&h)), (true, 1));
    h.keys("<c-w>h");
    assert_eq!((focused(&h), active(&h)), (false, 0));
    h.keys("<c-w>b<c-w>w");
    assert_eq!((focused(&h), active(&h)), (false, 0), "the last one");
    h.keys("<c-w>b<c-w>k");
    assert_eq!((focused(&h), active(&h)), (false, 1), "the one above");
    // Visual does not go from one pane to another.
    h.keys("<c-w>hv<c-w>l");
    assert_eq!(active(&h), 1);
    assert!(matches!(h.state.mode, Mode::Normal));
}

#[test]
fn k29_without_claude_the_keys_explain_themselves() {
    let mut h = files((160, 45), "");
    for keys in ["<a-c>", "<c-w>b", "<c-w>f"] {
        h.keys("j").keys(keys);
        assert!(h.notice().contains(":claude"), "{keys}: {}", h.notice());
    }
    h.keys("<c-w>l");
    assert_eq!(active(&h), 1, "as always");
    let mut h = files((160, 45), "[claude]\nopen = \"foot %s\"\n");
    h.keys("<a-c>");
    assert!(h.notice().contains("«open»"), "{}", h.notice());
}

#[test]
fn k29_from_claude() {
    let mut h = sixty((160, 45), "");
    h.keys("<c-w>.");
    assert_eq!(typed(&mut h), "\x17");
    h.keys("<c-z>");
    assert_eq!((typed(&mut h).as_str(), focused(&h)), ("", true));
    assert!(h.notice().contains("suspender"), "{}", h.notice());
    // Any other after `<c-w>` is lost.
    for key in ["x", "l", "<esc>", "<a-c>", "<cr>", "<c-h>"] {
        h.keys("<c-w>").keys(key);
        assert_eq!((typed(&mut h).as_str(), focused(&h)), ("", true), "{key}");
        assert!(visible(&h));
    }
    // It waits for as long as it takes.
    h.keys("<c-w>").timeout();
    h.advance(Duration::from_secs(9));
    assert_eq!(h.state.pending_keys(), "<c-w>");
    h.keys("f");
    assert_eq!((focused(&h), floats(&h)), (true, true));
    h.keys("<c-w>f");
    assert_eq!((focused(&h), floats(&h)), (true, false));
    // Whoever leaves a floating one hides it.
    for keys in ["<c-w>h", "<c-w>k", "<c-w>w", "<a-c>"] {
        h.keys("<c-w>f").keys(keys);
        assert_eq!((focused(&h), visible(&h)), (false, false), "{keys}");
        h.keys("<a-c><c-w>f");
        assert_eq!((focused(&h), floats(&h)), (true, false), "{keys}");
    }
    assert_eq!(typed(&mut h), "");
}

#[test]
fn k29_what_does_not_fit_goes_on_floating() {
    let mut h = sixty((90, 20), "");
    assert!(floats(&h));
    h.keys("<c-w>f");
    assert!(floats(&h) && focused(&h));
    assert!(h.notice().contains("no hay sitio"), "{}", h.notice());
    // It is what the user wants: there it goes when it fits.
    h.state.resize((90, 30));
    assert!(!floats(&h));
    h.keys("<c-w>f");
    h.state.resize((160, 45));
    assert!(floats(&h), "until ferruxe is closed");
    h.keys("<a-c><c-w>o<a-c><c-w>f");
    assert!(h.notice().contains("un solo panel"), "{}", h.notice());
}

#[test]
fn k30_a_question_is_not_answered_from_the_window() {
    for (floating, key) in [(false, "Ctrl-w h"), (true, "Alt-c")] {
        let place = if floating { "float" } else { "auto" };
        let mut h = sixty((160, 45), &format!("[claude]\nwindow = \"{place}\"\n"));
        h.keys("<a-c>DD");
        assert!(matches!(h.state.mode, Mode::Confirm(_)));
        let there = h.names("d");
        open(&mut h);
        typed(&mut h);
        for keys in ["s", "n", "<cr>", "<esc>", "y"] {
            h.keys(keys);
            assert!(matches!(h.state.mode, Mode::Confirm(_)), "{keys}");
            let last = h.screen().lines().last().unwrap().to_string();
            assert!(last.contains("ferruxe pregunta algo"), "{last}");
            assert!(last.contains(key), "{last}");
        }
        assert_eq!((typed(&mut h).as_str(), h.names("d")), ("sn\r\x1by", there));
        // Back in the files it is answered.
        h.keys(if floating { "<a-c>n" } else { "<c-w>hn" });
        assert!(matches!(h.state.mode, Mode::Normal));
    }
}

#[test]
fn k30_a_conflict_that_appears_is_told() {
    let mut h = sixty((160, 45), "");
    let side = |name: &str| (Stat::of(&h.home.join(name)).unwrap(), h.home.join(name));
    let ((source, from), (target, to)) = (side("d/f01"), side("d/f02"));
    let conflict = Conflict {
        id: 7,
        from,
        to,
        source,
        target,
        origin: None,
    };
    let job = JobView {
        id: 1,
        title: "job-empty-trash".into(),
        state: JobState::Waiting,
        progress: Progress::default(),
        speed: 0,
        left: None,
        conflicts: vec![conflict],
        errors: Vec::new(),
        failed: 0,
    };
    h.keys("escribo");
    let effects = h.state.message(Message::Job(Event::Jobs(vec![job])));
    h.carry_out(effects);
    h.keys("s");
    let last = h.screen().lines().last().unwrap().to_string();
    assert!(last.contains("ferruxe pregunta algo: Ctrl-w h"), "{last}");
    assert!(focused(&h) && typed(&mut h) == "escribos");
}

#[test]
fn k33_a_paste_goes_to_whoever_has_the_focus() {
    let mut h = sixty((160, 45), "");
    let paste = |h: &mut Harness, text: &str| {
        h.state.push_paste(text.into());
        while let Some(effects) = h.state.step(true) {
            h.carry_out(effects);
        }
    };
    paste(&mut h, "uno\ndos\x1b[201~tres");
    assert_eq!(typed(&mut h), "\x1b[200~uno\ndostres\x1b[201~");
    h.keys("<c-w>h=");
    typed(&mut h);
    paste(&mut h, "f0\n7");
    assert_eq!(h.names_shown(), ["f07"]);
    assert_eq!(typed(&mut h), "");
}

#[test]
fn k28_the_program_knows_whether_it_has_the_focus() {
    let mut h = sixty((160, 45), "");
    h.keys("<c-w>h<c-w>l");
    assert_eq!(typed(&mut h), "", "it has not asked");
    output(&mut h, b"\x1b[?1004;2004h");
    assert_eq!(typed(&mut h), "\x1b[I");
    h.keys("<c-w>h");
    assert_eq!(typed(&mut h), "\x1b[O");
    h.keys("jk<a-c><a-c>");
    assert_eq!(typed(&mut h), "\x1b[I");
    h.keys("<a-c>");
    assert_eq!(typed(&mut h), "\x1b[O");
    output(&mut h, b"\x1b[?1004l");
    h.keys("<a-c>");
    assert_eq!(typed(&mut h), "");
}

#[test]
fn k32_the_arrows_are_those_that_the_program_wants() {
    let mut h = sixty((160, 45), "");
    h.keys("<up>");
    output(&mut h, b"\x1b[?1h");
    h.keys("<up>");
    assert_eq!(typed(&mut h), "\x1b[A\x1bOA");
    // One that ferruxe does not know.
    let insert = KeyEvent::new(KeyCode::Insert, KeyModifiers::NONE);
    h.state.push_event(insert);
    let effects = h.state.message(Message::DirChanged("/".into()));
    h.carry_out(effects);
    assert_eq!(typed(&mut h), "\x1b[2~");
}

// --- Which model ------------------------------------------------------------

/// The model and the effort that Claude Code would be opened with.
fn mind(h: &Harness) -> (Option<String>, Option<&'static str>) {
    let wanted = h.state.wanted(Start::Open);
    (wanted.model, wanted.effort.map(Effort::name))
}

fn is_asked(h: &Harness) -> bool {
    matches!(h.state.mode, Mode::Mind(_))
}

/// What is left to remember since the last time.
fn remembered(h: &mut Harness) -> Vec<(&'static str, &'static str)> {
    let mut picks = Vec::new();
    h.others.retain(|effect| match effect {
        Effect::Claude(Order::Remember(pick)) => {
            picks.push((pick.model.name(), pick.effort.name()));
            false
        }
        _ => true,
    });
    picks
}

#[test]
fn k45_it_asks_which_model_before_opening() {
    let mut h = files((160, 45), "");
    h.keys(":claude<cr>s");
    assert!(is_asked(&h) && starts(&mut h) == 0);
    h.keys("<cr>");
    assert!(!is_asked(&h) && starts(&mut h) == 1);
    assert_eq!(mind(&h), (Some("sonnet".into()), Some("medium")));
    assert_eq!(remembered(&mut h), [("sonnet", "medium")]);

    // Each time that it is opened, from what was picked last.
    for (keys, model, effort) in [
        ("jl<cr>", "opus", "high"),
        ("gg<left><left><left><cr>", "haiku", "low"),
        ("<down><cr>", "sonnet", "low"),
        ("Gkllllll<cr>", "opus", "max"),
        ("kkkkhh<cr>", "haiku", "high"),
    ] {
        news(&mut h, News::Opened(Err("claude-missing".into())));
        h.keys(":claude<cr>");
        assert!(is_asked(&h) && starts(&mut h) == 0, "{keys}");
        h.keys(keys);
        assert_eq!(starts(&mut h), 1, "{keys}");
        assert_eq!(mind(&h), (Some(model.into()), Some(effort)), "{keys}");
        assert_eq!(remembered(&mut h), [(model, effort)], "{keys}");
    }
    // The same again: there is nothing new to remember.
    news(&mut h, News::Opened(Err("claude-missing".into())));
    h.keys(":claude curso<cr><cr>");
    assert_eq!((starts(&mut h), remembered(&mut h).len()), (1, 0));
    // Open, it is only shown.
    open(&mut h);
    h.keys("<a-c>:claude<cr>");
    assert!(focused(&h) && !is_asked(&h));
}

#[test]
fn k45_leaving_it_opens_nothing() {
    let mut h = files((160, 45), "");
    h.keys(":claude<cr>s<cr>");
    news(&mut h, News::Opened(Err("claude-missing".into())));
    assert_eq!((starts(&mut h), remembered(&mut h).len()), (1, 1));
    for keys in ["<esc>", "q", "<c-c>"] {
        h.keys(":claude<cr>jl").keys(keys);
        assert!(!is_asked(&h), "{keys}");
        assert_eq!((starts(&mut h), remembered(&mut h).len()), (0, 0), "{keys}");
        assert_eq!(mind(&h), (Some("sonnet".into()), Some("medium")), "{keys}");
    }
    h.keys("j");
    assert_eq!(h.cursor(), "f02");
}

#[test]
fn k45_the_one_that_claude_code_has() {
    let mut h = files((160, 45), "");
    h.keys(":claude<cr>sG");
    let screen = h.screen();
    assert!(
        screen.contains("el que ya uses") && !screen.contains('‹') && !screen.contains("h/l"),
        "{screen}"
    );
    // Its effort is its own too.
    h.keys("lll<cr>");
    assert_eq!(starts(&mut h), 1);
    assert_eq!(mind(&h), (None, None));
    assert_eq!(remembered(&mut h), [("own", "medium")]);
}

#[test]
fn k45_what_the_configuration_says_is_not_asked() {
    for (config, model, effort) in [
        ("model = \"fable\"", "fable", None),
        ("model = \"opus\"\neffort = \"max\"", "opus", Some("max")),
    ] {
        let mut h = files((160, 45), &format!("[claude]\n{config}\n"));
        h.keys(":claude<cr>s");
        assert!(!is_asked(&h) && starts(&mut h) == 1, "{config}");
        assert_eq!(mind(&h), (Some(model.into()), effort), "{config}");
    }
    let mut h = files((160, 45), "[claude]\neffort = \"low\"\n");
    h.keys(":claude<cr>sjll");
    let screen = h.screen();
    assert!(
        screen.contains("bajo") && !screen.contains("h/l"),
        "{screen}"
    );
    h.keys("<cr>");
    assert_eq!(mind(&h), (Some("opus".into()), Some("low")));
    // Also with that of Claude Code.
    news(&mut h, News::Opened(Err("claude-missing".into())));
    h.keys(":claude<cr>G<cr>");
    assert_eq!(mind(&h), (None, Some("low")));
    // Only listening, there is nobody to choose for.
    let mut h = files((160, 45), "");
    h.keys(":claude on<cr>s");
    assert!(!is_asked(&h) && starts(&mut h) == 1);
}

#[test]
fn k45_it_is_remembered_in_the_next_session() {
    let mut h = files((160, 45), "");
    h.keys(":claude<cr>sjl<cr>");
    let saved = h.state.snapshot();
    assert_eq!(
        (&*saved.claude_model, &*saved.claude_effort),
        ("opus", "high")
    );
    let mut h = files((160, 45), "");
    let dir = h.home.join("d");
    let effects = h.state.start(&[], &saved, &dir);
    h.carry_out(effects);
    h.keys(":claude<cr>");
    let Mode::Mind(menu) = &h.state.mode else {
        panic!("{}", h.screen())
    };
    assert_eq!(
        (menu.pick.model, menu.pick.effort),
        (Model::Opus, Effort::High)
    );
}

#[test]
fn k45_it_can_be_read_in_any_screen() {
    for lang in Lang::ALL {
        for size in [(40, 10), (60, 20), (160, 45)] {
            let mut h = files(size, &format!("[ui]\nlanguage = \"{}\"\n", lang.code()));
            h.keys(":claude<cr>y");
            let screen = h.screen();
            let words = |id| lang.catalog().get(id);
            let mut shown = vec!["Haiku".to_string(), "Sonnet".into(), "Opus".into()];
            shown.extend(
                [
                    "claude-pick-title",
                    "claude-effort-medium",
                    "claude-pick-help",
                ]
                .map(words),
            );
            if size.0 > 40 {
                shown.extend(Model::ALL.map(|m| words(m.label())));
            }
            for text in shown {
                assert!(
                    screen.contains(&text),
                    "{} {size:?} «{text}»\n{screen}",
                    lang.code()
                );
            }
        }
    }
}

#[test]
fn k46_claude_code_says_what_it_is_there_for() {
    for lang in Lang::ALL {
        let h = files((80, 24), &format!("[ui]\nlanguage = \"{}\"\n", lang.code()));
        let welcome = h.state.wanted(Start::Open).welcome;
        let lines: Vec<&str> = welcome.lines().collect();
        assert_eq!(lines.len(), 3, "{welcome}");
        // It fits in the smallest window.
        assert!(lines.iter().all(|l| l.chars().count() <= 72), "{welcome}");
        assert!(lines[0].contains("Claude Code") && lines[0].contains("ferruxe"));
        assert!(lines[1].contains("Ctrl-o"));
        assert!(lines[2].contains("/ferruxe:course") && lines[2].contains(":claude c"));
        // Whoever has just asked for the course knows where it is.
        let course = h.state.wanted(Start::Course).welcome;
        assert_eq!(course.lines().collect::<Vec<_>>(), lines[..2]);
        // The word of each language works in all of them.
        let (_, word) = lines[2].split_once(":claude ").unwrap();
        let word = word.split(' ').next().unwrap();
        let own = match lang {
            Lang::En => "course",
            Lang::Fr => "cours",
            _ => "curso",
        };
        assert_eq!(word, own);
        for lang in Lang::ALL {
            let mut h = files((80, 24), &format!("[ui]\nlanguage = \"{}\"\n", lang.code()));
            let yes = match lang {
                Lang::En => 'y',
                Lang::Fr => 'o',
                _ => 's',
            };
            h.keys(&format!(":claude {word}<cr>{yes}<cr>"));
            let is_it = |e: &Effect| matches!(e, Effect::Claude(Order::Start(Start::Course)));
            assert!(h.others.iter().any(is_it), "{word} {}", lang.code());
        }
    }
}

// --- Beginning and ending ---------------------------------------------------

fn starts(h: &mut Harness) -> usize {
    let is_it = |e: &Effect| matches!(e, Effect::Claude(Order::Start(_)));
    let count = h.others.iter().filter(|e| is_it(e)).count();
    h.others.retain(|e| !is_it(e));
    count
}

#[test]
fn k17_opening_it_again_shows_it() {
    let mut h = files((160, 45), "");
    h.keys(":claude<cr>s<cr>");
    assert_eq!(starts(&mut h), 1);
    // Still on its way.
    h.keys(":claude<cr>");
    assert_eq!(starts(&mut h), 0);
    news(&mut h, News::Opened(Err("claude-missing".into())));
    h.keys(":claude<cr><cr>");
    assert_eq!(starts(&mut h), 1);
    open(&mut h);
    assert!(focused(&h) && visible(&h));
    h.keys("<a-c>:claude<cr>");
    assert!(focused(&h) && visible(&h));
    h.keys("<c-w>h:claude curso<cr>");
    assert!(focused(&h) && h.notice().contains("/ferruxe:course"));
    assert_eq!(starts(&mut h), 0);
}

#[test]
fn k17_whoever_goes_on_with_the_files_keeps_the_focus() {
    let mut h = files((160, 45), "");
    h.keys(":claude<cr>s<cr>");
    open(&mut h);
    assert!(focused(&h));
    news(&mut h, News::Ended { id: 1, well: true });
    h.keys(":claude<cr><cr>j");
    open(&mut h);
    assert!(!focused(&h) && visible(&h));
    h.keys("j");
    assert_eq!((typed(&mut h).as_str(), h.cursor().as_str()), ("", "f03"));
}

#[test]
fn k37_ending_well_and_ending_badly() {
    let mut h = sixty((160, 45), "");
    news(&mut h, News::Ended { id: 9, well: true });
    assert!(h.state.window.is_some(), "that was another one");
    news(&mut h, News::Ended { id: 1, well: true });
    assert!(h.state.window.is_none());
    h.keys("j");
    assert_eq!(h.cursor(), "f02");

    let badly = |h: &mut Harness| {
        open(h);
        output(h, b"lo ultimo");
        news(h, News::Ended { id: 1, well: false });
        h.others.clear();
        assert!(h.screen().contains("Claude (terminado)"));
        assert_eq!(row(h, 0), "lo ultimo");
    };
    for key in ["j", "<c-w>", "<a-c>", "<esc>", "<c-z>"] {
        badly(&mut h);
        h.keys(key);
        assert!(h.state.window.is_none(), "{key}");
        assert_eq!((typed(&mut h).as_str(), h.cursor().as_str()), ("", "f02"));
        assert!(!h.state.parser.is_pending());
    }
    // With the files, their keys are theirs.
    open(&mut h);
    h.keys("<c-w>h");
    output(&mut h, b"lo ultimo");
    news(&mut h, News::Ended { id: 1, well: false });
    h.keys("j");
    assert_eq!((visible(&h), h.cursor().as_str()), (true, "f03"));
    h.keys("<a-c>");
    assert!(h.state.window.is_none());
    // Hidden, it waits to be seen.
    open(&mut h);
    h.keys("<a-c>");
    news(&mut h, News::Ended { id: 1, well: false });
    h.keys("<a-c>");
    assert!(focused(&h));
    h.keys("j");
    assert!(h.state.window.is_none());
    // `:claude` begins again.
    badly(&mut h);
    h.keys("j");
    open(&mut h);
    h.keys("<c-w>h");
    news(&mut h, News::Ended { id: 1, well: false });
    h.keys(":claude on<cr>s:claude<cr><cr>");
    assert_eq!(starts(&mut h), 2);
}

#[test]
fn k38_off_takes_the_window_away() {
    let mut h = sixty((160, 45), "");
    h.keys("<c-w>h:claude off<cr>");
    assert!(h.state.window.is_none());
    let stops = h
        .others
        .iter()
        .filter(|e| matches!(e, Effect::Claude(Order::Stop)));
    assert_eq!(stops.count(), 1);
}

// --- What it says -----------------------------------------------------------

/// The lower side of the frame of the window.
fn below(h: &Harness) -> String {
    let area = h.state.layout().window.unwrap().area;
    let line = h.screen();
    let line = line.lines().nth(usize::from(area.y + area.height - 1));
    let cells = line.unwrap().trim_matches('"').chars();
    let cells = cells.skip(area.x.into()).take(area.width.into());
    cells
        .collect::<String>()
        .trim_matches(['╰', '╯', '─', ' '])
        .into()
}

fn top(h: &Harness) -> String {
    let screen = h.screen();
    screen
        .lines()
        .next()
        .unwrap()
        .trim_matches(['"', ' '])
        .into()
}

#[test]
fn k44_the_frame_says_how_to_go() {
    let mut h = sixty((160, 45), "");
    assert_eq!(below(&h), "Ctrl-w h ficheros · Alt-c esconder");
    h.keys("<c-w>h");
    assert_eq!(below(&h), "Ctrl-w l entrar · Alt-c esconder");
    h.keys("M");
    assert_eq!(below(&h), "Ctrl-w b entrar · Alt-c esconder");
    h.keys("<tab>");
    assert_eq!(below(&h), "Ctrl-w l entrar · Alt-c esconder");
    h.keys("<c-w>f<c-w>b");
    let floating = "Alt-c esconder y volver a los ficheros · Ctrl-w f fijar";
    assert_eq!(below(&h), floating);
    news(&mut h, News::Ended { id: 1, well: false });
    assert_eq!(below(&h), "cualquier tecla lo cierra");
}

#[test]
fn k44_the_keys_are_those_of_the_user() {
    let config = "[claude]\ntoggle = \"<f5>\"\n[keys.normal]\n\"<c-w>l\" = \"j\"\n\
                  \"<c-w>b\" = \"<nop>\"\n\"gc\" = \"<c-w>l\"\n";
    let mut h = sixty((160, 45), config);
    assert_eq!(below(&h), "Ctrl-w h ficheros · F5 esconder");
    h.keys("<c-w>h");
    assert_eq!(below(&h), "g c entrar · F5 esconder");
    h.keys("M");
    assert_eq!(below(&h), "F5 esconder", "there is no key for it");
    // The one of before is like any other.
    h.keys("<f5>");
    assert!(top(&h).contains("Claude  F5 mostrar"), "{}", top(&h));
    h.keys("<f5><a-c>");
    assert_eq!(typed(&mut h), "\x1bc");
}

#[test]
fn k44_there_is_always_a_way_to_read() {
    for lang in ["es", "en", "fr", "gl"] {
        let words = |id| {
            Lang::ALL
                .into_iter()
                .find(|l| l.code() == lang)
                .unwrap()
                .catalog()
                .get(id)
        };
        let (hide, show) = (words("window-hide"), words("window-show"));
        for (toggle, key) in [("<a-c>", "Alt-c"), ("<c-f12>", "Ctrl-F12")] {
            let config = format!("[ui]\nlanguage = \"{lang}\"\n[claude]\ntoggle = \"{toggle}\"\n");
            for size in [(40, 10), (60, 20), (90, 30), (160, 45), (300, 100)] {
                let mut h = sixty(size, &config);
                // A notice at the bottom does not cover it.
                h.keys("<c-z>");
                assert!(h.state.notice.is_some());
                let wanted = format!("{key} {hide}");
                assert!(
                    below(&h).contains(&wanted),
                    "{lang} {size:?}: {}",
                    below(&h)
                );
                h.keys(toggle);
                assert!(
                    top(&h).contains(&format!("Claude  {key} {show}")),
                    "{}",
                    top(&h)
                );
                h.keys("tttttt");
                assert!(top(&h).contains(&format!("Claude  {key}")), "{}", top(&h));
                let mut waits = h;
                works(&mut waits, 15);
                waits.advance(Duration::from_secs(3));
                let what = words("window-waiting");
                let line = top(&waits);
                assert!(
                    line.contains(&format!("{what}  {key}")),
                    "{lang} {size:?}: {line}"
                );
                assert!(line.contains('['), "where one is: {line}");
            }
        }
    }
}

/// Writes every 100 ms, so many times.
fn works(h: &mut Harness, times: usize) {
    for _ in 0..times {
        output(h, b"x");
        h.advance(Duration::from_millis(100));
    }
}

#[test]
fn k39_hidden_it_goes_on_and_it_is_told() {
    let mut h = sixty((160, 45), "");
    h.keys("<a-c>");
    assert!(top(&h).contains("Claude  Alt-c mostrar"), "{}", top(&h));
    assert_eq!(h.state.deadline(), None);
    works(&mut h, 11);
    assert!(top(&h).contains("Claude  Alt-c mostrar"), "{}", top(&h));
    works(&mut h, 1);
    assert!(top(&h).contains("Claude trabaja  Alt-c mostrar"));
    // The last one was 100 ms ago.
    let at = h.state.deadline().unwrap();
    h.advance(Duration::from_millis(1899));
    assert!(top(&h).contains("Claude trabaja"));
    h.advance(Duration::from_millis(1));
    assert_eq!(h.now, at);
    assert!(top(&h).contains("● Claude te espera  Alt-c mostrar"));
    let line = |h: &Harness| {
        let terminal = h.terminal(Depth::None);
        let cells = terminal.backend().buffer().content()[..160].to_vec();
        cells.into_iter().find(|c| c.symbol() == "●")
    };
    assert!(line(&h).unwrap().modifier.contains(Modifier::REVERSED));
    // A little thing does not take it away.
    output(&mut h, b"x");
    h.advance(Duration::from_secs(9));
    assert!(top(&h).contains("● Claude te espera"));
    let status = h.screen().lines().nth(43).unwrap().to_string();
    assert!(!status.contains("Claude"), "{status}");
    h.keys("<a-c>");
    assert!(!top(&h).contains("Claude") && row(&h, 0).starts_with("xxxxxxxxxxxxx"));
    h.keys("<a-c>");
    assert!(top(&h).contains("Claude  Alt-c mostrar"));
}

#[test]
fn k39_what_was_seen_or_typed_is_not_news() {
    // It ended in front of the user.
    let mut h = sixty((160, 45), "");
    works(&mut h, 20);
    h.advance(Duration::from_secs(3));
    h.keys("<a-c>");
    assert!(top(&h).contains("Claude  Alt-c"));
    // Somebody writes for a while, and it comes back.
    h.keys("<a-c>");
    for _ in 0..30 {
        h.keys("x");
        output(&mut h, b"x");
        h.advance(Duration::from_millis(100));
    }
    h.keys("<a-c>");
    h.advance(Duration::from_secs(3));
    assert!(top(&h).contains("Claude  Alt-c"), "{}", top(&h));
    // It goes on with something that it was asked before hiding it.
    h.keys("<a-c><cr>");
    works(&mut h, 8);
    h.keys("<a-c>");
    works(&mut h, 8);
    assert!(top(&h).contains("Claude trabaja"));
    // An error is told too.
    news(&mut h, News::Ended { id: 1, well: false });
    assert!(top(&h).contains("● Claude te espera"));
}

#[test]
fn k29_the_toggle_can_be_another_key() {
    let said = |text: &Text| Lang::Es.catalog().text(text);
    let read = |text: &str| parse(text, Path::new("c.toml"), Path::new("/h"));
    for key in ["<f5>", "<s-f1>", "<a-x>", "<c-t>", "<c-a-w>", "<c-space>"] {
        let (config, wrong) = read(&format!("[claude]\ntoggle = \"{key}\"\n"));
        assert!(wrong.is_empty(), "{key}: {wrong:?}");
        assert_eq!(config.claude_toggle.to_string(), key);
    }
    for key in [
        "", "x", "<tab>", "<esc>", "<cr>", "<up>", "<s-tab>", "gc", "<a-c>x", "<c-c>", "<c-d>",
        "<c-h>", "<c-i>", "<c-j>", "<c-m>", "<c-w>", "<c-z>", "<c-[>", "<nada>",
    ] {
        let (config, wrong) = read(&format!("[claude]\ntoggle = \"{key}\"\n"));
        assert_eq!(wrong.len(), 1, "{key}");
        assert!(said(&wrong[0].message).starts_with("toggle tiene que ser"));
        assert_eq!(config.claude_toggle.to_string(), "<a-c>");
    }
    // Wherever it is written, the binding with the same key is told.
    let keys = "[keys.normal]\n\"<f5>x\" = \"j\"\n\"<a-c>\" = \"k\"\n";
    let toggle = "[claude]\ntoggle = \"<f5>\"\n";
    for text in [format!("{keys}{toggle}"), format!("{toggle}{keys}")] {
        let (_, wrong) = read(&text);
        assert_eq!(wrong.len(), 1, "{wrong:?}");
        assert!(said(&wrong[0].message).starts_with("<f5>x no se usará"));
    }
    assert_eq!(read(keys).1.len(), 1);
    let mut h = files((160, 45), "[keys.normal]\n\"<a-c>\" = \"j\"\n");
    h.keys("<a-c>");
    assert_eq!(h.cursor(), "f01", "it wins");
}

// --- What goes out of it ----------------------------------------------------

fn copied(h: &mut Harness) -> Vec<Vec<u8>> {
    let mut texts = Vec::new();
    h.others.retain(|effect| match effect {
        Effect::Clipboard(text) => {
            texts.push(text.clone());
            false
        }
        _ => true,
    });
    texts
}

#[test]
fn k36_the_clipboard() {
    let mut h = sixty((160, 45), "");
    output(&mut h, b"\x1b]52;c;aG9sYSDx\x07");
    assert_eq!(copied(&mut h), [b"hola \xf1"]);
    // Cut anywhere, with the other end, and with what fills it.
    output(&mut h, b"\x1b]52;c;aG9");
    output(&mut h, b"sYQ==\x1b\\");
    assert_eq!(copied(&mut h), [b"hola"]);
    let wrong = ["?", "", "a", "aG9s YQ==", "aG9\u{f1}", "===="];
    for text in wrong {
        output(&mut h, format!("\x1b]52;c;{text}\x07").as_bytes());
        assert!(copied(&mut h).is_empty(), "{text}");
    }
    assert_eq!(typed(&mut h), "", "nobody answers what is in it");
    assert_eq!(row(&h, 0), "");
    // A mebibyte, and one byte more.
    for (count, fits) in [(1024 * 1024, true), (1024 * 1024 + 1, false)] {
        let mut text = "eHh4".repeat(count / 3);
        text.push_str(["", "eA==", "eHg="][count % 3]);
        output(&mut h, format!("\x1b]52;c;{text}\x07").as_bytes());
        let copied = copied(&mut h);
        assert_eq!(copied.len(), usize::from(fits), "{count}");
        assert!(copied.iter().all(|text| *text == vec![b'x'; count]));
    }
    for keys in ["<c-w>h", "<a-c>"] {
        h.keys(keys);
        output(&mut h, b"\x1b]52;c;aG9sYQ==\x07");
        assert!(copied(&mut h).is_empty(), "{keys}");
    }
}

#[test]
fn k42_no_picture_shows_through_the_window() {
    let config = "[claude]\nwindow = \"float\"\n";
    let mut h = Harness::new((160, 45), config, |home| {
        fs::create_dir(home.join("d")).unwrap();
        let picture = image::RgbImage::from_fn(80, 40, |x, _| image::Rgb([x as u8, 0, 0]));
        picture.save(home.join("d/foto.png")).unwrap();
        home.join("d")
    });
    let env = |name: &str| (name == "TERM").then(|| "xterm-kitty".to_string());
    let picker = preview::picker(Images::Auto, env, (10, 20));
    let shown = h.state.preview.clone().unwrap();
    let request = preview::Request {
        path: shown.path,
        entry: shown.entry,
        width: 40,
        height: 10,
        show_hidden: false,
        viewers: Arc::from([]),
        archives: true,
    };
    let picture = preview::compute_with(&request, &mut None, picker.as_ref(), &|| false);
    let effects = h.state.message(Message::Previewed(picture.unwrap()));
    h.carry_out(effects);
    let sends = |h: &Harness| {
        let terminal = h.terminal(Depth::True);
        let cells = terminal.backend().buffer().content().to_vec();
        // It is sent once, and then only its place is marked.
        let is_picture = |s: &str| s.contains("\x1b_G") || s.contains('\u{10eeee}');
        cells.iter().any(|cell| is_picture(cell.symbol()))
    };
    assert!(sends(&h));
    open(&mut h);
    assert!(!sends(&h));
    h.keys("<a-c>");
    assert!(sends(&h));
    // Fixed, it does not cover it.
    h.keys("<a-c><c-w>f");
    assert!(!floats(&h) && !h.state.is_covered());
}

#[test]
fn k17_the_multiplexer_of_before_is_no_longer_needed() {
    let text = "[claude]\nmultiplexer = \"tmux\"\nwindow = \"float\"\nmodel = \"haiku\"\n";
    let (config, wrong) = parse(text, Path::new("c.toml"), Path::new("/h"));
    assert_eq!((wrong.len(), wrong[0].line), (1, Some(2)));
    let said = Lang::Es.catalog().text(&wrong[0].message);
    assert!(said.starts_with("multiplexer ya no hace falta"), "{said}");
    // The rest is worth what it says.
    assert_eq!(config.claude_window, Place::Float);
    assert_eq!(config.claude_model.as_deref(), Some("haiku"));
}
