mod common;

use common::{Harness, write};
use std::time::Duration;

use ferruxe::core::{Message, Mode};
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

fn job(id: u64, title: &str, state: JobState) -> JobView {
    JobView {
        id,
        title: title.into(),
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
        let mut failed = job(4, "Copiar 1000 ficheros a ~/x", JobState::Failed);
        failed.failed = 2;
        failed.errors = vec![
            (h.home.join("secreto"), "permiso denegado".into()),
            (h.home.join("malo\u{1b}[31m"), "permiso denegado".into()),
        ];
        let mut counting = job(2, "Mover 1 fichero a /mnt/x", JobState::Running);
        counting.progress.counted = false;
        counting.left = None;
        let jobs = vec![
            job(
                1,
                "Copiar 4 ficheros a /run/media/nom05/backup",
                JobState::Running,
            ),
            counting,
            job(3, "Mover 2 ficheros a ~/Documentos", JobState::Queued),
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
        let mut waiting = job(1, "Copiar 1 fichero a ~/x", JobState::Waiting);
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
