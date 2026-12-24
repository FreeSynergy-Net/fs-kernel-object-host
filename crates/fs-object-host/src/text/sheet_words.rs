//! The sheet words `line` / `prose` read as the types crate names them (`BasicType::Line`, `BasicType::Prose`).
//!
//! Pattern: Adapter - the sheet speaks `line` / `prose` (one text in every language); the host checks ONE language at a time as a
//! plain `Text` / `MultilineText`. Everything that maps a sheet word to a text kind stands here; nothing else in the host names them.
//! Deviation: none.

use fs_kernel_types::BasicType;

use super::{TextField, TextKind, TextLimits};
use crate::limits::reason;
use crate::sheet::count_of;
use crate::start::problem;
use crate::{JsonSheet, StartProblem};

/// The kind of a sheet word (`line`, `prose`); `None` for every other word.
#[must_use]
pub fn kind_of_word(word: &str) -> Option<TextKind> {
    match BasicType::from_word(word)? {
        BasicType::Line => Some(TextKind::Line),
        BasicType::Prose => Some(TextKind::Prose),
        _ => None,
    }
}

/// The basic type of a sheet word: `line` / `prose` as the type of one language, every other word as the types crate reads it.
#[must_use]
pub fn basic_of_word(word: &str) -> Option<BasicType> {
    kind_of_word(word)
        .map(TextKind::basic)
        .or_else(|| BasicType::from_word(word))
}

impl JsonSheet {
    /// The fields of the sheet whose value is a text object (`line` / `prose`), with their ceilings.
    ///
    /// # Errors
    /// [`StartProblem`] `host.sheet.text-bound-over-ceiling` (kind, field, key): `max_languages`, `max_value_bytes` or `max_total_bytes`
    /// is zero or above the floor of the code (never clamped); `host.sheet.bound-unreadable` for a count that does not fit.
    pub fn text_fields(&self) -> Result<Vec<TextField>, StartProblem> {
        let mut out = Vec::new();
        for kind in &self.catalog.kinds {
            let object = kind
                .object
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            for field in &kind.fields {
                let Some(text_kind) = kind_of_word(field.basic.word()) else {
                    continue;
                };
                let name = field.name.to_string();
                let limits = TextLimits::of(text_kind)
                    .asking(
                        text_kind,
                        count_of(field.max_languages, &object, &name, "max_languages")?,
                        count_of(field.max_value_bytes, &object, &name, "max_value_bytes")?,
                        count_of(field.max_total_bytes, &object, &name, "max_total_bytes")?,
                    )
                    .map_err(|over| {
                        problem(
                            reason::TEXT_BOUND_OVER_CEILING,
                            &object,
                            &format!("{name}: {} is 0 or above the floor of the code", over.0),
                        )
                    })?;
                out.push(TextField {
                    object: object.clone(),
                    field: name,
                    kind: text_kind,
                    limits,
                });
            }
        }
        Ok(out)
    }
}
