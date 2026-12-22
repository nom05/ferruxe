use std::collections::BTreeMap;
use std::fmt;

use super::action::{CharCommand, Command, Motion, Operator};
use super::key::{Key, KeyCode, KeyParseError, parse_keys};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingKind {
    Command(Command),
    /// Keys to replay with the factory map only.
    Keys(Vec<Key>),
    /// A command line, without its leading colon.
    Ex(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub kind: BindingKind,
    pub description: String,
}

/// Bindings of one mode, sorted so that the continuations of a prefix are
/// contiguous.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    map: BTreeMap<Vec<Key>, Binding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapError {
    Key(KeyParseError),
    Empty,
    Digit,
}

impl fmt::Display for KeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(e) => e.fmt(f),
            Self::Empty => f.write_str("el atajo está vacío"),
            Self::Digit => {
                f.write_str("un atajo no puede empezar por un dígito del 1 al 9: es un contador")
            }
        }
    }
}

impl std::error::Error for KeymapError {}

impl From<KeyParseError> for KeymapError {
    fn from(e: KeyParseError) -> Self {
        Self::Key(e)
    }
}

impl Keymap {
    pub fn get(&self, keys: &[Key]) -> Option<&Binding> {
        self.map.get(keys)
    }

    /// Bindings strictly longer than `prefix`.
    pub fn continuations<'a>(
        &'a self,
        prefix: &'a [Key],
    ) -> impl Iterator<Item = (&'a [Key], &'a Binding)> + 'a {
        self.map
            .range(prefix.to_vec()..)
            .take_while(move |(k, _)| k.starts_with(prefix))
            .filter(move |(k, _)| k.len() > prefix.len())
            .map(|(k, b)| (k.as_slice(), b))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&[Key], &Binding)> {
        self.map.iter().map(|(k, b)| (k.as_slice(), b))
    }

    /// Adds a user binding. A right side that starts with `:` is a command
    /// line, `<nop>` disables the keys, and anything else is replayed.
    pub fn bind_user(&mut self, lhs: &str, rhs: &str) -> Result<(), KeymapError> {
        let keys = parse_keys(lhs)?;
        match keys.first().and_then(|k| k.plain_char()) {
            Some('1'..='9') => return Err(KeymapError::Digit),
            None if keys.is_empty() => return Err(KeymapError::Empty),
            _ => {}
        }
        if rhs.eq_ignore_ascii_case("<nop>") {
            self.map.remove(&keys);
            return Ok(());
        }
        // A command runs by itself, unless its keys ask for more than that:
        // `:mkdir<space>` leaves the line open to go on typing.
        let command = rhs.strip_prefix(':').map(|ex| {
            match ex
                .len()
                .checked_sub(4)
                .and_then(|at| ex.split_at_checked(at))
            {
                Some((head, tail)) if tail.eq_ignore_ascii_case("<cr>") => head,
                _ => ex,
            }
        });
        let kind = match command {
            Some(ex) if !ex.is_empty() && !has_key_name(ex) => BindingKind::Ex(ex.to_string()),
            _ => BindingKind::Keys(parse_keys(rhs)?),
        };
        self.map.insert(
            keys,
            Binding {
                kind,
                description: rhs.to_string(),
            },
        );
        Ok(())
    }

    fn add(&mut self, keys: &str, command: Command, description: &str) {
        let keys = parse_keys(keys).expect("factory keys are valid");
        debug_assert!(!matches!(
            keys[0].code,
            KeyCode::Char('1'..='9') if !keys[0].ctrl
        ));
        self.map.insert(
            keys,
            Binding {
                kind: BindingKind::Command(command),
                description: description.to_string(),
            },
        );
    }

    fn motions(&mut self) {
        use Command::{Char, Motion as M};
        self.add("j", M(Motion::Down), "bajar");
        self.add("<down>", M(Motion::Down), "bajar");
        self.add("k", M(Motion::Up), "subir");
        self.add("<up>", M(Motion::Up), "subir");
        self.add("gg", M(Motion::First), "principio o posición n");
        self.add("<home>", M(Motion::First), "principio");
        self.add("G", M(Motion::Last), "final o posición n");
        self.add("<end>", M(Motion::Last), "final");
        self.add("<c-d>", M(Motion::HalfPageDown), "media página abajo");
        self.add("<c-f>", M(Motion::PageDown), "página abajo");
        self.add("<pagedown>", M(Motion::PageDown), "página abajo");
        self.add("<c-b>", M(Motion::PageUp), "página arriba");
        self.add("<pageup>", M(Motion::PageUp), "página arriba");
        self.add(
            "f",
            Char(CharCommand::FindForward),
            "siguiente que empieza por…",
        );
        self.add(
            "F",
            Char(CharCommand::FindBackward),
            "anterior que empieza por…",
        );
        self.add(";", M(Motion::RepeatFind { reverse: false }), "repetir f/F");
        self.add(
            ",",
            M(Motion::RepeatFind { reverse: true }),
            "repetir f/F al revés",
        );
        self.add(
            "n",
            M(Motion::SearchNext { reverse: false }),
            "siguiente coincidencia",
        );
        self.add(
            "N",
            M(Motion::SearchNext { reverse: true }),
            "coincidencia anterior",
        );
        self.add("'", Char(CharCommand::GoToMark), "ir a la marca…");
    }

    pub fn factory_normal() -> Self {
        use Command as C;
        let mut m = Self::default();
        m.motions();
        for (keys, command, description) in [
            ("h", C::Parent, "directorio superior"),
            ("<left>", C::Parent, "directorio superior"),
            ("l", C::Open, "entrar o abrir"),
            ("<right>", C::Open, "entrar o abrir"),
            ("<cr>", C::Open, "entrar o abrir"),
            ("zt", C::ScrollTop, "cursor arriba"),
            ("zz", C::ScrollMiddle, "cursor en medio"),
            ("zb", C::ScrollBottom, "cursor abajo"),
            ("m", C::Char(CharCommand::SetMark), "poner la marca…"),
            ("<c-o>", C::HistoryBack, "atrás en el historial"),
            ("<c-i>", C::HistoryForward, "adelante en el historial"),
            ("d", C::Operator(Operator::Delete), "cortar"),
            ("y", C::Operator(Operator::Yank), "copiar"),
            (
                "D",
                C::Operator(Operator::DeleteForever),
                "borrar para siempre",
            ),
            ("p", C::Put, "pegar"),
            ("P", C::PutMove, "mover aquí"),
            ("al", C::LinkAbsolute, "pegar como enlace absoluto"),
            ("rl", C::LinkRelative, "pegar como enlace relativo"),
            ("v", C::Visual, "selección visual"),
            ("V", C::Visual, "selección visual"),
            ("gv", C::ReselectVisual, "repetir la última selección"),
            ("t", C::ToggleMark, "marcar o desmarcar"),
            ("u", C::Undo, "deshacer"),
            ("<c-r>", C::Redo, "rehacer"),
            (".", C::Repeat, "repetir la última operación"),
            ("cw", C::RenameEnd, "renombrar"),
            ("A", C::RenameEnd, "renombrar desde el final"),
            ("I", C::RenameStart, "renombrar desde el inicio"),
            ("cc", C::RenameEmpty, "renombrar desde cero"),
            ("cW", C::RenameStem, "renombrar sin la extensión"),
            ("za", C::ToggleHidden, "mostrar u ocultar ocultos"),
            ("=", C::Filter, "filtrar la lista"),
            ("/", C::FuzzyFind, "buscador difuso"),
            (":", C::CommandLine, "línea de órdenes"),
            ("<tab>", C::OtherPane, "cambiar de panel"),
            ("<space>", C::OtherPane, "cambiar de panel"),
            ("<c-w>h", C::PaneLeft, "panel izquierdo"),
            ("<c-w>l", C::PaneRight, "panel derecho"),
            ("<c-w>w", C::OtherPane, "otro panel"),
            ("<c-w>j", C::PaneJobs, "panel de operaciones"),
            ("<c-w>x", C::SwapPanes, "intercambiar paneles"),
            ("<c-w>o", C::OnlyPane, "un solo panel"),
            ("<c-w>v", C::TwoPanes, "dos paneles"),
            ("<c-u>", C::SwapPanes, "intercambiar paneles"),
            ("-", C::SplitLeft, "separador a la izquierda"),
            ("_", C::SplitRight, "separador a la derecha"),
            ("T", C::TabNew, "pestaña nueva"),
            ("Q", C::TabClose, "cerrar la pestaña"),
            ("H", C::TabPrevious, "pestaña anterior"),
            ("L", C::TabNext, "pestaña siguiente"),
            ("M", C::ViewDual, "vista de dos paneles"),
            (",M", C::ViewMiller, "vista Miller"),
            ("w", C::TogglePreview, "mostrar u ocultar la preview"),
            ("<a-i>", C::SyncOther, "este directorio en el otro panel"),
            ("<a-o>", C::SyncOtherToCursor, "abrir en el otro panel"),
            (
                ",o",
                C::SyncOtherAndFocus,
                "abrir en el otro panel y saltar",
            ),
            ("yf", C::YankPath, "ruta del fichero al portapapeles"),
            ("yd", C::YankDir, "ruta del directorio al portapapeles"),
            ("s", C::Shell, "shell aquí"),
            (",t", C::Terminal, "terminal nueva aquí"),
            ("S", C::SortMenu, "menú de orden"),
            ("gb", C::OpenBackground, "abrir en segundo plano"),
            ("ga", C::DirSize, "calcular el tamaño"),
            (",c", C::EditConfig, "editar la configuración"),
            (",w", C::ToggleWrap, "ajuste de línea en la preview"),
            ("<f3>", C::ViewFile, "ver"),
            ("<f4>", C::EditFile, "editar"),
            ("<f5>", C::CopyToOther, "copiar al otro panel"),
            ("<f6>", C::MoveToOther, "mover al otro panel"),
            ("<f7>", C::MakeDir, "crear directorio"),
            ("<f8>", C::TrashFile, "borrar a la papelera"),
            ("ZZ", C::QuitSave, "salir guardando el estado"),
            ("ZQ", C::QuitDiscard, "salir sin guardar"),
            ("<c-z>", C::Suspend, "suspender"),
        ] {
            m.add(keys, command, description);
        }
        m
    }

    pub fn factory_visual() -> Self {
        use Command as C;
        let mut m = Self::default();
        m.motions();
        for (keys, command, description) in [
            ("d", C::Operator(Operator::Delete), "cortar"),
            ("y", C::Operator(Operator::Yank), "copiar"),
            (
                "D",
                C::Operator(Operator::DeleteForever),
                "borrar para siempre",
            ),
            ("cw", C::RenameEnd, "renombrar"),
            ("v", C::Visual, "terminar la selección"),
            ("V", C::Visual, "terminar la selección"),
            ("t", C::ToggleMark, "marcar o desmarcar"),
            (":", C::CommandLine, "línea de órdenes"),
            ("w", C::TogglePreview, "mostrar u ocultar la preview"),
            ("zt", C::ScrollTop, "cursor arriba"),
            ("zz", C::ScrollMiddle, "cursor en medio"),
            ("zb", C::ScrollBottom, "cursor abajo"),
            ("<c-z>", C::Suspend, "suspender"),
        ] {
            m.add(keys, command, description);
        }
        m
    }
}

/// Whether the text names a key, as `<cr>` or `<c-w>`.
fn has_key_name(text: &str) -> bool {
    let typed = text.chars().count();
    parse_keys(text).map_or(true, |keys| keys.len() != typed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_keys_never_start_with_a_count() {
        for map in [Keymap::factory_normal(), Keymap::factory_visual()] {
            for (keys, _) in map.iter() {
                assert!(!matches!(keys[0].plain_char(), Some('1'..='9')));
            }
        }
    }

    #[test]
    fn user_bindings_are_validated() {
        let mut map = Keymap::factory_normal();
        assert_eq!(map.bind_user("5x", "j"), Err(KeymapError::Digit));
        assert_eq!(map.bind_user("", "j"), Err(KeymapError::Empty));
        map.bind_user("s", "<nop>").unwrap();
        assert!(map.get(&parse_keys("s").unwrap()).is_none());
        map.bind_user(",x", ":sync %c<cr>").unwrap();
        assert_eq!(
            map.get(&parse_keys(",x").unwrap()).unwrap().kind,
            BindingKind::Ex("sync %c".into())
        );
    }
}
