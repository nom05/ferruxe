//! The manual of this version, for Claude.

macro_rules! chapter {
    ($name:literal) => {
        (
            $name,
            [
                include_str!(concat!("../../docs/manual/es/", $name, ".md")),
                include_str!(concat!("../../docs/manual/en/", $name, ".md")),
            ],
        )
    };
}

/// Name and text of each chapter, in Spanish and in English.
pub const CHAPTERS: [(&str, [&str; 2]); 18] = [
    chapter!("archives"),
    chapter!("claude"),
    chapter!("command-line"),
    chapter!("compare"),
    chapter!("configuration"),
    chapter!("conflicts"),
    chapter!("finder"),
    chapter!("first-steps"),
    chapter!("from-vifm"),
    chapter!("grammar"),
    chapter!("install"),
    chapter!("lists"),
    chapter!("multiplexer"),
    chapter!("operations"),
    chapter!("panes"),
    chapter!("themes"),
    chapter!("trash"),
    chapter!("troubleshooting"),
];

/// Where the languages are in each chapter.
pub const LANGS: [&str; 2] = ["es", "en"];

fn title(text: &str) -> &str {
    let first = text.lines().next().unwrap_or_default();
    first.trim_start_matches('#').trim()
}

/// A chapter or, without its name, which ones there are.
pub fn read(chapter: Option<&str>, lang: usize) -> Result<String, String> {
    let index = || {
        let lines = CHAPTERS.iter();
        let lines = lines.map(|(name, texts)| format!("- {name}: {}", title(texts[lang])));
        lines.collect::<Vec<_>>().join("\n")
    };
    let Some(wanted) = chapter else {
        return Ok(format!("Chapters:\n{}", index()));
    };
    // As the links between chapters say it.
    let wanted = wanted.trim_end_matches(".md");
    match CHAPTERS.iter().find(|(name, _)| *name == wanted) {
        Some((_, texts)) => Ok(texts[lang].to_string()),
        None => Err(format!("There is no such chapter. There are:\n{}", index())),
    }
}
