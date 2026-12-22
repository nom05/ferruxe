//! What the user reads. The rest of the program passes [`Text`] around and
//! only who draws or prints it turns it into words, in one language.

use std::borrow::Cow;
use std::io;
use std::sync::OnceLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use crate::text::sanitize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    Es,
    #[default]
    En,
    Fr,
    Gl,
}

impl Lang {
    pub const ALL: [Self; 4] = [Self::Es, Self::En, Self::Fr, Self::Gl];

    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
            Self::Fr => "fr",
            Self::Gl => "gl",
        }
    }

    /// The one of a locale such as `es_ES.UTF-8`; English for any other.
    pub fn of_locale(locale: &str) -> Self {
        let code = locale.split(['_', '-', '.', '@']).next().unwrap_or("");
        Self::ALL
            .into_iter()
            .find(|l| l.code().eq_ignore_ascii_case(code))
            .unwrap_or_default()
    }

    /// The first variable that says something decides, as in POSIX.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|name| var(name).filter(|v| !v.is_empty()))
            .map_or(Self::default(), |v| Self::of_locale(&v))
    }

    pub fn source(self) -> &'static str {
        match self {
            Self::Es => include_str!("../../locales/es.ftl"),
            Self::En => include_str!("../../locales/en.ftl"),
            Self::Fr => include_str!("../../locales/fr.ftl"),
            Self::Gl => include_str!("../../locales/gl.ftl"),
        }
    }

    /// Its catalog, read the first time it is asked for.
    pub fn catalog(self) -> &'static Catalog {
        static ALL: [OnceLock<Catalog>; 4] = [const { OnceLock::new() }; 4];
        ALL[self as usize].get_or_init(|| Catalog::new(self))
    }
}

/// A message without its language: which one, and what goes in its gaps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    Message(&'static str, Vec<(&'static str, Arg)>),
    /// What comes from outside, such as an error of the system.
    Raw(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Text(Text),
    Number(u64),
}

impl Text {
    pub fn new(id: &'static str) -> Self {
        Self::Message(id, Vec::new())
    }

    pub fn raw(text: impl Into<String>) -> Self {
        Self::Raw(text.into())
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Arg>) -> Self {
        if let Self::Message(_, args) = &mut self {
            args.push((name, value.into()));
        }
        self
    }
}

/// So that `?` and `into` work with a bare identifier.
impl From<&'static str> for Text {
    fn from(id: &'static str) -> Self {
        Self::new(id)
    }
}

impl From<Text> for Arg {
    fn from(text: Text) -> Self {
        Self::Text(text)
    }
}

impl From<String> for Arg {
    fn from(text: String) -> Self {
        Self::Text(Text::Raw(text))
    }
}

impl From<&str> for Arg {
    fn from(text: &str) -> Self {
        Self::Text(Text::raw(text))
    }
}

impl From<Cow<'_, str>> for Arg {
    fn from(text: Cow<str>) -> Self {
        Self::Text(Text::Raw(text.into_owned()))
    }
}

impl From<char> for Arg {
    fn from(c: char) -> Self {
        Self::Text(Text::Raw(c.into()))
    }
}

impl From<usize> for Arg {
    fn from(n: usize) -> Self {
        Self::Number(n as u64)
    }
}

impl From<u64> for Arg {
    fn from(n: u64) -> Self {
        Self::Number(n)
    }
}

/// A message inside an error of the system. Its `Display` is for the logs of
/// a developer: the interface takes the message out with [`carried`].
#[derive(Debug)]
struct Carried(Text);

impl std::fmt::Display for Carried {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl std::error::Error for Carried {}

/// An error of our own where the system would give one of its.
pub fn failure(text: impl Into<Text>) -> io::Error {
    io::Error::other(Carried(text.into()))
}

pub fn carried(error: &io::Error) -> Option<&Text> {
    let inner = error.get_ref()?.downcast_ref::<Carried>()?;
    Some(&inner.0)
}

pub struct Catalog {
    lang: Lang,
    bundle: FluentBundle<FluentResource>,
}

impl Catalog {
    fn new(lang: Lang) -> Self {
        let id: LanguageIdentifier = lang.code().parse().expect("a valid code");
        let mut bundle = FluentBundle::new_concurrent(vec![id]);
        // The invisible marks around each gap would take room in a terminal.
        bundle.set_use_isolating(false);
        // A test proves that no catalog has errors; what is right still counts.
        let resource = match FluentResource::try_new(lang.source().into()) {
            Ok(resource) | Err((resource, _)) => resource,
        };
        let _ = bundle.add_resource(resource);
        Self { lang, bundle }
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// The words of a message. Everything put in its gaps is made safe.
    pub fn text(&self, text: &Text) -> String {
        match self.format(text) {
            Ok(words) => words,
            Err(id) => id.into(),
        }
    }

    /// A message without gaps.
    pub fn get(&self, id: &'static str) -> String {
        self.text(&Text::new(id))
    }

    /// An attribute of a message, with the gaps of the message.
    pub fn attribute(&self, text: &Text, name: &str) -> Option<String> {
        self.words(text, Some(name)).ok()
    }

    /// The same as `text`, telling which message is missing or wrong.
    pub fn format(&self, text: &Text) -> Result<String, &'static str> {
        self.words(text, None)
    }

    fn words(&self, text: &Text, attribute: Option<&str>) -> Result<String, &'static str> {
        let (id, args) = match text {
            Text::Raw(text) => return Ok(sanitize(text).into_owned()),
            Text::Message(id, args) => (*id, args),
        };
        let mut values = FluentArgs::with_capacity(args.len());
        for (name, arg) in args {
            values.set(
                *name,
                match arg {
                    Arg::Text(text) => FluentValue::from(self.format(text)?),
                    Arg::Number(n) => FluentValue::from(*n),
                },
            );
        }
        let message = self.bundle.get_message(id).ok_or(id)?;
        let pattern = match attribute {
            Some(name) => message.get_attribute(name).map(|a| a.value()),
            None => message.value(),
        }
        .ok_or(id)?;
        let mut errors = Vec::new();
        let words = self
            .bundle
            .format_pattern(pattern, Some(&values), &mut errors);
        if errors.is_empty() {
            Ok(words.into_owned())
        } else {
            Err(id)
        }
    }

    /// The key that chooses an option of a dialog, next to its words.
    pub fn key(&self, id: &str) -> Option<char> {
        let message = self.bundle.get_message(id)?;
        let pattern = message.get_attribute("key")?.value();
        let words = self.bundle.format_pattern(pattern, None, &mut Vec::new());
        words.chars().next()
    }
}
