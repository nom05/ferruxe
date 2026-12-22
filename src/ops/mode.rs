//! The argument of `chmod`.

/// New permissions: a number, or changes such as `u+x,go-w`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeChange {
    Set(u32),
    /// Who, operator and permissions of each change.
    Adjust(Vec<(u32, char, u32)>),
}

impl ModeChange {
    pub fn parse(text: &str) -> Option<Self> {
        if !text.is_empty() && text.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
            let mode = u32::from_str_radix(text, 8).ok()?;
            return (mode <= 0o7777).then_some(Self::Set(mode));
        }
        let mut changes = Vec::new();
        for part in text.split(',') {
            let at = part.find(['+', '-', '='])?;
            let mut who = 0;
            for c in part[..at].chars() {
                who |= match c {
                    'u' => 0o4700,
                    'g' => 0o2070,
                    'o' => 0o1007,
                    'a' => 0o7777,
                    _ => return None,
                };
            }
            let operator = part[at..].chars().next()?;
            let mut bits = 0;
            for c in part[at + 1..].chars() {
                bits |= match c {
                    'r' => 0o444,
                    'w' => 0o222,
                    'x' => 0o111,
                    's' => 0o6000,
                    't' => 0o1000,
                    _ => return None,
                };
            }
            let who = if who == 0 { 0o7777 } else { who };
            changes.push((who, operator, bits));
        }
        Some(Self::Adjust(changes))
    }

    pub fn apply(&self, mode: u32) -> u32 {
        match self {
            Self::Set(new) => *new,
            Self::Adjust(changes) => {
                changes
                    .iter()
                    .fold(mode, |mode, &(who, operator, bits)| match operator {
                        '+' => mode | (bits & who),
                        '-' => mode & !(bits & who),
                        _ => (mode & !who) | (bits & who),
                    })
            }
        }
    }
}
