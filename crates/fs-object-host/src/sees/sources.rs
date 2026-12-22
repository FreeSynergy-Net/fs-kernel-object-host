//! The simple sources: `self` (the one reader a field names), `shipped` (the layer every person of the instance sees).
//!
//! Pattern: Strategy objects of [`SeesSource`], each a few lines; the owner is no source (it is checked first, always). Deviation: none.

use async_trait::async_trait;
use fs_objects::StoredObject;

use super::source::{Grant, GrantKind, Look, SeesSource};
use crate::map::fields_of;
use crate::sample::SAMPLE_LAYER;
use crate::shelf::Layer;
use crate::store_shelf::LAYER_FIELD;

/// `by = "self"` + `who = "<field>"`: the person the field names, and nobody else (a read mark: only its reader).
pub struct SelfOnly {
    who: String,
}

impl SelfOnly {
    pub(crate) fn of(who: &str) -> Self {
        Self { who: who.into() }
    }
}

#[async_trait(?Send)]
impl SeesSource for SelfOnly {
    async fn admits(&self, look: Look<'_>, record: &StoredObject) -> bool {
        let Some(person) = look.reader.named() else {
            return false;
        };
        fields_of(&record.content)
            .get(&self.who)
            .is_some_and(|values| values.iter().any(|v| v == person))
    }

    async fn names_others(&self, _look: Look<'_>, record: &StoredObject, owner: &str) -> bool {
        fields_of(&record.content)
            .get(&self.who)
            .is_some_and(|values| values.iter().any(|v| v != owner))
    }

    fn grants(&self) -> Vec<Grant> {
        vec![Grant::new(&self.who, GrantKind::Reader)]
    }
}

/// `shipped`: the shipped and sample layer rows are seen by every person of the instance (S8); never writable (the layer is
/// refused by the words, not here).
pub struct Shipped;

#[async_trait(?Send)]
impl SeesSource for Shipped {
    async fn admits(&self, look: Look<'_>, record: &StoredObject) -> bool {
        look.reader.person().is_some()
            && record.index.get(LAYER_FIELD).is_some_and(|layers| {
                layers
                    .iter()
                    .any(|l| l == Layer::Shipped.index_value() || l == SAMPLE_LAYER)
            })
    }

    async fn names_others(&self, _look: Look<'_>, _record: &StoredObject, _owner: &str) -> bool {
        false
    }

    fn grants(&self) -> Vec<Grant> {
        Vec::new()
    }
}
