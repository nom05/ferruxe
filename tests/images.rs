//! Images in the preview.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ferruxe::config::Images;
use ferruxe::fs::{Sort, list};
use ferruxe::preview::{self, Body, Protocol};

fn viewed(dir: &Path, name: &str, picker: Option<&preview::Picker>) -> Body {
    let entry = list(dir, Sort::default())
        .unwrap()
        .entries
        .into_iter()
        .find(|e| e.name == name)
        .unwrap();
    let request = preview::Request {
        path: dir.join(name),
        entry,
        width: 40,
        height: 10,
        show_hidden: false,
        viewers: Arc::from([]),
        archives: true,
    };
    preview::compute_with(&request, &mut None, picker, &|| false)
        .unwrap()
        .body
}

#[test]
fn an_image_fits_the_preview() {
    let tmp = tempfile::tempdir().unwrap();
    image::RgbImage::from_fn(800, 200, |x, _| image::Rgb([(x % 256) as u8, 0, 0]))
        .save(tmp.path().join("ancha.png"))
        .unwrap();
    let picker = preview::picker(Images::Blocks, |_| None, (10, 20));
    let Body::Image(image) = viewed(tmp.path(), "ancha.png", picker.as_ref()) else {
        panic!("not an image");
    };
    // 40 columns of 10 pixels hold 400 by 100: five rows of 20.
    assert_eq!(image.size(), (40, 5));
    // Without a way to draw it, it is described.
    assert_eq!(
        viewed(tmp.path(), "ancha.png", None),
        Body::Card("kind-image")
    );
}

#[test]
fn a_broken_image_is_only_described() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("rota.png"), b"\x89PNG\r\n\x1a\n\0\0\0\0").unwrap();
    let picker = preview::picker(Images::Blocks, |_| None, (10, 20));
    let body = viewed(tmp.path(), "rota.png", picker.as_ref());
    assert_eq!(body, Body::Card("kind-image"));
}

#[test]
fn the_protocol_depends_on_the_terminal() {
    let of = |choice: Images, variables: &[(&str, &str)]| {
        let env = |name: &str| {
            let found = variables.iter().find(|(n, _)| *n == name);
            found.map(|(_, v)| v.to_string())
        };
        preview::picker(choice, env, (10, 20)).map(|p| p.protocol_type())
    };
    let auto = |variables: &[(&str, &str)]| of(Images::Auto, variables).unwrap();
    assert_eq!(auto(&[("TERM", "xterm-ghostty")]), Protocol::Kitty);
    assert_eq!(auto(&[("KITTY_WINDOW_ID", "1")]), Protocol::Kitty);
    assert_eq!(auto(&[("TERM_PROGRAM", "iTerm.app")]), Protocol::Iterm2);
    assert_eq!(auto(&[("TERM_PROGRAM", "WezTerm")]), Protocol::Iterm2);
    assert_eq!(auto(&[("TERM", "foot")]), Protocol::Sixel);
    assert_eq!(auto(&[("TERM", "xterm-256color")]), Protocol::Halfblocks);
    // A multiplexer keeps the pictures from reaching the terminal.
    let inside = [("TMUX", "/tmp/x"), ("KITTY_WINDOW_ID", "1")];
    assert_eq!(auto(&inside), Protocol::Halfblocks);
    assert_eq!(of(Images::Sixel, &inside), Some(Protocol::Sixel));
    assert_eq!(of(Images::None, &[]), None);
}
