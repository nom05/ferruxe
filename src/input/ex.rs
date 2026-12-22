//! What a command line says. Pure: it knows the names, not what they do.

/// A line of the list, plus an offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    /// Counting from 1.
    Number(usize, isize),
    Current(isize),
    Last(isize),
    Mark(char, isize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub from: Address,
    pub to: Address,
}

/// One of our own commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub range: Option<Range>,
    pub name: &'static str,
    pub bang: bool,
    pub args: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    /// A range alone moves the cursor to its end.
    Goto(Address),
    Builtin(Line),
    Shell {
        range: Option<Range>,
        script: String,
        /// Wait for a key when it ends.
        pause: bool,
        background: bool,
    },
    /// A command of the configuration, with what was typed after it.
    User {
        range: Option<Range>,
        name: String,
        args: String,
    },
}

/// Every command with its shortest abbreviation and what it does.
pub const COMMANDS: [(&str, usize, &str); 40] = [
    ("cd", 2, "cambiar de directorio"),
    ("pwd", 2, "mostrar el directorio"),
    ("mkdir", 3, "crear directorios"),
    ("touch", 3, "crear ficheros vacíos"),
    ("copy", 2, "copiar a otro sitio"),
    ("compare", 4, "comparar con el otro panel"),
    ("move", 1, "mover a otro sitio"),
    ("delete", 1, "a la papelera"),
    ("rename", 3, "renombrar"),
    ("chmod", 3, "cambiar permisos"),
    ("sort", 3, "ordenar la lista"),
    ("filter", 4, "filtrar la lista"),
    ("search", 3, "buscar en la lista"),
    ("select", 3, "seleccionar"),
    ("unselect", 4, "quitar la selección"),
    ("sync", 3, "llevar el otro panel"),
    ("focus", 3, "cambiar de panel"),
    ("mark", 2, "poner una marca"),
    ("marks", 5, "ver las marcas"),
    ("registers", 3, "ver los registros"),
    ("tabnew", 4, "pestaña nueva"),
    ("tabclose", 4, "cerrar la pestaña"),
    ("view", 3, "preview en el otro panel"),
    ("shell", 2, "abrir un shell"),
    ("edit", 1, "editar"),
    ("file", 2, "abrir con un programa"),
    ("trash", 3, "ver o vaciar la papelera"),
    ("empty", 5, "vaciar la papelera"),
    ("jobs", 3, "panel de operaciones"),
    ("undolist", 5, "ver lo que se puede deshacer"),
    ("messages", 3, "ver los mensajes"),
    ("back", 3, "atrás en el historial"),
    ("forward", 3, "adelante en el historial"),
    ("set", 2, "cambiar una opción"),
    ("help", 1, "ayuda"),
    ("reload", 3, "releer la configuración"),
    ("q", 1, "cerrar la pestaña o salir"),
    ("qa", 2, "salir"),
    ("wq", 2, "guardar y salir"),
    ("x", 1, "guardar y salir"),
];

fn address(text: &str) -> Result<(Address, &str), String> {
    let number = |text: &str| {
        let end = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        let value = text[..end].parse::<usize>().ok();
        (value, end)
    };
    let mut chars = text.chars();
    let (mut address, mut rest) = match chars.next() {
        Some('.') => (Address::Current(0), &text[1..]),
        Some('$') => (Address::Last(0), &text[1..]),
        Some('\'') => {
            let mark = chars.next().ok_or("falta el nombre de la marca")?;
            (Address::Mark(mark, 0), &text[1 + mark.len_utf8()..])
        }
        Some('+' | '-') => (Address::Current(0), text),
        _ => {
            let (value, end) = number(text);
            (
                Address::Number(value.ok_or("falta un número en el rango")?, 0),
                &text[end..],
            )
        }
    };
    while let Some(sign @ ('+' | '-')) = rest.chars().next() {
        let (value, end) = number(&rest[1..]);
        let value = isize::try_from(value.unwrap_or(1)).unwrap_or(isize::MAX);
        let by = if sign == '+' { value } else { -value };
        let offset = match &mut address {
            Address::Number(_, o)
            | Address::Current(o)
            | Address::Last(o)
            | Address::Mark(_, o) => o,
        };
        *offset = offset.saturating_add(by);
        rest = &rest[1 + end..];
    }
    Ok((address, rest))
}

