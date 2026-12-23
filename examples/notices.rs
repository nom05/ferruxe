//! Writes the licenses of everything that goes in a binary of ferruxe, to be
//! handed out with it: `cargo run --example notices > THIRD-PARTY.txt`.
//!
//! `--target` picks the platform; without it, the one of this machine.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const MIT: &str = "\
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
";

type Res<T> = Result<T, Box<dyn Error>>;

fn output(program: &str, args: &[&str]) -> Res<String> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn list<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value[key].as_array().into_iter().flatten()
}

/// The files with licenses and notices that a crate brings.
fn legal_files(dir: &Path) -> Res<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.to_uppercase();
        let starts = ["LICEN", "UNLICEN", "COPYING", "COPYRIGHT", "NOTICE"];
        if !starts.iter().any(|s| name.starts_with(s)) {
            continue;
        }
        if path.is_dir() {
            for inner in fs::read_dir(&path)? {
                found.push(inner?.path());
            }
        } else {
            found.push(path);
        }
    }
    found.retain(|p| p.is_file());
    found.sort();
    Ok(found)
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let target = match args.as_slice() {
        [] => output("rustc", &["--print", "host-tuple"])?
            .trim()
            .to_string(),
        [flag, target] if flag == "--target" => target.clone(),
        _ => return Err("usage: notices [--target TARGET]".into()),
    };
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let metadata = output(
        &cargo,
        &[
            "metadata",
            "--format-version=1",
            "--locked",
            "--filter-platform",
            &target,
        ],
    )?;
    let metadata: Value = serde_json::from_str(&metadata)?;
    let resolve = &metadata["resolve"];
    let nodes: BTreeMap<&str, &Value> =
        list(resolve, "nodes").map(|n| (text(n, "id"), n)).collect();

    // What the program links with: neither tests nor build scripts.
    let root = text(resolve, "root");
    let mut inside = BTreeSet::new();
    let mut pending = vec![root];
    while let Some(id) = pending.pop() {
        if !inside.insert(id) {
            continue;
        }
        let deps = list(nodes[id], "deps");
        let normal = deps.filter(|d| list(d, "dep_kinds").any(|k| k["kind"].is_null()));
        pending.extend(normal.map(|d| text(d, "pkg")));
    }
    inside.remove(root);

    let mut out = String::from(
        "Third-party notices\n\n\
         The binaries of ferruxe include the software below. The source of each\n\
         crate, unmodified, is at the address that goes with it. Where a license\n\
         offers a choice (OR), ferruxe takes the permissive one, never the GPL.\n",
    );
    let mut packages: Vec<&Value> = list(&metadata, "packages")
        .filter(|p| inside.contains(text(p, "id")))
        .collect();
    packages.sort_by_key(|p| (text(p, "name"), text(p, "version")));
    for package in packages {
        let (name, version) = (text(package, "name"), text(package, "version"));
        let license = text(package, "license");
        out += &format!(
            "\n=== {name} {version}\n\nLicense: {license}\n\
             Source: https://crates.io/crates/{name}/{version}\n"
        );
        let manifest = Path::new(text(package, "manifest_path"));
        let files = legal_files(manifest.parent().ok_or("no directory")?)?;
        for file in &files {
            let bytes = fs::read(file)?;
            out += &format!("\n{}\n", String::from_utf8_lossy(&bytes).trim());
        }
        if files.is_empty() {
            // It declares its license but does not bring the text.
            if !license.split([' ', '/']).any(|l| l == "MIT") {
                return Err(format!("{name}: no text for {license}").into());
            }
            let authors: Vec<_> = list(package, "authors").filter_map(Value::as_str).collect();
            let authors = match authors.as_slice() {
                [] => format!("the authors of {name}"),
                some => some.join(", "),
            };
            out += &format!("\nMIT License\n\nCopyright (c) {authors}\n\n{MIT}");
        }
    }

    let looks = two_face::acknowledgement::listing();
    for one in looks.for_syntaxes().iter().chain(looks.for_themes()) {
        out += &format!(
            "\n=== Syntax or theme: {}\n\n\
             Included through two-face, which takes it from bat. License:\n\n{}\n",
            one.rel_path.display(),
            one.text.trim()
        );
    }
    out += &format!(
        "\n=== musl\n\nOnly in the static binaries. Source: https://musl.libc.org\n\n\
         Copyright (c) 2005-2020 Rich Felker, et al.\n\n{MIT}"
    );
    std::io::stdout().write_all(out.as_bytes())?;
    Ok(())
}
