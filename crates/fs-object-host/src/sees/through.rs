//! `through = "<field>"`: this record is seen by whoever sees the record its field points at (a Message by its Conversation).
//!
//! Pattern: Strategy object of [`SeesSource`] + Composite (the rule of the target is asked, the same function, one hop deeper). A data cycle
//! (A.context -> B -> A) ends at the hop floor as UNSEEN, never as an error with detail (S3). Deviation: none.

use async_trait::async_trait;
use fs_objects::StoredObject;

use super::source::{Grant, GrantKind, Look, SeesSource};
use crate::map::fields_of;

/// The rule of the record a reference field points at.
pub struct Through {
    field: String,
}

impl Through {
    pub(crate) fn of(field: &str) -> Self {
        Self {
            field: field.into(),
        }
    }
}

#[async_trait(?Send)]
impl SeesSource for Through {
    async fn admits(&self, look: Look<'_>, record: &StoredObject) -> bool {
        let Some(deeper) = look.deeper() else {
            return false;
        };
        let targets = fields_of(&record.content)
            .remove(&self.field)
            .unwrap_or_default();
        for id in targets {
            let Some(target) = look.session.load(look.store, &id).await else {
                continue;
            };
            if look.sees.allows_at(deeper, &target).await {
                return true;
            }
        }
        false
    }

    async fn names_others(&self, look: Look<'_>, record: &StoredObject, owner: &str) -> bool {
        let Some(deeper) = look.deeper() else {
            return true;
        };
        let targets = fields_of(&record.content)
            .remove(&self.field)
            .unwrap_or_default();
        for id in targets {
            let Some(target) = look.session.load(look.store, &id).await else {
                continue;
            };
            // the record it follows belongs to someone else, or itself names someone else
            if look.sees.owner_of(&target) != owner
                || look.sees.names_others_at(deeper, &target, owner).await
            {
                return true;
            }
        }
        false
    }

    fn grants(&self) -> Vec<Grant> {
        vec![Grant::new(&self.field, GrantKind::Record)]
    }
}
