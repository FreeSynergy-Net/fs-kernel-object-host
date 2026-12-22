//! What a write does to the parts of a record: checked, with their ids, ready to go into the SAME unit as the record.
//!
//! Pattern: Plan (Command prepared before it runs) - built from the parts a caller sent, the part objects stored now and the limits;
//! every refusal happens while it is built, so a bad part writes nothing (all or nothing). Applying it puts the ids into the parent
//! and gives the writes of the parts; they follow the parent in the one batch. Deviation: the field checks are those of the shared
//! words (`check_typed` of the field, required, one value, read-only) written again here, because the words keep theirs private.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_objects::{Envelope, ObjectId, StoredObject, Write as StoreWrite};
use fs_record_words::Fields;
use serde_json::Value;

use crate::map::{DROPPED, PART_OF, content_of, fields_of, object_id, record_id};
use crate::parts::{Composed, PartKinds};
use crate::store_shelf::refuse_layer_named;

/// The one field the store makes itself; never written by a part list.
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
}

impl PartPlan {
    pub(crate) fn empty() -> Self {
        Self { fields: Vec::new() }
    }

    /// The field `composed` as the caller sent it: `entries` replace the whole list, in order. `existing` are the parts stored now.
    pub(crate) fn with_field(
        mut self,
        kinds: &PartKinds,
        composed: &Composed,
        existing: Vec<StoredObject>,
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
            parts.push(planned(kinds, composed, &existing, entry, &parts)?);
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
    kinds: &PartKinds,
    composed: &Composed,
    existing: &[StoredObject],
    entry: Entry,
    before: &[Planned],
) -> Result<Planned, Refusal> {
    let unknown = || Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record");
    let (id, was) = match &entry.id {
        Some(text) => {
            let id = object_id(text).ok_or_else(unknown)?;
            let was = existing
                .iter()
                .find(|o| o.envelope.id == id)
                .ok_or_else(unknown)?;
            if before.iter().any(|p| p.id == id) {
                return Err(bad("one part twice"));
            }
            (id, Some(was.clone()))
        }
        None => (ObjectId::new(), None),
    };
    refuse_layer_named(&entry.values)?;
    let description = composed.part.description();
    let mut content = was
        .as_ref()
        .map(|o| fields_of(&o.content))
        .unwrap_or_default();
    for (name, texts) in &entry.values {
        let field = description
            .find_field(name)
            .filter(|_| name != MADE_BY_THE_STORE)
            .ok_or_else(|| bad("an unknown field"))?;
        if field.read_only && was.is_some() {
            return Err(bad("read-only-field"));
        }
        if texts.len() > 1 && !field.multiple {
            return Err(bad("two values for a one-value field"));
        }
        let mut values = Vec::new();
        for text in texts {
            values.push(
                field
                    .check_typed(kinds.basic(), text)
                    .map_err(|_| bad("a value the field refuses"))?,
            );
        }
        content.insert(name.clone(), values);
    }
    for field in &description.fields {
        let has = content
            .get(&field.name)
            .is_some_and(|v| v.iter().any(|t| !t.is_empty()));
        let made = field.read_only && field.name == MADE_BY_THE_STORE;
        if field.required && !made && !has {
            return Err(bad("a required field is missing"));
        }
    }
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
