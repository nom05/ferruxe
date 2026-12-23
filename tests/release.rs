//! What is needed to hand ferruxe out: that every place agrees on the version
//! and that the binaries carry the notices of what is inside them.

use std::collections::BTreeSet;
use std::fs;
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn cargo(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO"))
        .args(args)
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {errors}");
    String::from_utf8(out.stdout).unwrap()
}

/// The value of `name=value` at the start of a line.
fn variable<'a>(text: &'a str, name: &str) -> &'a str {
    let mut lines = text.lines();
    lines
        .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn p01_every_place_says_the_same_version() {
    let package = fs::read_to_string("packaging/aur/PKGBUILD").unwrap();
    assert_eq!(variable(&package, "pkgver"), VERSION);
    assert_eq!(variable(&package, "arch"), "('x86_64' 'aarch64')");

    let manifest = fs::read_to_string("Cargo.toml").unwrap();
    let manifest: toml::Table = manifest.parse().unwrap();
    let rust = manifest["package"]["rust-version"].as_str().unwrap();
    let workflow = fs::read_to_string(".github/workflows/release.yml").unwrap();
    assert!(
        workflow.contains(&format!("RUSTUP_TOOLCHAIN: {rust}.")),
        "the release is not built with Rust {rust}"
    );
    for file in ["README.md", "docs/manual/es/install.md"] {
        assert!(fs::read_to_string(file).unwrap().contains(rust), "{file}");
    }
}

#[test]
fn p02_the_notices_name_every_dependency() {
    let notices = cargo(&[
        "run",
        "--quiet",
        "--offline",
        "--locked",
        "--example",
        "notices",
    ]);
    let tree = cargo(&[
        "tree",
        "--offline",
        "--locked",
        "-e",
        "normal",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ]);
    let crates: BTreeSet<String> = tree
        .lines()
        .filter(|l| !l.starts_with("ferruxe "))
        .map(|l| {
            let mut words = l.split_whitespace();
            let (name, version) = (words.next().unwrap(), words.next().unwrap());
            format!("{name} {}", version.trim_start_matches('v'))
        })
        .collect();
    assert!(crates.len() > 100, "{}", crates.len());
    let titles: BTreeSet<&str> = notices
        .lines()
        .filter_map(|l| l.strip_prefix("=== "))
        .collect();
    let missing: Vec<_> = crates
        .iter()
        .filter(|c| !titles.contains(c.as_str()))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    // A title with nothing under it is not a notice.
    for part in notices.split("\n=== ").skip(1) {
        assert!(part.len() > 300, "{part}");
    }
    let syntaxes = two_face::acknowledgement::listing();
    for one in syntaxes.for_syntaxes().iter().chain(syntaxes.for_themes()) {
        assert!(notices.contains(one.text.trim()), "{:?}", one.rel_path);
    }
    assert!(notices.contains("Rich Felker"), "musl goes in the binaries");
}
