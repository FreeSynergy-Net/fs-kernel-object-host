//! A stored object as a record of the words, and back.
//!
//! Pattern: Adapter (`StoredObject` <-> `Stored`) - the values of a record are the content of the object (field name -> texts), the
//! trash is the index field `trashed`, the revision is the `rev` of the object. Deviation: none.

use std::collections::BTreeSet;

use fs_objects::{ObjectId, StoredObject};
use fs_record_words::{Fields, Stored};
use serde_json::{Map, Value};

/// The index field that puts a record in the trash (written ONCE here; a read leaves such records out unless it asks for the trash).
pub(crate) const TRASHED: &str = "trashed";
const YES: &str = "true";

/// The index field of a part: the record it belongs to. A part is reached only through that record (written ONCE here).
pub(crate) const PART_OF: &str = "part_of";

/// The index field of a parent: the ids of the parts an update dropped (their old images stay for undo until the parent is purged).
pub(crate) const DROPPED: &str = "dropped_parts";

/// The record id as text: the URN of the object id.
pub(crate) fn record_id(id: ObjectId) -> String {
    format!("urn:uuid:{id}")
}

/// The object id of a record id; `None`: it is no object id.
pub(crate) fn object_id(record: &str) -> Option<ObjectId> {
    record.parse().ok()
}

/// The values of the content, field by field; anything that is not a list of texts is not a field value.
pub(crate) fn fields_of(content: &Value) -> Fields {
    let mut fields = Fields::new();
    if let Some(map) = content.as_object() {
        for (name, value) in map {
            let texts = value
                .as_array()
                .map(|all| {
                    all.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            fields.insert(name.clone(), texts);
        }
    }
    fields
}

/// The content that holds `fields`.
pub(crate) fn content_of(fields: &Fields) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(name, texts)| (name.clone(), Value::from(texts.clone())))
            .collect::<Map<_, _>>(),
    )
}

pub(crate) fn is_trashed(object: &StoredObject) -> bool {
    object
        .index
        .get(TRASHED)
        .is_some_and(|values| values.iter().any(|v| v == YES))
}

/// The object with its trash mark set or cleared.
pub(crate) fn trashing(mut object: StoredObject, to: bool) -> StoredObject {
    if to {
        object.index.insert(TRASHED.into(), vec![YES.into()]);
    } else {
        object.index.remove(TRASHED);
    }
    object
}

/// `object` as the words read it; `anchor` says whether it is the store owner's own record.
pub(crate) fn stored_of(object: &StoredObject, anchor: bool) -> Stored {
    let mut stored = Stored::new(
        &record_id(object.envelope.id),
        &object.rev.to_string(),
        fields_of(&object.content),
    );
    stored.trashed = is_trashed(object);
    stored.anchor = anchor;
    stored
}

/// The types a unit may touch: the kind itself and the kinds its owned parts point at.
pub(crate) fn types_of(own: &str, targets: impl IntoIterator<Item = String>) -> BTreeSet<String> {
    std::iter::once(own.to_owned())
        .chain(targets.into_iter().filter(|t| !t.is_empty()))
        .collect()
}
