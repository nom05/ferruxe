mod common;

use common::{Harness, write};
use std::time::Duration;

use ferruxe::core::{Message, Mode};
use ferruxe::i18n::Text;
use ferruxe::ops::{Conflict, Event, JobState, JobView, Progress, Stat};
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

fn job(id: u64, title: Text, state: JobState) -> JobView {
    JobView {
        id,
        title,
        state,
        progress: Progress {
            files: 2,
            bytes: 6_200_000_000,
            total_files: 4,
            total_bytes: 14_800_000_000,
            counted: true,
        },
        speed: 412_000_000,
        left: Some(Duration::from_secs(21)),
        conflicts: Vec::new(),
        errors: Vec::new(),
        failed: 0,
    }
}

fn show_jobs(h: &mut Harness, jobs: Vec<JobView>) {
    let effects = h.state.message(Message::Job(Event::Jobs(jobs)));
    h.carry_out(effects);
}

#[test]
fn screen_operations() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        let mut failed = job(
            4,
            Text::new("job-copy")
                .with("n", 1000_usize)
                .with("place", "~/x"),
            JobState::Failed,
        );
        failed.failed = 2;
        failed.errors = vec![
            (h.home.join("secreto"), "permiso denegado".into()),
            (h.home.join("malo\u{1b}[31m"), "permiso denegado".into()),
        ];
        let mut counting = job(
            2,
            Text::new("job-move")
                .with("n", 1_usize)
                .with("place", "/mnt/x"),
            JobState::Running,
        );
        counting.progress.counted = false;
        counting.left = None;
        let jobs = vec![
            job(
                1,
                Text::new("job-copy")
                    .with("n", 4_usize)
                    .with("place", "/run/media/nom05/backup"),
                JobState::Running,
            ),
            counting,
            job(
                3,
                Text::new("job-move")
                    .with("n", 2_usize)
                    .with("place", "~/Documentos"),
                JobState::Queued,
            ),
            failed,
        ];
        show_jobs(&mut h, jobs);
        h.keys("M<c-w>jj");
        insta::assert_snapshot!(format!("operations_{width}x{height}"), h.screen());
        h.keys("jj<cr>");
        insta::assert_snapshot!(format!("errors_{width}x{height}"), h.screen());
        h.keys("<esc><esc>");
        assert!(matches!(h.state.mode, Mode::Normal));
        show_jobs(&mut h, Vec::new());
        assert!(h.state.layout().jobs.is_none());
    }
}

#[test]
fn screen_conflict() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        let from = h.home.join("proyectos/ferruxe/Cargo.toml");
        let to = h.home.join("proyectos/ferruxe/Cargo.lock");
        let mut waiting = job(
            1,
            Text::new("job-copy")
                .with("n", 1_usize)
                .with("place", "~/x"),
            JobState::Waiting,
        );
        waiting.conflicts = vec![Conflict {
            id: 1,
            source: Stat::of(&from).unwrap(),
            target: Stat::of(&to).unwrap(),
            from,
            origin: None,
            to,
        }];
        show_jobs(&mut h, vec![waiting]);
        h.keys("<c-w>j<cr>");
        insta::assert_snapshot!(format!("conflict_{width}x{height}"), h.screen());
    }
}

#[test]
fn screen_rename_and_question() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        h.keys("ffcW<left><left>X");
        insta::assert_snapshot!(format!("rename_{width}x{height}"), h.screen());
        h.keys("<esc>DD");
        insta::assert_snapshot!(format!("question_{width}x{height}"), h.screen());
    }
}

#[test]
fn screen_command_line() {
    let config = "[commands]\nsuma = \"!sha256sum %f %m\"\n";
    for (width, height) in [(90, 30), (60, 20)] {
        let mut h = project((width, height), config);
        h.keys(":s<tab>");
        insta::assert_snapshot!(format!("completion_{width}x{height}"), h.screen());
        h.keys("<esc>:marks<cr>");
        h.keys("<esc>ma:marks<cr>");
        insta::assert_snapshot!(format!("list_{width}x{height}"), h.screen());
        h.state.trash_dir = h.home.join(".local/share/Trash");
        h.keys("<esc>:trash<space>empty<cr>");
        insta::assert_snapshot!(format!("empty_trash_{width}x{height}"), h.screen());
    }
}

/// The project, with a list of files of several of its directories.
fn list_of_files(size: (u16, u16), view: &str) -> Harness {
    let mut h = project(size, "");
    let root = h.home.join("proyectos/ferruxe");
    let files = [
        "src/ui/mod.rs",
        "docs/v10.md",
        "vendor/una/carpeta/que/esta/muy/lejos/de/su/origen/Cargo.toml",
        "vendor/otra/foto-de-la-herrumbre-en-el-puerto-de-vigo-2024.jpeg",
        "docs",
        "docs/日本語/ファイル.txt",
        ".config/oculto.toml",
        "Cargo.lock",
    ];
    for file in files.iter().filter(|f| !root.join(f).exists()) {
        write(&root.join(file), "x");
    }
    h.keys(view);
    let effects = h.state.message(Message::Output {
        title: "!git ls-files".into(),
        dir: root,
        output: ferruxe::input::macros::Output::Files,
        lines: files.iter().map(|f| f.as_bytes().to_vec()).collect(),
        cut: false,
    });
    h.carry_out(effects);
    h
}

