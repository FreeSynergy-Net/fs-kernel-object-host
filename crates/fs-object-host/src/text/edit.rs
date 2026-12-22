//! The edge parser of a text value: what a caller writes on a `line` / `prose` field, checked once.
//!
//! Pattern: Parse, don't validate (`TextEdit` is the only way in; the door's arguments `field`, `field.<tag>` and a sample's
//! `{ en = "..", de = ".." }` table both end here). Deviation: none.
//!
//! M1 every key is a BCP 47 [`Language`], an invalid tag or a case variant of one already given is refused, the detail names the key.
//! M2 the ceilings of [`TextLimits`]. M3 an empty map is refused. M7 an edit writes only the languages it carries; a language goes
//! away only by an explicit EMPTY value (`de = ""`, the argument `field.de` with no text), never by being left out.

use fs_kernel_types::{BasicValue as _, Language, TypeProblem};

use super::{TextKind, TextLimits, TextMap};

/// Why a text value is refused. The detail is a word and the key it concerns, never the text of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextRefusal {
    /// The key is no BCP 47 language tag.
    BadLanguage(String),
    /// Two keys are one tag once normalised (`de-ch` and `de-CH`), or one key is given twice.
    DuplicateLanguage(String),
    /// The value of this key breaks the rule of the text type (control character, too long, a line break in a line).
    BadValue(String),
    /// The value of this key is over the ceiling of bytes per language.
    ValueTooLarge(String),
    /// More languages than the ceiling.
    TooManyLanguages,
    /// More bytes than the ceiling for the whole map.
    TooLarge,
    /// No value at all: an empty map is no value (the field is absent instead).
    Empty,
    /// A removal of a language that is not there.
    NotThere(String),
}

impl TextRefusal {
    /// The reason word and the key, for the `bad-arguments` detail of the door and the sample start.
    #[must_use]
    pub fn detail(&self) -> String {
        match self {
            Self::BadLanguage(key) => format!("text.bad-language:{key}"),
            Self::DuplicateLanguage(key) => format!("text.duplicate-language:{key}"),
            Self::BadValue(key) => format!("text.bad-value:{key}"),
            Self::ValueTooLarge(key) => format!("text.value-too-large:{key}"),
            Self::TooManyLanguages => "text.too-many-languages".into(),
            Self::TooLarge => "text.too-large".into(),
            Self::Empty => "text.empty".into(),
            Self::NotThere(key) => format!("text.not-there:{key}"),
        }
    }
}

/// What one write says about one text field: the languages it sets and the ones it removes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    kind: TextKind,
    limits: TextLimits,
    sets: Vec<(Option<Language>, String)>,
    removes: Vec<Option<Language>>,
}

fn label(language: Option<&Language>, key: Option<&str>) -> String {
    language
        .map(Language::canonical)
        .or_else(|| key.map(str::to_owned))
        .unwrap_or_default()
}

impl TextEdit {
    /// The edit of the entries `(key, text)`: `key` `None` is the untagged value, `Some("de")` a language. An empty text removes the
    /// language (M7).
    ///
    /// # Errors
    /// [`TextRefusal`]: no entry, a bad or duplicate tag, a value the type refuses or over its ceiling.
    pub fn parse(
        kind: TextKind,
        limits: TextLimits,
        entries: &[(Option<&str>, &str)],
    ) -> Result<Self, TextRefusal> {
        if entries.is_empty() {
            return Err(TextRefusal::Empty);
        }
        let mut edit = Self {
            kind,
            limits,
            sets: Vec::new(),
            removes: Vec::new(),
        };
        for (key, text) in entries {
            let language = match key {
                Some(tag) => Some(
                    Language::parse(tag)
                        .map_err(|_| TextRefusal::BadLanguage((*tag).to_owned()))?,
                ),
                None => None,
            };
            let shown = label(language.as_ref(), *key);
            let seen = edit.sets.iter().map(|(l, _)| l).chain(edit.removes.iter());
            if seen.into_iter().any(|l| *l == language) {
                return Err(TextRefusal::DuplicateLanguage(shown));
            }
            if text.trim().is_empty() {
                edit.removes.push(language);
                continue;
            }
            let canonical = kind.canonical(text).map_err(|p: TypeProblem| {
                if p == TypeProblem::TooLong {
                    TextRefusal::ValueTooLarge(shown.clone())
                } else {
                    TextRefusal::BadValue(shown.clone())
                }
            })?;
            if canonical.len() > limits.value_bytes {
                return Err(TextRefusal::ValueTooLarge(shown));
            }
            edit.sets.push((language, canonical));
        }
        Ok(edit)
    }

    /// The edit of a TOML table `{ en = "..", de = ".." }` (a sample, or any import): the same parser as the door's arguments.
    ///
    /// # Errors
    /// [`TextRefusal`] as [`TextEdit::parse`]; a value that is no string is a bad value of its key.
    pub fn of_table(
        kind: TextKind,
        limits: TextLimits,
        table: &toml::Table,
    ) -> Result<Self, TextRefusal> {
        let mut entries = Vec::with_capacity(table.len());
        for (key, value) in table {
            let toml::Value::String(text) = value else {
                return Err(TextRefusal::BadValue(key.clone()));
            };
            entries.push((Some(key.as_str()), text.as_str()));
        }
        Self::parse(kind, limits, &entries)
    }

    /// The value after this edit, on top of what is stored (`TextMap::default()` for a create): the languages it carries change, every
    /// other language stays (M7). The result is checked as a whole: not empty (M3), within the ceilings (M2).
    ///
    /// # Errors
    /// [`TextRefusal`]: a removal of a language that is not there, an empty result, a ceiling.
    pub fn apply(&self, stored: &TextMap) -> Result<TextMap, TextRefusal> {
        let mut map = stored.clone();
        for language in &self.removes {
            if !map.remove(language.as_ref()) {
                return Err(TextRefusal::NotThere(label(language.as_ref(), None)));
            }
        }
        for (language, text) in &self.sets {
            map.set(language.clone(), text.clone());
        }
        if map.is_empty() {
            return Err(TextRefusal::Empty);
        }
        if map.entries().len() > self.limits.languages {
            return Err(TextRefusal::TooManyLanguages);
        }
        if map.total_bytes() > self.limits.total_bytes {
            return Err(TextRefusal::TooLarge);
        }
        Ok(map)
    }

    /// Which kind of text this edit is for.
    #[must_use]
    pub fn kind(&self) -> TextKind {
        self.kind
    }
}
