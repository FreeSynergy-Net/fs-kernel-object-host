//! The two words of a text field and the ceilings of its map.
//!
//! Pattern: Value object (a kind with its basic type; the ceilings are DATA of the field's sheet entry with a code floor no sheet
//! lifts). Deviation: none (the sheet words are read in `sheet_words.rs`).

use fs_kernel_types::{BasicType, BasicValue as _, MultilineText, Text, TypeProblem};

use crate::limits::{
    TEXT_LANGUAGES_DEFAULT, TEXT_LANGUAGES_HARD_MAX, TEXT_LINE_BYTES, TEXT_PROSE_BYTES,
    TEXT_TOTAL_DEFAULT, TEXT_TOTAL_HARD_MAX,
};

/// Which text object a field holds: a [`fs_kernel_types::Line`] or a [`fs_kernel_types::Prose`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKind {
    /// One line in every language (`Translated<Text>`): AS2 `nameMap`.
    Line,
    /// A longer text in every language (`Translated<MultilineText>`): AS2 `contentMap`.
    Prose,
}

impl TextKind {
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

    /// The same under what a sheet asks (`max_languages`, `max_value_bytes`, `max_total_bytes` on the field). A number of zero or above
    /// its floor is REFUSED, never clamped: the caller refuses the sheet with the key named.
    ///
    /// # Errors
    /// [`TextLimitOverCeiling`] with the sheet key that is zero or above the floor.
    pub fn asking(
        self,
        kind: TextKind,
        languages: Option<usize>,
        value_bytes: Option<usize>,
        total_bytes: Option<usize>,
    ) -> Result<Self, TextLimitOverCeiling> {
        let within = |key: &'static str, asked: Option<usize>, now: usize, floor: usize| match asked
        {
            None => Ok(now),
            Some(n) if (1..=floor).contains(&n) => Ok(n),
            Some(_) => Err(TextLimitOverCeiling(key)),
        };
        Ok(Self {
            languages: within(
                "max_languages",
                languages,
                self.languages,
                TEXT_LANGUAGES_HARD_MAX,
            )?,
            value_bytes: within(
                "max_value_bytes",
                value_bytes,
                self.value_bytes,
                kind.value_bytes(),
            )?,
            total_bytes: within(
                "max_total_bytes",
                total_bytes,
                self.total_bytes,
                TEXT_TOTAL_HARD_MAX,
            )?,
        })
    }
}

/// A text key of the sheet (the name it carries) that is zero or above the floor of the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLimitOverCeiling(pub &'static str);
