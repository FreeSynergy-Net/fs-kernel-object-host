//! What a write does to the parts of a record: checked, with their ids, ready to go into the SAME unit as the record.
//!
//! Pattern: Plan (Command prepared before it runs) - built from the parts a caller sent, the part objects stored now and the limits;
//! every refusal happens while it is built, so a bad part writes nothing (all or nothing). Applying it puts the ids into the parent
//! and gives the writes of the parts; they follow the parent in the one batch. Deviation: none. The field checks are the ones the shared
//! words use (`fs_record_words::{checked_fields, require_complete}`), asked here with the part kind: a part that is stored refuses a
//! read-only field (`ReadOnly::Refused`), a new part may set it once (`ReadOnly::OnceStored`, never for the parent of a generic create).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_objects::{Envelope, ObjectId, StoredObject, Write as StoreWrite};
use fs_record_words::{Fields, ReadOnly, checked_fields, require_complete};
use serde_json::Value;

use crate::map::{DROPPED, PART_OF, content_of, fields_of, object_id, record_id};
use std::sync::Arc;

use crate::parts::Composed;
use crate::sample::Sampling;
use crate::store_shelf::refuse_layer_named;

/// The one field the store makes itself; never written by a part list (the host answers it as an unknown field).
const MADE_BY_THE_STORE: &str = "id";

/// One part as a caller sent it: the id of a part that is there already (none: a new part) and the values it sets.
pub(crate) struct Entry {
    pub id: Option<String>,
    pub values: Fields,
}

fn bad(says: &'static str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, says)
}

struct Planned {
    id: ObjectId,
    /// The part as stored now; `None` for a new part.
    before: Option<StoredObject>,
    content: Fields,
}

impl Planned {
    fn changed(&self) -> bool {
        self.before
            .as_ref()
            .is_none_or(|b| fields_of(&b.content) != self.content)
    }
}

struct PlannedField {
    composed: Composed,
    parts: Vec<Planned>,
    dropped: Vec<ObjectId>,
}

/// Pattern: Plan - the part lists of one write, by composed field.
pub(crate) struct PartPlan {
    fields: Vec<PlannedField>,
    /// The sample start gives its parts stable ids; a request never does.
    sampling: Option<Arc<Sampling>>,
}

impl PartPlan {
    pub(crate) fn empty() -> Self {
        Self {
            fields: Vec::new(),
            sampling: None,
        }
    }

    /// The same plan with the part ids of `sampling` (a new part of the sample start gets its stable id).
    pub(crate) fn deriving(mut self, sampling: Option<Arc<Sampling>>) -> Self {
        self.sampling = sampling;
        self
    }

    /// The field `composed` as the caller sent it: `entries` replace the whole list, in order. `existing` are the parts stored now.
    pub(crate) fn with_field(
        mut self,
        composed: &Composed,
        existing: &[StoredObject],
        entries: Vec<Entry>,
    ) -> Result<Self, Refusal> {
        if entries.len() > composed.max {
            return Err(bad("too-many-parts"));
        }
        if entries.len() > 1 && !composed.multiple {
            return Err(bad("two values for a one-value field"));
        }
        if entries.is_empty() && composed.required {
            return Err(bad("a required field is missing"));
        }
        let mut parts: Vec<Planned> = Vec::new();
        for entry in entries {
            let derived = self.sampling.as_deref();
            parts.push(planned(composed, existing, &entry, &parts, derived)?);
        }
        let dropped = existing
            .iter()
            .map(|o| o.envelope.id)
            .filter(|id| !parts.iter().any(|p| p.id == *id))
            .collect();
        self.fields.push(PlannedField {
            composed: composed.clone(),
            parts,
            dropped,
        });
        Ok(self)
    }

    /// Whether the plan CHANGES or DROPS a part (a new one is fine) whose part kind is one of `history`: an entry is never rewritten or
    /// taken away through the list of its owner.
    pub(crate) fn rewrites(&self, history: &std::collections::BTreeSet<String>) -> bool {
        self.fields
            .iter()
            .filter(|f| history.contains(&f.composed.part.description().name))
            .any(|f| {
                !f.dropped.is_empty() || f.parts.iter().any(|p| p.before.is_some() && p.changed())
            })
    }

