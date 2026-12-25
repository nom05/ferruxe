//! What Claude may ask for. Pure: it reads the words and touches nothing.

use serde_json::{Map, Value};

/// The longest that a `wait` waits, in seconds. Claude Code sends to the
/// background the calls that take two minutes.
pub const MAX_WAIT: u64 = 90;

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    State,
    /// For the state to be other than that of a revision.
    Wait {
        revision: u64,
        seconds: u64,
    },
}

/// The arguments of a call. Those that nobody reads are an error: a word
/// misspelt must not pass for one that is missing.
struct Args<'a> {
    map: Map<String, Value>,
    tool: &'a str,
}

impl Args<'_> {
    fn required<T>(&mut self, name: &str, value: Option<T>) -> Result<T, String> {
        value.ok_or_else(|| format!("{} needs `{name}`.", self.tool))
    }

    fn number(&mut self, name: &str) -> Result<Option<u64>, String> {
        match self.map.remove(name) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => match value.as_u64() {
                Some(n) => Ok(Some(n)),
                None => Err(format!("`{name}` must be a whole number, not negative.")),
            },
        }
    }

    fn finish(self) -> Result<(), String> {
        match self.map.keys().next() {
            None => Ok(()),
            Some(name) => Err(format!("{} has no argument `{name}`.", self.tool)),
        }
    }
}

impl Request {
    pub fn parse(tool: &str, args: Value) -> Result<Self, String> {
        let map = match args {
            Value::Object(map) => map,
            Value::Null => Map::new(),
            _ => return Err("The arguments must be an object.".into()),
        };
        let mut args = Args { map, tool };
        let request = match tool {
            "state" => Self::State,
            "wait" => {
                let revision = args.number("revision")?;
                let seconds = args.number("seconds")?.unwrap_or(MAX_WAIT);
                Self::Wait {
                    revision: args.required("revision", revision)?,
                    seconds: seconds.min(MAX_WAIT),
                }
            }
            _ => return Err(format!("There is no tool `{tool}`.")),
        };
        args.finish()?;
        Ok(request)
    }
}
