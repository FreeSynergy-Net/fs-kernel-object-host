//! The two words of a text field and the ceilings of its map.
//!
//! Pattern: Value object (a named word with its basic type; the ceilings are DATA of the field's sheet entry with a code floor no
//! sheet lifts). Deviation: the words `line` / `prose` are read here until `fs-kernel-types` names them in `BasicType::from_word`.

use fs_types::{BasicType, BasicValue as _, MultilineText, Text, TypeProblem};

use crate::limits::{
    TEXT_LANGUAGES_DEFAULT, TEXT_LANGUAGES_HARD_MAX, TEXT_LINE_BYTES, TEXT_PROSE_BYTES,
    TEXT_TOTAL_DEFAULT, TEXT_TOTAL_HARD_MAX,
};

/// Which text object a field holds: a [`fs_types::Line`] or a [`fs_types::Prose`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKind {
    /// One line in every language (`Translated<Text>`): AS2 `nameMap`.
    Line,
    /// A longer text in every language (`Translated<MultilineText>`): AS2 `contentMap`.
    Prose,
}

impl TextKind {
    /// The kind of a sheet word (`line`, `prose`); `None` for every other word. Edge only.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "line" => Some(Self::Line),
            "prose" => Some(Self::Prose),
            _ => None,
        }
    }

    /// The basic type one value of ONE language has (the single-language checks of the shared words read it).
    #[must_use]
    pub fn basic(self) -> BasicType {
        match self {
            Self::Line => BasicType::Text,
            Self::Prose => BasicType::MultilineText,
        }
    }

    /// The AS2 names of the plain value and of its map for this kind: (`name`, `nameMap`) or (`content`, `contentMap`).
    #[must_use]
    pub fn as2(self) -> (&'static str, &'static str) {
        match self {
            Self::Line => ("name", "nameMap"),
            Self::Prose => ("content", "contentMap"),
        }
    }

    /// One value of one language, checked and made canonical by its own type (the same checks as a plain text field).
    ///
    /// # Errors
    /// The first rule the text breaks.
    pub(crate) fn canonical(self, typed: &str) -> Result<String, TypeProblem> {
        match self {
            Self::Line => Text::parse(typed).map(|v| v.canonical()),
            Self::Prose => MultilineText::parse(typed).map(|v| v.canonical()),
        }
    }

    fn value_bytes(self) -> usize {
        match self {
            Self::Line => TEXT_LINE_BYTES,
            Self::Prose => TEXT_PROSE_BYTES,
        }
    }
}

/// The ceilings of one text field: languages per value, bytes per language value, total bytes. The sheet may lower them (and raise the
/// languages and the total up to the floor); nothing lifts the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLimits {
    /// The most languages in one value (the untagged one counts).
    pub languages: usize,
    /// The most bytes of ONE language value.
    pub value_bytes: usize,
    /// The most bytes of the whole map.
    pub total_bytes: usize,
}

impl TextLimits {
    /// The defaults of a kind (data a sheet may change).
    #[must_use]
    pub fn of(kind: TextKind) -> Self {
        Self {
            languages: TEXT_LANGUAGES_DEFAULT,
            value_bytes: kind.value_bytes(),
            total_bytes: TEXT_TOTAL_DEFAULT,
        }
    }

    /// The same under what a sheet asks (`max_languages`, `max_value_bytes`, `max_total_bytes` on the field), clamped to the floor.
    #[must_use]
    pub fn asking(
        self,
        kind: TextKind,
        languages: Option<usize>,
        value_bytes: Option<usize>,
        total_bytes: Option<usize>,
    ) -> Self {
        Self {
            languages: languages
                .unwrap_or(self.languages)
                .clamp(1, TEXT_LANGUAGES_HARD_MAX),
            value_bytes: value_bytes
                .unwrap_or(self.value_bytes)
                .clamp(1, kind.value_bytes()),
            total_bytes: total_bytes
                .unwrap_or(self.total_bytes)
                .clamp(1, TEXT_TOTAL_HARD_MAX),
        }
    }
}
