//! Which fields of which kinds are text values, by the type name.
//!
//! Pattern: Registry (built once from the sheet, asked by type name and field name). Deviation: none.

use std::collections::BTreeMap;

use super::{TextKind, TextLimits};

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

/// Pattern: Registry - the text fields of every hosted kind, by the type name.
#[derive(Clone, Debug, Default)]
pub struct TextFields {
    by_type: BTreeMap<String, Vec<TextField>>,
}

impl TextFields {
    /// The registry of `fields` (as the sheet reader lists them).
    #[must_use]
    pub fn of(fields: Vec<TextField>) -> Self {
        let mut out = Self::default();
        for field in fields {
            out.by_type
                .entry(field.object.clone())
                .or_default()
                .push(field);
        }
        out
    }

    /// The text fields of the type `object` (none for a kind without any).
    #[must_use]
    pub fn of_type(&self, object: &str) -> &[TextField] {
        self.by_type.get(object).map_or(&[], Vec::as_slice)
    }

    /// The text field `field` of the type `object`, when it is one.
    #[must_use]
    pub fn find(&self, object: &str, field: &str) -> Option<&TextField> {
        self.of_type(object).iter().find(|f| f.field == field)
    }
}
