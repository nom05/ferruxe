//! `filetype`, `filextype` and `fileviewer`.

use super::keys::check_macros;
use super::{Kind, Note, Reader, Rule};

/// `{a,b},<m1,m2>` or `a,b`: the patterns, and what follows them.
fn patterns(text: &str) -> (Vec<String>, &str) {
    let mut found = Vec::new();
    let mut rest = text;
    loop {
        let (group, after) = match rest.chars().next() {
            Some(open @ ('{' | '<')) => {
                let close = if open == '{' { '}' } else { '>' };
                match rest[1..].split_once(close) {
                    Some(split) => split,
                    None => return (found, rest),
                }
            }
            _ => {
                let end = rest
                    .find(|c: char| c == ',' || c.is_whitespace())
                    .unwrap_or(rest.len());
                rest.split_at(end)
            }
        };
        found.extend(
            group
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string),
        );
        match after.strip_prefix(',') {
            Some(more) => rest = more.trim_start(),
            None => return (found, after.trim()),
        }
    }
}

/// The alternatives: separated by commas, where `,,` is a comma.
fn programs(text: &str) -> Vec<String> {
    let mut items = vec![String::new()];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let item = items.last_mut().expect("never empty");
        if c != ',' || chars.next_if_eq(&',').is_some() {
            item.push(c);
        } else {
            items.push(String::new());
        }
    }
    items
        .into_iter()
        .map(|i| i.trim().to_string())
        .filter(|i| !i.is_empty())
        .collect()
}

impl Reader<'_> {
    pub(super) fn association(&mut self, rest: &str, viewer: bool) {
        let (patterns, rest) = patterns(rest);
        if patterns.is_empty() || rest.is_empty() {
            self.missing("faltan los patrones o el programa");
            return;
        }
        let before = self.preview.len();
        for program in programs(rest) {
            self.program(&patterns, &program, viewer);
        }
        // A viewer comes before what ferruxe would show by itself.
        if self.preview.len() > before {
            let any = |wanted: &[&str]| patterns.iter().any(|p| wanted.contains(&p.as_str()));
            if any(&["image/*", "*.png"]) {
                self.note(
                    Kind::Changed,
                    "ferruxe ya dibuja las imágenes: borra esta regla para verlas",
                );
            } else if any(&["*", "*[^/]"]) {
                self.note(
                    Kind::Changed,
                    "ferruxe ya colorea el texto y dibuja las imágenes: esta regla lo tapa",
                );
            }
        }
    }

    fn program(&mut self, patterns: &[String], program: &str, viewer: bool) {
        let (name, run) = match program.strip_prefix('{').and_then(|p| p.split_once('}')) {
            Some((name, run)) => (Some(name.to_string()), run.trim()),
            None => (None, program),
        };
        // Each program of a line is reported on its own.
        let report = |reader: &mut Self, kind: Kind, reason: String| {
            reader.notes.push(Note {
                line: reader.line,
                kind,
                text: run.to_string(),
                reason,
            });
        };
        if run.starts_with("FUSE_MOUNT") {
            let reason = "ferruxe no monta ficheros comprimidos ni sistemas remotos";
            report(self, Kind::Missing, reason.into());
            return;
        }
        let mut run = run.to_string();
        // Marks for the status bar, the split screen and the preview of vifm.
        if run.contains("%S") && !run.starts_with("!!") {
            run = format!("!!{}", run.replace("%S", ""));
            let reason = "%S no existe: la salida se lee antes de volver";
            report(self, Kind::Changed, reason.into());
        }
        for mark in ["%s", "%q"] {
            if run.contains(mark) {
                run = run.replace(mark, "");
                report(
                    self,
                    Kind::Changed,
                    format!("se quita {mark}, que no hace falta"),
                );
            }
        }
        let mut run = run.trim().to_string();
        let mut background = false;
        if let Some(rest) = run.strip_suffix('&')
            && !rest.ends_with(['&', '\\', '>'])
        {
            run = rest.trim_end().to_string();
            background = true;
        }
        // Without a macro for the file, vifm puts its name at the end.
        if !["%c", "%C", "%f", "%F", "%d"]
            .iter()
            .any(|m| run.contains(m))
        {
            run.push_str(" %c");
        }
        if let Err(why) = check_macros(run.trim_start_matches('!')) {
            report(self, Kind::Missing, why);
            return;
        }
        let first = run.trim_start_matches('!').split_whitespace().next();
        if let Some(first) = first.filter(|p| !(self.executable)(p)) {
            let reason = format!("«{first}» no está instalado: la regla queda inactiva");
            report(self, Kind::Changed, reason);
        }
        let rule = Rule {
            name,
            patterns: patterns.to_vec(),
            run,
            background,
        };
        if viewer {
            self.preview.push(rule);
        } else {
            self.open.push(rule);
        }
    }
}
