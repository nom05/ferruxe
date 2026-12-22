//! `if` blocks. Only what can be known without running anything is judged:
//! `has('win')`, `executable()`, variables compared with the empty string,
//! `!` and `&&`.

/// Whether a condition holds; `None` when it cannot be known.
fn judge(
    text: &str,
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&str) -> bool,
) -> Option<bool> {
    if text.contains("||") {
        return None;
    }
    let mut all = Some(true);
    for term in text.split("&&") {
        let mut term = term.trim();
        let mut negated = false;
        while let Some(rest) = term.strip_prefix('!') {
            negated = !negated;
            term = rest.trim_start();
        }
        let value = atom(term, env, executable).map(|v| v != negated);
        all = match (all, value) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        };
    }
    all
}

/// The text between quotes.
fn literal(text: &str) -> Option<&str> {
    let text = text.trim();
    ['\'', '"']
        .iter()
        .find_map(|&q| text.strip_prefix(q)?.strip_suffix(q))
        .filter(|inner| !inner.contains(['\'', '"']))
}

fn call<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    literal(
        text.strip_prefix(name)?
            .strip_prefix('(')?
            .strip_suffix(')')?,
    )
}

fn atom(
    term: &str,
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&str) -> bool,
) -> Option<bool> {
    if let Some(feature) = call(term, "has") {
        return (feature == "win").then_some(false);
    }
    if let Some(program) = call(term, "executable") {
        return Some(executable(program));
    }
    let (left, right, equal) = term
        .split_once("==")
        .map(|(l, r)| (l, r, true))
        .or_else(|| term.split_once("!=").map(|(l, r)| (l, r, false)))?;
    let variable = left.trim().strip_prefix('$')?;
    let plain = !variable.is_empty() && variable.chars().all(|c| c.is_alphanumeric() || c == '_');
    if !plain || literal(right) != Some("") {
        return None;
    }
    Some(env(variable).unwrap_or_default().is_empty() == equal)
}

#[derive(Clone, Copy)]
enum Branch {
    Taken,
    /// Its condition does not hold here, or another one was taken.
    Skipped,
    /// It cannot be known: neither this one nor the ones after are read.
    Unknown,
}

struct Block {
    branch: Branch,
    /// A branch of this block has been read.
    done: bool,
}

#[derive(Default)]
pub struct Conditions(Vec<Block>);

const UNKNOWN: &str = "la condición no se puede evaluar sin ejecutar nada";

impl Conditions {
    /// The reason to skip the lines here, if there is one.
    pub fn skipping(&self) -> Option<&'static str> {
        if self.0.iter().any(|b| matches!(b.branch, Branch::Unknown)) {
            Some("está en un «if» cuya condición no se puede evaluar")
        } else if self.0.iter().any(|b| matches!(b.branch, Branch::Skipped)) {
            Some("está en una rama de «if» que no se cumple en esta máquina")
        } else {
            None
        }
    }

    fn branch(value: Option<bool>) -> Branch {
        match value {
            Some(true) => Branch::Taken,
            Some(false) => Branch::Skipped,
            None => Branch::Unknown,
        }
    }

    /// Returns why the condition is reported, when it is.
    pub fn open(
        &mut self,
        condition: &str,
        env: &dyn Fn(&str) -> Option<String>,
        executable: &dyn Fn(&str) -> bool,
    ) -> Option<&'static str> {
        // Inside a skipped block nothing is judged.
        let branch = match self.skipping() {
            Some(_) => Branch::Skipped,
            None => Self::branch(judge(condition, env, executable)),
        };
        let done = matches!(branch, Branch::Taken);
        self.0.push(Block { branch, done });
        matches!(branch, Branch::Unknown).then_some(UNKNOWN)
    }

    /// `elseif`, or `else` without a condition.
    pub fn other(
        &mut self,
        condition: Option<&str>,
        env: &dyn Fn(&str) -> Option<String>,
        executable: &dyn Fn(&str) -> bool,
    ) -> Option<&'static str> {
        let mut block = self.0.pop()?;
        let outer_skips = self.skipping().is_some();
        block.branch = match block.branch {
            Branch::Unknown => Branch::Unknown,
            _ if block.done || outer_skips => Branch::Skipped,
            _ => Self::branch(condition.map_or(Some(true), |c| judge(c, env, executable))),
        };
        block.done |= matches!(block.branch, Branch::Taken);
        let unknown = condition.is_some() && matches!(block.branch, Branch::Unknown);
        self.0.push(block);
        unknown.then_some(UNKNOWN)
    }

    pub fn close(&mut self) {
        self.0.pop();
    }
}
