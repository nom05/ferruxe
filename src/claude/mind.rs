//! Which model Claude Code answers with, and how hard it thinks.

/// Those that ferruxe offers. Any other goes in the configuration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Model {
    Haiku,
    #[default]
    Sonnet,
    Opus,
    /// Whichever Claude Code has: nothing is asked of it.
    Own,
}

impl Model {
    pub const ALL: [Self; 4] = [Self::Haiku, Self::Sonnet, Self::Opus, Self::Own];

    /// How Claude Code knows it, always in its last version, and `state.toml`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Haiku => "haiku",
            Self::Sonnet => "sonnet",
            Self::Opus => "opus",
            Self::Own => "own",
        }
    }

    /// The message that says what it is good for.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Haiku => "claude-pick-haiku",
            Self::Sonnet => "claude-pick-sonnet",
            Self::Opus => "claude-pick-opus",
            Self::Own => "claude-pick-own",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
    Xhigh,
    Max,
}

impl Effort {
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max];

    /// As `--effort` takes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "claude-effort-low",
            Self::Medium => "claude-effort-medium",
            Self::High => "claude-effort-high",
            Self::Xhigh => "claude-effort-xhigh",
            Self::Max => "claude-effort-max",
        }
    }
}

/// What the user has picked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pick {
    pub model: Model,
    pub effort: Effort,
}

impl Pick {
    /// What `state.toml` says. `None` if nothing was picked yet, or if it is
    /// of another version.
    pub fn read(model: &str, effort: &str) -> Option<Self> {
        let model = Model::ALL.into_iter().find(|m| m.name() == model)?;
        let effort = Effort::ALL.into_iter().find(|e| e.name() == effort);
        let effort = effort.unwrap_or_default();
        Some(Self { model, effort })
    }

    /// `by` models down, without going round.
    pub fn move_model(&mut self, by: isize) {
        self.model = step(&Model::ALL, self.model, by);
    }

    pub fn move_effort(&mut self, by: isize) {
        self.effort = step(&Effort::ALL, self.effort, by);
    }
}

fn step<T: Copy + PartialEq>(all: &[T], one: T, by: isize) -> T {
    let at = all.iter().position(|other| *other == one).unwrap_or(0);
    all[at.saturating_add_signed(by).min(all.len() - 1)]
}
