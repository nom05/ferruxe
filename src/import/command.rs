//! `ferruxe import-vifmrc`: reads the file, shows the result and, if asked,
//! writes it. A configuration is never replaced without a yes.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use super::translate;
use crate::cli::Import;
use crate::config::Paths;
use crate::i18n::{Catalog, Text};
use crate::open;
use crate::ops::explain;

fn vifmrc(home: &Path) -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let modern = config.join("vifm/vifmrc");
    let old = home.join(".vifm/vifmrc");
    if !modern.exists() && old.exists() {
        old
    } else {
        modern
    }
}

fn confirmed(path: &Path, catalog: &Catalog) -> bool {
    let yes = catalog.key("confirm-yes").unwrap_or('y');
    let question = about("import-overwrite", path).with("key", yes);
    eprint!("{} ", catalog.text(&question));
    let _ = io::stderr().flush();
    let mut answer = String::new();
    // No answer is a no.
    if io::stdin().lock().read_line(&mut answer).is_err() {
        return false;
    }
    let answer = answer.trim().to_lowercase();
    answer == yes.to_string() || answer == "y" || answer == catalog.get("import-yes")
}

/// Whole or not at all, and never through a link into something else.
fn write_new(path: &Path, content: &str) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = target.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut temporary = target.clone().into_os_string();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);
    let mut file = fs::File::create_new(&temporary)?;
    let written = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, &target));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

fn about(id: &'static str, path: &Path) -> Text {
    Text::new(id).with("path", path.to_string_lossy())
}

pub fn run(options: &Import, catalog: &Catalog) -> Result<(), Text> {
    let paths = Paths::from_env(options.config.clone());
    let source = options
        .source
        .clone()
        .unwrap_or_else(|| vifmrc(&paths.home));
    let text =
        fs::read(&source).map_err(|e| about("error-at", &source).with("why", explain(&e)))?;
    let search = open::search_path();
    let import = translate(
        &String::from_utf8_lossy(&text),
        &|name| std::env::var(name).ok(),
        &|program| open::program_exists(program, &search),
    );
    eprint!("{}", import.report(catalog));
    let toml = format!("# {}\n{}", catalog.get("import-header"), import.toml);
    if !options.write {
        print!("{toml}");
        eprintln!("\n{}", catalog.text(&about("import-dry", &paths.config)));
        return Ok(());
    }
    if paths.config.exists() && !confirmed(&paths.config, catalog) {
        eprintln!(
            "{}",
            catalog.text(&about("import-untouched", &paths.config))
        );
        return Ok(());
    }
    write_new(&paths.config, &toml)
        .map_err(|e| about("error-at", &paths.config).with("why", explain(&e)))?;
    eprintln!("{}", catalog.text(&about("import-written", &paths.config)));
    Ok(())
}
