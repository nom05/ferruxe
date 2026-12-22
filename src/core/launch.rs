//! Opening a file with the program that was chosen for it.

use std::path::{Path, PathBuf};

use super::{Effect, Launch, Mode, Purpose, Run, State};
use crate::input::macros::{self, Context, Output};
use crate::input::{Key, KeyCode};

impl State {
    /// For `gb` and `:file`, on the file under the cursor.
    pub(super) fn ask_programs(&mut self, purpose: Purpose) {
        match self.pane().current_path() {
            Some(path) => self.effects.push(Effect::Programs { path, purpose }),
            None => self.warn("no hay ningún fichero"),
        }
    }

    pub(super) fn resolved(&mut self, path: PathBuf, purpose: Purpose, choices: Vec<Launch>) {
        // Something else may be going on by now: a question is not covered.
        if !matches!(self.mode, Mode::Normal) {
            return;
        }
        if purpose == Purpose::Menu {
            self.mode = Mode::Programs {
                path,
                choices,
                cursor: 0,
            };
        } else if let Some(choice) = choices.into_iter().next() {
            self.launch(&path, choice, purpose == Purpose::Background);
        }
    }

    fn launch(&mut self, path: &Path, choice: Launch, background: bool) {
        let (run, background) = match &choice {
            Launch::Rule(rule) => (rule.run.trim(), background || rule.background),
            Launch::System => ("xdg-open %c", true),
            Launch::Editor => {
                if background {
                    self.warn("el editor necesita la terminal: ábrelo con Intro");
                } else {
                    self.effects.push(Effect::Edit(path.to_path_buf()));
                }
                return;
            }
        };
        // `!!` waits and `&` does not, as in vifm.
        let (run, pause) = match run.strip_prefix("!!") {
            Some(rest) => (rest.trim_start(), true),
            None => (run, false),
        };
        let (run, detached) = match run.strip_suffix('&') {
            Some(rest) if !rest.ends_with(['&', '\\', '>']) => (rest.trim_end(), true),
            _ => (run, false),
        };
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        let tab = self.current_tab();
        let context = Context {
            dir: dir.to_path_buf(),
            other_dir: tab.panes[1 - tab.active].dir.clone(),
            current: Some(name.to_owned()),
            selection: vec![name.to_owned()],
            ..Context::default()
        };
        match macros::shell(run, &context) {
            Ok(expanded) => {
                // `%i`: a program with a window of its own.
                let ignored = expanded.output == Output::Ignore;
                self.effects.push(Effect::Run(Run {
                    script: expanded.script,
                    env: expanded.env,
                    dir: dir.to_path_buf(),
                    pause,
                    background: background || detached || ignored,
                    output: match expanded.output {
                        Output::Ignore => Output::Show,
                        other => other,
                    },
                }));
            }
            Err(e) => self.warn(e),
        }
    }

    pub(super) fn programs_key(&mut self, key: Key) {
        let Mode::Programs {
            path,
            choices,
            cursor,
        } = &mut self.mode
        else {
            return;
        };
        let last = choices.len().saturating_sub(1);
        match (key.code, key.ctrl) {
            (KeyCode::Char('c'), true) | (KeyCode::Char('q') | KeyCode::Esc, _) => {
                self.mode = Mode::Normal;
            }
            (KeyCode::Char('j') | KeyCode::Down, _) => *cursor = (*cursor + 1).min(last),
            (KeyCode::Char('k') | KeyCode::Up, _) => *cursor = cursor.saturating_sub(1),
            (KeyCode::Enter | KeyCode::Char('l'), _) => {
                if let Some(choice) = choices.get(*cursor) {
                    let (path, choice) = (path.clone(), choice.clone());
                    self.mode = Mode::Normal;
                    self.launch(&path, choice, false);
                }
            }
            _ => {}
        }
    }
}
