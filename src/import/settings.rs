//! `set` options, among them `classify`, which gives the icons.

use super::{Icon, Kind, Reader, quoted};

/// Options that need no translation: what they ask for is how ferruxe is.
const FACTORY: [(&str, &str); 8] = [
    ("syscalls", "ferruxe copia y borra por sí mismo"),
    (
        "sortnumbers",
        "los nombres se ordenan con los números en orden",
    ),
    ("ignorecase", "las búsquedas usan smartcase"),
    ("smartcase", "las búsquedas usan smartcase"),
    (
        "nofollowlinks",
        "entrar en un enlace no resuelve su destino",
    ),
    ("nohlsearch", "las coincidencias no se resaltan"),
    ("norunexec", "Intro no ejecuta ficheros"),
    ("wildmenu", "la línea de órdenes completa en una ventana"),
];

impl Reader<'_> {
    pub(super) fn set(&mut self, rest: &str) {
        let end = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let (name, value) = rest.split_at(end);
        let (value, append) = match value.strip_prefix("+=") {
            Some(value) => (Some(value), true),
            None => (value.strip_prefix(['=', ':']), false),
        };
        if name == "classify" {
            match value {
                Some(value) => self.classify(unquoted(value), append),
                None => self.missing("«classify» sin valor"),
            }
            return;
        }
        // A comment may follow the value.
        let value = value.map(|v| {
            let v = v.trim();
            match v.starts_with(['\'', '"']) {
                true => unquoted(v),
                false => v.split(" \"").next().unwrap_or(v).trim_end(),
            }
        });
        if let Some((_, reason)) = FACTORY.iter().find(|(n, _)| *n == name) {
            self.note(Kind::Factory, *reason);
            return;
        }
        let number = |v: Option<&str>| v.and_then(|v| v.parse::<u32>().ok());
        match (name, value) {
            ("number", None) => self.numbers.0 = true,
            ("relativenumber", None) => self.numbers.1 = true,
            ("nonumber", None) => {
                self.numbers = (false, false);
                self.ui.insert("number", quoted("none"));
            }
            ("vicmd", Some(editor)) if !editor.contains([' ', '\\']) => {
                self.behavior.insert("editor", quoted(editor));
            }
            ("trash" | "notrash", None) => {
                self.behavior.insert("trash", (name == "trash").to_string());
            }
            ("undolevels", v) if number(v).is_some() => {
                self.behavior
                    .insert("undo_levels", v.unwrap_or_default().into());
            }
            ("timeoutlen", v) if number(v).is_some() => {
                self.behavior
                    .insert("timeoutlen", v.unwrap_or_default().into());
            }
            ("scrolloff", v) if number(v).is_some() => {
                self.ui.insert("scrolloff", v.unwrap_or_default().into());
            }
            ("timefmt", Some(format)) => {
                self.ui.insert("time_format", quoted(format));
            }
            ("dotfiles" | "nodotfiles", None) => {
                self.ui.insert("dotfiles", (name == "dotfiles").to_string());
            }
            ("millerview", None) => {
                self.ui.insert("view", quoted("miller"));
            }
            ("nomillerview", None) => {
                self.ui.insert("view", quoted("dual"));
            }
            ("milleroptions", Some(value)) => self.miller(value),
            ("viewcolumns", Some(value)) => self.columns(value),
            ("trashdir", _) => {
                self.missing("ferruxe usa la papelera del escritorio, la de XDG");
            }
            _ => self.missing("ferruxe no tiene esa opción"),
        }
    }

    fn miller(&mut self, value: &str) {
        let size = |name: &str| {
            value
                .split(',')
                .find_map(|part| part.strip_prefix(name)?.parse::<u16>().ok())
        };
        match (size("lsize:"), size("csize:"), size("rsize:")) {
            (Some(l), Some(c), Some(r)) if l > 0 && c > 0 && r > 0 => {
                self.ui.insert("miller", format!("[{l}, {c}, {r}]"));
            }
            _ => self.missing("faltan lsize, csize o rsize"),
        }
    }

    /// `-{name}..,6{size}..,11{perms}`: only which and in what order.
    fn columns(&mut self, value: &str) {
        let mut columns = Vec::new();
        for part in value.split(',') {
            let name = part
                .split_once('{')
                .and_then(|(_, rest)| rest.split_once('}'))
                .map(|(name, _)| name);
            match name {
                Some("name") => columns.push("name"),
                Some("size" | "nitems") => columns.push("size"),
                Some("perms" | "mode") => columns.push("perms"),
                Some("mtime") => columns.push("mtime"),
                _ => {}
            }
        }
        if columns.is_empty() {
            self.missing("ninguna de esas columnas existe en ferruxe");
            return;
        }
        let columns: Vec<String> = columns.iter().map(|c| quoted(c)).collect();
        self.ui
            .insert("columns", format!("[{}]", columns.join(", ")));
        self.note(
            Kind::Changed,
            "las anchuras de las columnas las decide ferruxe",
        );
    }

    /// `prefix:type:suffix` and `prefix::globs::suffix`, separated by commas.
    fn classify(&mut self, value: &str, append: bool) {
        if !append {
            self.icons.clear();
        }
        let mut items = vec![String::new()];
        let mut chars = value.chars().peekable();
        while let Some(c) = chars.next() {
            let item = items.last_mut().expect("never empty");
            // `,,` is a comma inside an item.
            if c != ',' || chars.next_if_eq(&',').is_some() {
                item.push(c);
            } else {
                items.push(String::new());
            }
        }
        for item in items {
            self.icon(&item);
        }
    }

    fn icon(&mut self, item: &str) {
        let (prefix, rest) = match item.split_once(':') {
            Some(split) => split,
            None => return,
        };
        let icon = prefix.trim().to_string();
        let report = |reader: &mut Self, reason: &str| {
            reader.notes.push(super::Note {
                line: reader.line,
                kind: Kind::Missing,
                text: item.to_string(),
                reason: reason.into(),
            });
        };
        let mut rule = Icon {
            icon,
            ..Icon::default()
        };
        let suffix = if let Some(globs) = rest.strip_prefix(':') {
            let Some((globs, suffix)) = globs.rsplit_once("::") else {
                report(self, "no se entiende");
                return;
            };
            for glob in globs.split(',').filter(|g| !g.is_empty()) {
                if glob.starts_with('/') && glob.len() > 1 && glob.ends_with('/') {
                    report(self, "las expresiones regulares no sirven para iconos");
                } else if glob == "../" {
                    report(self, "ferruxe no muestra la entrada «..»");
                } else {
                    // `**` also matches hidden names, as `*` does here.
                    rule.patterns.push(glob.replace("**", "*"));
                }
            }
            if rule.patterns.is_empty() {
                return;
            }
            suffix
        } else {
            let Some((class, suffix)) = rest.split_once(':') else {
                report(self, "no se entiende");
                return;
            };
            rule.class = match class {
                "dir" => Some("dir"),
                "exe" => Some("exe"),
                "reg" => Some("reg"),
                "link" => Some("link"),
                _ => {
                    report(self, "no hay iconos para ese tipo");
                    return;
                }
            };
            suffix
        };
        if !matches!(suffix.trim(), "" | "/") {
            report(self, "ferruxe no añade sufijos a los nombres");
        }
        if !rule.icon.is_empty() {
            self.icons.push(rule);
        }
    }
}

fn unquoted(value: &str) -> &str {
    let value = value.trim_end();
    ['\'', '"']
        .iter()
        .find_map(|&q| value.strip_prefix(q)?.split_once(q))
        .map_or(value, |(inner, _)| inner)
}
