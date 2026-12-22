mod common;

use common::{Harness, write};
use ferruxe::ui::Depth;
use ratatui::style::{Color, Modifier};

const SIZES: [(u16, u16); 3] = [(160, 45), (90, 30), (60, 20)];

fn project(size: (u16, u16), config: &str) -> Harness {
    Harness::new(size, config, |home| {
        for dir in ["dotfiles", "notas", "scripts"] {
            std::fs::create_dir_all(home.join("proyectos").join(dir)).unwrap();
        }
        let root = home.join("proyectos/ferruxe");
        write(&root.join("src/main.rs"), "fn main() {}\n");
        write(&root.join("src/ui/mod.rs"), "");
        write(&root.join("docs/v10.md"), "");
        write(&root.join("docs/v2.md"), "");
        write(
            &root.join("Cargo.toml"),
            "[package]\nname = \"ferruxe\"\nedition = \"2024\"\n",
        );
        write(&root.join("Cargo.lock"), &"#".repeat(62_000));
        write(
            &root.join("foto-de-la-herrumbre-en-el-puerto-de-vigo.jpeg"),
            "x",
        );
        write(&root.join("copia.tar.zst"), "x");
        write(&root.join("日本語のファイル.txt"), "x");
        write(&root.join("malo\u{1b}[31m\nnombre"), "x");
        std::os::unix::fs::symlink("src", root.join("enlace")).unwrap();
        std::os::unix::fs::symlink("nada", root.join("roto")).unwrap();
        root
    })
}

#[test]
fn screen_miller() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        h.keys("fC;");
        insta::assert_snapshot!(format!("miller_{width}x{height}"), h.screen());
    }
}

#[test]
fn screen_dual() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        h.keys("Mj,oj<tab>Vj");
        insta::assert_snapshot!(format!("dual_{width}x{height}"), h.screen());
    }
}

#[test]
fn screen_hints() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        h.keys("2y");
        h.state.show_hints = true;
        insta::assert_snapshot!(format!("hints_{width}x{height}"), h.screen());
    }
}

#[test]
fn screen_menu_filter_and_tabs() {
    let mut h = project((90, 30), "[ui]\nicons = \"ascii\"\nnumber = \"absolute\"\n");
    h.keys("TlT2hS");
    insta::assert_snapshot!("menu_90x30", h.screen());
    h.keys("<esc>lj=xr<left><bs>a");
    insta::assert_snapshot!("filter_90x30", h.screen());
}

#[test]
fn screen_configuration_error() {
    let h = project((60, 20), "[ui]\nnumber = 3\n");
    assert!(h.notice().starts_with("config.toml:2:"), "{}", h.notice());
}

#[test]
fn small_terminals_get_a_notice() {
    let h = project((39, 9), "");
    assert!(h.screen().contains("Terminal pequeña"));
}

#[test]
fn names_never_reach_the_screen_with_control_characters() {
    let h = project((160, 45), "");
    let screen = h.screen();
    assert!(screen.contains("malo␛[31m␊nombre"));
    assert!(!screen.contains('\u{1b}'));
}

#[test]
fn colors_follow_the_terminal() {
    let mut h = project((160, 45), "");
    h.keys("gg");
    // First row of the list: past the parent, the frame, the cursor, the
    // number and the icon.
    let list = h.state.layout().panes[0].1;
    let at = |h: &Harness, depth, row: u16| {
        let terminal = h.terminal(depth);
        let cell = terminal.backend().buffer()[(list.x + 9, list.y + 1 + row)].clone();
        (cell.fg, cell.bg, cell.modifier)
    };
    assert_eq!(
        at(&h, Depth::True, 0),
        (
            Color::Rgb(255, 255, 255),
            Color::Rgb(0, 0x5f, 0x87),
            Modifier::empty()
        )
    );
    assert_eq!(
        at(&h, Depth::Ansi256, 2),
        (Color::Indexed(74), Color::Indexed(234), Modifier::empty())
    );
    assert_eq!(
        at(&h, Depth::None, 0),
        (Color::Reset, Color::Reset, Modifier::REVERSED)
    );
}