    /// The ids of the parts of `field` after the write, in order.
    pub(crate) fn ids(&self, field: &str) -> Vec<String> {
        self.fields
            .iter()
            .find(|f| f.composed.field == field)
            .map(|f| f.parts.iter().map(|p| record_id(p.id)).collect())
            .unwrap_or_default()
    }

    /// Put the ids of the parts into `parent` and give the writes of the parts (new, changed, dropped), to follow it in the batch.
    pub(crate) fn apply(&self, parent: &mut StoredObject) -> Vec<StoreWrite> {
        let owner = record_id(parent.envelope.id);
        let mut writes = Vec::new();
        for field in &self.fields {
            let ids: Vec<String> = field.parts.iter().map(|p| record_id(p.id)).collect();
            if let Some(content) = parent.content.as_object_mut() {
                content.insert(field.composed.field.clone(), Value::from(ids));
            }
            for part in field.parts.iter().filter(|p| p.changed()) {
                writes.push(StoreWrite::Put {
                    object: stored(&field.composed, part, &owner),
                    expect: None,
                });
            }
            if !field.dropped.is_empty() {
                // remembered on the parent: a purge of the parent purges these too (undo of the drop still works until then)
                let entry = parent.index.entry(DROPPED.into()).or_default();
                entry.extend(field.dropped.iter().map(|id| record_id(*id)));
                entry.sort();
                entry.dedup();
            }
            writes.extend(field.dropped.iter().map(|id| StoreWrite::Delete {
                id: *id,
                expect: None,
            }));
        }
        writes
    }
}

fn planned(
    composed: &Composed,
    existing: &[StoredObject],
    entry: &Entry,
    before: &[Planned],
    sampling: Option<&Sampling>,
) -> Result<Planned, Refusal> {
    let unknown = || Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record");
    let (id, was) = if let Some(text) = &entry.id {
        let id = object_id(text).ok_or_else(unknown)?;
        let was = existing
            .iter()
            .find(|o| o.envelope.id == id)
            .ok_or_else(unknown)?;
        if before.iter().any(|p| p.id == id) {
            return Err(bad("one part twice"));
        }
        (id, Some(was.clone()))
    } else {
        let derived = sampling.and_then(|s| s.part_id(&composed.field, before.len()));
        (derived.unwrap_or_default(), None)
    };
    refuse_layer_named(&entry.values)?;
    // The host's part has no `id` field a caller may name (the id is the entry's, `field[N].id`): an unknown field under every lock.
    if entry.values.contains_key(MADE_BY_THE_STORE) {
        return Err(bad("an unknown field"));
    }
    let lock = if was.is_some() {
        ReadOnly::Refused
    } else {
        ReadOnly::OnceStored
    };
    let mut content = was
        .as_ref()
        .map(|o| fields_of(&o.content))
        .unwrap_or_default();
    content.extend(checked_fields(&composed.part, &entry.values, lock)?);
    require_complete(&composed.part, &content)?;
    Ok(Planned {
        id,
        before: was,
        content,
    })
}

/// The part as the store keeps it: its own id and type, the content, and the parent it belongs to.
fn stored(composed: &Composed, part: &Planned, owner: &str) -> StoredObject {
    let kind = composed.part.description().name.clone();
    let mut object = part.before.clone().unwrap_or_else(|| {
        let name = composed
            .part
            .names()
            .and_then(|field| part.content.get(&field.to_string()))
            .and_then(|texts| texts.first())
            .filter(|text| !text.is_empty())
            .cloned()
            .unwrap_or_else(|| kind.clone());
        let mut fresh = StoredObject::new(Envelope::new(&kind, name), &kind, Value::Null);
        fresh.envelope.id = part.id;
        fresh
    });
    object.content = content_of(&part.content);
    object.index.insert(PART_OF.into(), vec![owner.to_owned()]);
    object
}

#[cfg(test)]
mod tests;
