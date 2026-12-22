//! INTERIM: removed when fs-kernel-types 0.2.3 + interfaces 0.8.5 are indexed (C1, C6).
//!
//! Pattern: Tolerant Reader. The words `line` / `prose` are not yet words of `fs-kernel-types` (`BasicType::from_word`), nor of the forms'
//! `Art::allowed_basics`; the host reads them here, as the basic type of ONE language, and lists the text fields of the emitted
//! `commands.json` with the ceilings on the field. Everything in this file is deleted when the words are released; nothing else in the
//! host names them. Deviation: none.

use fs_types::BasicType;
use serde_json::Value;

use super::{TextField, TextKind, TextLimits};
use crate::JsonSheet;

/// The kind of a sheet word (`line`, `prose`); `None` for every other word.
#[must_use]
pub fn kind_of_word(word: &str) -> Option<TextKind> {
    match word {
        "line" => Some(TextKind::Line),
        "prose" => Some(TextKind::Prose),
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
    #[must_use]
    pub fn text_fields(&self) -> Vec<TextField> {
        let Ok(sheet) = serde_json::from_str::<Value>(&self.commands) else {
            return Vec::new();
        };
        let number = |field: &Value, key: &str| {
            field
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
        };
        let text = |v: &Value, key: &str| {
            v.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let mut out = Vec::new();
        for kind in sheet
            .get("kinds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            for field in kind
                .get("fields")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let Some(text_kind) = kind_of_word(&text(field, "basic")) else {
                    continue;
                };
                out.push(TextField {
                    object: text(kind, "object"),
                    field: text(field, "name"),
                    kind: text_kind,
                    limits: TextLimits::of(text_kind).asking(
                        text_kind,
                        number(field, "max_languages"),
                        number(field, "max_value_bytes"),
                        number(field, "max_total_bytes"),
                    ),
                });
            }
        }
        out
    }
}
