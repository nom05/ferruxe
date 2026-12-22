//! `ferruxe import-vifmrc`: reads the file, shows the result and, if asked,
//! writes it. A configuration is never replaced without a yes.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use super::translate;
use crate::cli::Import;
use crate::config::Paths;
use crate::open;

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

fn confirmed(path: &Path) -> bool {
    eprint!("{} ya existe. ¿Sobrescribirlo? [s/N] ", path.display());
    let _ = io::stderr().flush();
    let mut answer = String::new();
    // No answer is a no.
    io::stdin().lock().read_line(&mut answer).is_ok()
        && matches!(answer.trim(), "s" | "S" | "sí" | "Sí")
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

pub fn run(options: &Import) -> Result<(), String> {
    let paths = Paths::from_env(options.config.clone());
    let source = options
        .source
        .clone()
        .unwrap_or_else(|| vifmrc(&paths.home));
    let text = fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    let search = open::search_path();
    let import = translate(
        &String::from_utf8_lossy(&text),
        &|name| std::env::var(name).ok(),
        &|program| open::program_exists(program, &search),
    );
    eprint!("{}", import.report());
    if !options.write {
        print!("{}", import.toml);
        eprintln!(
            "\nNo se ha escrito nada. Con --write se guarda en {}.",
            paths.config.display()
        );
        return Ok(());
    }
    if paths.config.exists() && !confirmed(&paths.config) {
        eprintln!("No se ha tocado {}.", paths.config.display());
        return Ok(());
    }
    write_new(&paths.config, &import.toml)
        .map_err(|e| format!("{}: {e}", paths.config.display()))?;
    eprintln!("Escrito {}.", paths.config.display());
    Ok(())
}