fn range(text: &str) -> Result<(Option<Range>, &str), String> {
    if let Some(rest) = text.strip_prefix('%') {
        let all = Range {
            from: Address::Number(1, 0),
            to: Address::Last(0),
        };
        return Ok((Some(all), rest));
    }
    if !text.starts_with(|c: char| c.is_ascii_digit() || ".$'+-".contains(c)) {
        return Ok((None, text));
    }
    let (from, rest) = address(text)?;
    let (to, rest) = match rest.strip_prefix(',') {
        Some(rest) => address(rest)?,
        None => (from, rest),
    };
    Ok((Some(Range { from, to }), rest))
}

/// Splits at the first `|` outside quotes. `||` is left alone: only a shell
/// command can have it, and those take the whole line.
fn statement_end(text: &str) -> usize {
    let mut quote = None;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quote != Some('\'') => escaped = true,
            '\'' | '"' if quote.is_none() => quote = Some(c),
            _ if quote == Some(c) => quote = None,
            '|' if quote.is_none() => return i,
            _ => {}
        }
    }
    text.len()
}

/// The command that an abbreviation or a whole name stands for.
fn find(typed: &str, user: &[&str]) -> Result<Result<&'static str, String>, String> {
    if user.contains(&typed) {
        return Ok(Err(typed.into()));
    }
    if let Some((name, ..)) = COMMANDS.iter().find(|(name, ..)| *name == typed) {
        return Ok(Ok(name));
    }
    let builtin = COMMANDS
        .iter()
        .find(|(name, least, _)| typed.len() >= *least && name.starts_with(typed));
    if let Some((name, ..)) = builtin {
        return Ok(Ok(name));
    }
    let mut mine = user.iter().filter(|name| name.starts_with(typed));
    match (mine.next(), mine.next()) {
        (Some(name), None) => Ok(Err((*name).into())),
        (Some(_), Some(_)) => Err(format!("«{typed}» puede ser varias órdenes")),
        _ => Err(format!("«{typed}» no es una orden")),
    }
}

/// The statements of a line, without its colon. `user` are the names of the
/// commands of the configuration.
pub fn parse(line: &str, user: &[&str]) -> Result<Vec<Statement>, String> {
    let mut statements = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start_matches([' ', ':']);
        if rest.is_empty() {
            return Ok(statements);
        }
        let (range, after) = range(rest)?;
        rest = after.trim_start();
        if rest.is_empty() || rest.starts_with('|') {
            let range = range.ok_or("falta la orden")?;
            statements.push(Statement::Goto(range.to));
            rest = rest.strip_prefix('|').unwrap_or(rest);
            continue;
        }
        if let Some(script) = rest.strip_prefix('!') {
            let pause = script.starts_with('!');
            let mut script = script.trim_start_matches('!').trim();
            // One `&` at the end; `&&` belongs to the shell.
            let background = script.ends_with('&') && !script.ends_with("&&");
            if background {
                script = script[..script.len() - 1].trim_end();
            }
            if script.is_empty() {
                return Err("falta la orden después de !".into());
            }
            statements.push(Statement::Shell {
                range,
                script: script.into(),
                pause,
                background,
            });
            return Ok(statements);
        }
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let found = find(&rest[..end], user)?;
        rest = &rest[end..];
        match found {
            // Its arguments are its own, bars included.
            Err(name) => {
                statements.push(Statement::User {
                    range,
                    name,
                    args: rest.trim().into(),
                });
                return Ok(statements);
            }
            Ok(name) => {
                let bang = rest.starts_with('!');
                rest = rest.strip_prefix('!').unwrap_or(rest);
                let end = statement_end(rest);
                statements.push(Statement::Builtin(Line {
                    range,
                    name,
                    bang,
                    args: rest[..end].trim().into(),
                }));
                rest = rest[end..].strip_prefix('|').unwrap_or("");
            }
        }
    }
}

/// Words of the arguments, with the quotes of a shell but none of its
/// meanings. Macros are left for `macros::words`.
pub fn arguments(text: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' | '"' if quote.is_none() => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            _ if quote == Some(c) => quote = None,
            '\\' if quote != Some('\'') => {
                let next = chars.next().ok_or("sobra una barra al final")?;
                word.get_or_insert_default().push(next);
            }
            ' ' | '\t' if quote.is_none() => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err("falta cerrar una comilla".into());
    }
    words.extend(word);
    Ok(words)
}
