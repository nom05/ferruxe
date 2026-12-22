//! `:compare`: what differs between the directories of the two panes.

use std::ffi::OsString;
use std::path::{Component, Path};

use super::{Effect, Mode, Severity, State};
use crate::fs::compare::{Comparison, Side};
use crate::input::{Key, KeyCode};

impl State {
    pub(super) fn compare_dirs(&mut self, mark: bool) -> Result<(), String> {
        let tab = self.current_tab();
        let (here, other) = (&tab.panes[tab.active], &tab.panes[1 - tab.active]);
        if here.is_archive() || other.is_archive() {
            return Err("no se compara lo que está dentro de un archivo comprimido".into());
        }
        if here.dir == other.dir {
            return Err("los dos paneles están en el mismo directorio".into());
        }
        let (left, right) = (here.dir.clone(), other.dir.clone());
        let hidden = here.show_hidden;
        let id = self.fresh_id();
        self.mode = Mode::Comparing {
            id,
            mark,
            left: left.clone(),
            right: right.clone(),
        };
        self.effects.push(Effect::CompareDirs {
            id,
            left,
            right,
            hidden,
        });
        Ok(())
    }

    pub(super) fn comparing_key(&mut self, key: Key) {
        let stop = matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))
            || (key.ctrl && key.code == KeyCode::Char('c'));
        if stop {
            self.mode = Mode::Normal;
            self.effects.push(Effect::CancelCompare);
            self.info("comparación cancelada");
        }
    }

    pub(super) fn compared(&mut self, id: u64, result: Result<Comparison, String>) {
        let Mode::Comparing {
            id: wanted,
            mark,
            left,
            right,
        } = &self.mode
        else {
            return;
        };
        if *wanted != id {
            return;
        }
        let (mark, left, right) = (*mark, left.clone(), right.clone());
        self.mode = Mode::Normal;
        let found = match result {
            Ok(found) => found,
            Err(e) => {
                self.notice = Some((Severity::Error, format!("comparar: {e}")));
                return;
            }
        };
        if mark {
            self.mark_differences(&found, &left, &right);
        }
        if found.differences.is_empty() {
            return self.info("los dos directorios son iguales");
        }
        let title = format!(
            "{} ↔ {}{}",
            self.display_path(&left),
            self.display_path(&right),
            if found.truncated { " (cortado)" } else { "" }
        );
        let (lines, paths) = found
            .differences
            .iter()
            .map(|d| {
                let (what, root) = match d.side {
                    Side::OnlyLeft => ("solo aquí", &left),
                    Side::OnlyRight => ("solo allí", &right),
                    Side::Different => ("distinto ", &left),
                    Side::Unknown => ("ilegible ", &left),
                };
                let slash = if d.is_dir { "/" } else { "" };
                let name = d.path.to_string_lossy();
                let line = format!("{what}  {}{slash}", crate::text::sanitize(&name));
                (line, Some(root.join(&d.path)))
            })
            .unzip();
        self.mode = Mode::List {
            title,
            lines,
            paths,
            cursor: 0,
        };
    }

    /// Marks, in each pane that still shows what was compared, the entries
    /// that differ or hold something that does.
    fn mark_differences(&mut self, found: &Comparison, left: &Path, right: &Path) {
        let tab = &mut self.tabs[self.tab];
        for (dir, absent) in [(left, Side::OnlyRight), (right, Side::OnlyLeft)] {
            let Some(pane) = tab.panes.iter_mut().find(|p| p.dir == dir) else {
                continue;
            };
            pane.marked = found
                .differences
                .iter()
                .filter(|d| d.side != absent && d.side != Side::Unknown)
                .filter_map(|d| match d.path.components().next() {
                    Some(Component::Normal(first)) => Some(OsString::from(first)),
                    _ => None,
                })
                .collect();
        }
    }
}