#[test]
fn v23_the_name_is_seen_even_if_its_directory_is_cut() {
    for (width, height) in SIZES {
        for (name, view) in [("miller", "fs"), ("dual", "fsM<tab>:cd<space>src<cr><tab>")] {
            let mut h = list_of_files((width, height), view);
            h.keys("jjt");
            let screen = h.screen();
            for file in [
                "mod.rs",
                "v10.md",
                "Cargo.toml",
                "oculto.toml",
                "Cargo.lock",
            ] {
                assert!(screen.contains(file), "{file} {width}x{height}: {screen}");
            }
            insta::assert_snapshot!(format!("files_{name}_{width}x{height}"), screen);
        }
    }
}

#[test]
fn v23_what_is_different_has_a_sign() {
    for (width, height) in SIZES {
        let mut h = project((width, height), "");
        for (file, text) in [("src/main.rs", "fn main() {}\n"), ("Cargo.toml", "otro")] {
            write(&h.home.join("proyectos/copia").join(file), text);
        }
        h.keys("M<tab>:cd<space>~/proyectos/copia<cr><tab>:compare<cr>");
        insta::assert_snapshot!(format!("files_compare_{width}x{height}"), h.screen());
    }
}

#[test]
fn v23_renaming_and_sorting_a_list() {
    let mut h = list_of_files((60, 20), "");
    h.keys("jjcw");
    insta::assert_snapshot!("files_rename_60x20", h.screen());
    h.keys("<esc>S");
    insta::assert_snapshot!("files_sort_60x20", h.screen());
}

/// The pictures of the README, drawn by the program itself:
/// `cargo test --test screens -- --ignored`.
#[test]
#[ignore = "writes docs/images"]
fn pictures_of_the_readme() {
    for lang in ferruxe::i18n::Lang::ALL {
        let config = format!("[ui]\nicons = \"none\"\nlanguage = \"{}\"\n", lang.code());
        let mut h = Harness::new((104, 24), &config, |home| {
            let root = home.join("ferruxe");
            for dir in ["docs", "music", "photos"] {
                std::fs::create_dir_all(home.join(dir)).unwrap();
            }
            write(&root.join("src/main.rs"), "fn main() {}\n");
            write(&root.join("locales/en.ftl"), "");
            write(&root.join("themes/papercolor-dark.toml"), "");
            write(&root.join("Cargo.lock"), &"#".repeat(62_000));
            write(&root.join("Cargo.toml"), include_str!("../Cargo.toml"));
            write(&root.join("LICENSE"), include_str!("../LICENSE"));
            write(&root.join("README.md"), &"#".repeat(4200));
            write(&root.join("release.tar.zst"), &"#".repeat(910_000));
            write(&root.join("screenshot.png"), &"#".repeat(48_000));
            root
        });
        h.keys("fC;2yy");
        let file = format!("docs/images/miller-{}.svg", lang.code());
        std::fs::create_dir_all("docs/images").unwrap();
        std::fs::write(file, picture(h.terminal(Depth::True).backend().buffer())).unwrap();
    }
}

fn picture(buffer: &ratatui::buffer::Buffer) -> String {
    use std::fmt::Write;
    const CELL: (f32, f32) = (8.4, 16.0);
    let hex = |color: Color, default: &str| match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => default.to_string(),
    };
    let (width, height) = (buffer.area.width, buffer.area.height);
    let (w, h) = (f32::from(width) * CELL.0, f32::from(height) * CELL.1);
    let mut back = String::new();
    let mut front = String::new();
    for y in 0..height {
        let mut x = 0;
        while x < width {
            let style = |x: u16| {
                let cell = &buffer[(x, y)];
                (cell.fg, cell.bg, cell.modifier)
            };
            let from = x;
            let mut text = String::new();
            while x < width && style(x) == style(from) {
                text.push_str(buffer[(x, y)].symbol());
                x += 1;
            }
            let (fg, bg, modifier) = style(from);
            let (left, top) = (f32::from(from) * CELL.0, f32::from(y) * CELL.1);
            let long = f32::from(x - from) * CELL.0;
            let bg = hex(bg, "#1c1c1c");
            writeln!(back, "<rect x=\"{left:.1}\" y=\"{top:.1}\" width=\"{long:.1}\" height=\"{}\" fill=\"{bg}\"/>", CELL.1).unwrap();
            let fg = hex(fg, "#d0d0d0");
            let bold = match modifier.contains(Modifier::BOLD) {
                true => " font-weight=\"bold\"",
                false => "",
            };
            // Each word in its place: browsers join the spaces.
            let base = top + 12.5;
            let mut column = 0;
            for word in text.split(' ') {
                let cells = word.chars().count();
                if cells > 0 {
                    let left = left + column as f32 * CELL.0;
                    let long = cells as f32 * CELL.0;
                    let word = word.replace('&', "&amp;").replace('<', "&lt;");
                    writeln!(front, "<text x=\"{left:.1}\" y=\"{base:.1}\" textLength=\"{long:.1}\" fill=\"{fg}\"{bold}>{word}</text>").unwrap();
                }
                column += cells + 1;
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.1} {h:.1}\" width=\"{w:.0}\" font-family=\"ui-monospace, 'DejaVu Sans Mono', monospace\" font-size=\"14\" shape-rendering=\"crispEdges\">\n{back}{front}</svg>\n"
    )
}
