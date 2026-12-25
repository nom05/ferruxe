//! What the TOML library says, in the words of the catalogs.

use crate::i18n::Text;

/// Its messages are only in English and tell apart more than it helps: they
/// are gathered by what has to be corrected. One that is not known says that
/// it is not TOML, and the line does the rest.
pub fn explain_toml(message: &str) -> Text {
    let (what, _) = message.split_once(", expected ").unwrap_or((message, ""));
    Text::new(match what {
        "duplicate key" => "toml-twice",
        "extra `=`" | "unexpected `=` in array" => "toml-equals",
        "extra comma in array" | "extra comma in inline table" => "toml-comma-extra",
        "missing comma between array elements"
        | "missing comma between key-value pairs"
        | "extra assignment between key-value pairs" => "toml-comma-missing",
        "key with no value"
        | "missing value"
        | "missing value for key"
        | "missing assignment between key-value pairs" => "toml-no-value",
        "string values must be quoted" => "toml-quotes",
        "missing escaped value" | "too few unicode value digits" => "toml-escape",
        "unclosed array" | "unclosed inline table" | "unclosed table" | "unclosed array table" => {
            "toml-unclosed"
        }
        "unexpected key or value" | "unexpected content" => "toml-extra",
        "unquoted keys cannot be empty" | "invalid unquoted key" | "invalid key-value pair" => {
            "toml-key"
        }
        "`_` may only go between digits"
        | "unexpected leading zero"
        | "radix must be lowercase"
        | "invalid fraction"
        | "invalid float" => "toml-number",
        "invalid boolean" => "toml-boolean",
        _ if what.starts_with("cannot extend value of type ") => "toml-twice",
        _ if what.starts_with("invalid ") && what.ends_with(" string") => "toml-text",
        _ if what.starts_with("invalid ") && what.ends_with(" number") => "toml-number",
        _ => "toml-other",
    })
}

#[cfg(test)]
mod tests {
    use toml::de::DeTable;

    use super::*;

    /// If the library changes its words, this tells.
    #[test]
    fn f06_the_usual_mistakes_are_recognized() {
        for (text, id) in [
            ("a = 1\na = 2", "toml-twice"),
            ("[t]\n[t]", "toml-twice"),
            ("a = 1\na.b = 2", "toml-twice"),
            ("a = [1]\na.b = 2", "toml-twice"),
            ("a = = 3", "toml-equals"),
            ("a = [b = 1]", "toml-equals"),
            ("a = [1,,2]", "toml-comma-extra"),
            ("a = {b = 1,, c = 2}", "toml-comma-extra"),
            ("a = {b = 1 c = 2}", "toml-comma-missing"),
            ("a", "toml-no-value"),
            ("a: 1", "toml-no-value"),
            ("a =", "toml-quotes"),
            ("a = ~/x", "toml-quotes"),
            ("a = \"\\q\"", "toml-escape"),
            ("a = \"\\u12\"", "toml-escape"),
            ("a = [1, 2", "toml-unclosed"),
            ("a = {b = 1", "toml-unclosed"),
            ("[t", "toml-unclosed"),
            ("[[t]", "toml-unclosed"),
            ("a = \"x\" y", "toml-extra"),
            ("= 3", "toml-key"),
            ("ñ = 1", "toml-key"),
            ("a = 01", "toml-number"),
            ("a = 1__0", "toml-number"),
            ("a = 0xZZ", "toml-number"),
            ("a = 0XFF", "toml-number"),
            ("a = 1.", "toml-number"),
            ("a = 1.2.3", "toml-number"),
            ("a = tru", "toml-boolean"),
            ("a = \"hola", "toml-text"),
            ("a = 'hola", "toml-text"),
            ("a = \"\"\"x", "toml-text"),
            ("a = 2020-13-45", "toml-other"),
        ] {
            let (_, errors) = DeTable::parse_recoverable(text);
            let first = errors.first().unwrap_or_else(|| panic!("{text}"));
            assert_eq!(explain_toml(first.message()), id.into(), "{text}: {first}");
        }
    }
}
