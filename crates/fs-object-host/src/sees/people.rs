//! The sources that name people: `via` (a reference field names people or groups) and `group` (it names groups).
//!
//! Pattern: Strategy objects of [`SeesSource`], ONE struct with two makers (`group` is `via` minus the direct match: an extension, not a
//! copy). `via = "seats.player"` goes ONE level into an owned part (W-1). Membership is asked of the `GroupRights` port, never read raw,
//! and an AI is never asked (S4). Deviation: none.

use async_trait::async_trait;
use fs_objects::StoredObject;

use super::source::{Grant, GrantKind, Look, SeesSource};
use crate::map::fields_of;

/// The people or groups a field of the record (or of its owned parts) names.
pub struct People {
    field: String,
    /// The field of each owned part, when the rule is `<owned field>.<part field>` (one hop, W-1).
    part: Option<String>,
    /// Whether a value equal to the reader counts (`via`) or only a group they belong to (`group`).
    direct: bool,
}

impl People {
    /// `via = "<field>"` or `via = "<owned field>.<part field>"`.
    pub(crate) fn via(path: &str) -> Self {
        Self::of(path, true)
    }

    /// `group = "<field>"`.
    pub(crate) fn group(path: &str) -> Self {
        Self::of(path, false)
    }

    fn of(path: &str, direct: bool) -> Self {
        let (field, part) = match path.split_once('.') {
            Some((field, part)) => (field, Some(part.to_owned())),
            None => (path, None),
        };
        Self {
            field: field.into(),
            part,
            direct,
        }
    }

    async fn named(&self, look: Look<'_>, record: &StoredObject) -> Vec<String> {
        let values = fields_of(&record.content)
            .remove(&self.field)
            .unwrap_or_default();
        let Some(part_field) = &self.part else {
            return values;
        };
        let mut named = Vec::new();
        for id in values {
            if let Some(part) = look.session.load(look.store, &id).await {
                named.extend(
                    fields_of(&part.content)
                        .remove(part_field)
                        .unwrap_or_default(),
                );
            }
        }
        named
    }
}

#[async_trait(?Send)]
impl SeesSource for People {
    async fn admits(&self, look: Look<'_>, record: &StoredObject) -> bool {
        let Some(person) = look.reader.named() else {
            return false;
        };
        let ai = look.reader.seat() == super::Seat::Ai;
        for value in self.named(look, record).await {
            if self.direct && value == person {
                return true;
            }
            if !ai && look.sees.groups().is_member(&value, person).await {
                return true;
            }
        }
        false
    }

    async fn names_others(&self, look: Look<'_>, record: &StoredObject, owner: &str) -> bool {
        self.named(look, record).await.iter().any(|v| v != owner)
    }

    fn grants(&self) -> Vec<Grant> {
        let kind = if self.part.is_some() {
            GrantKind::Part
        } else {
            GrantKind::People
        };
        vec![Grant::new(&self.field, kind)]
    }
}
