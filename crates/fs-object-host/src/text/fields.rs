//! Which fields of the sheet are text values, and their ceilings.
//!
//! Pattern: Tolerant Reader (the emitted `commands.json` read as plain JSON, as `JsonSheet::part_limits` does). INTERIM: the words
//! `line` / `prose` are not yet words of `fs-kernel-types` (`BasicType::from_word`); the host maps them itself, to the basic type of ONE
//! language, until the patch of fs-kernel-types lands. Deviation: none.

use serde_json::Value;

use super::{TextKind, TextLimits};
use crate::JsonSheet;

impl JsonSheet {
    /// The fields of the sheet whose value is a text object (`line` / `prose`), with their ceilings.
    #[must_use]
    pub fn text_fields(&self) -> Vec<TextField> {
        text_fields(&self.commands)
    }
}

/// One field of the sheet whose value is a text object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextField {
    /// The type (`object`) the field belongs to.
    pub object: String,
    /// The name of the field.
    pub field: String,
    /// Line or prose.
    pub kind: TextKind,
    /// The ceilings: the defaults of the kind under the sheet's `max_languages`, `max_value_bytes`, `max_total_bytes`.
    pub limits: TextLimits,
}

/// The text fields of the text of a `commands.json`; text that is not the emitted JSON gives none (the kinds of the sheet refuse it first).
#[must_use]
pub fn text_fields(commands: &str) -> Vec<TextField> {
    let Ok(sheet) = serde_json::from_str::<Value>(commands) else {
        return Vec::new();
    };
    let number = |field: &Value, key: &str| {
        field
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
    };
    let mut out = Vec::new();
    for kind in sheet
        .get("kinds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let object = kind
            .get("object")
            .and_then(Value::as_str)
            .unwrap_or_default();
        for field in kind
            .get("fields")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let word = field
                .get("basic")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(text_kind) = TextKind::from_word(word) else {
                continue;
            };
            out.push(TextField {
                object: object.to_owned(),
                field: field
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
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
