//! The stable ids of sample records and of their parts.
//!
//! Pattern: Value object (a derived id) - the id of a sample is a pure function of the module, the kind, the sample name (and for a
//! part its field and place), so two starts give the same ids and a picture or a test can point at a sample.
//!
//! How: a `UUIDv5` over the names (`uuid` feature `v5`), then the version nibble is set to 7, because an `ObjectId` is a `UUIDv7` only
//! (ADR 0027) and the store refuses any other. The id is therefore a v7 in form and a hash in content: its leading bits are NOT a time,
//! so the order of ids says nothing about the order of the file.

use std::sync::Mutex;

use fs_objects::ObjectId;
use uuid::{Builder, Uuid, Variant, Version};

/// The namespace the sample ids are derived in. Fixed: changing it changes every sample id ever given out.
const NAMESPACE: &str = "urn:freesynergy.net:object-host:sample";

fn derive(names: &[&str]) -> Option<ObjectId> {
    let namespace = Uuid::new_v5(&Uuid::NAMESPACE_URL, NAMESPACE.as_bytes());
    let hashed = Uuid::new_v5(&namespace, names.join("\u{0}").as_bytes());
    let seven = Builder::from_bytes(*hashed.as_bytes())
        .with_version(Version::SortRand)
        .with_variant(Variant::RFC4122)
        .into_uuid();
    ObjectId::from_uuid(seven).ok()
}

/// The record that is being made now (its kind key and sample name).
struct Pending {
    kind: String,
    name: String,
}

/// Pattern: Value object - the unit of a sample start asks it for the id of the record (and of each part) it writes. One record at a time.
pub(crate) struct Sampling {
    module: String,
    pending: Mutex<Option<Pending>>,
}

impl Sampling {
    pub(crate) fn new(module: &str) -> Self {
        Self {
            module: module.into(),
            pending: Mutex::new(None),
        }
    }

    /// The next write is the sample `name` of the kind with the key `kind`.
    pub(crate) fn begin(&self, kind: &str, name: &str) {
        if let Ok(mut pending) = self.pending.lock() {
            *pending = Some(Pending {
                kind: kind.into(),
                name: name.into(),
            });
        }
    }

    /// The id of the record being made; `None`: no record is announced (then the store makes a fresh id).
    pub(crate) fn record_id(&self) -> Option<ObjectId> {
        let pending = self.pending.lock().ok()?;
        let now = pending.as_ref()?;
        derive(&[&self.module, &now.kind, &now.name])
    }

    /// The id of the sample person `name` of this set: derived, so it names no real account (those are random ids).
    pub(crate) fn person_id(&self, name: &str) -> Option<ObjectId> {
        derive(&[&self.module, "person", name])
    }

    /// The id of the part at `index` of `field` of the record being made.
    pub(crate) fn part_id(&self, field: &str, index: usize) -> Option<ObjectId> {
        let pending = self.pending.lock().ok()?;
        let now = pending.as_ref()?;
        derive(&[
            &self.module,
            &now.kind,
            &now.name,
            field,
            &index.to_string(),
        ])
    }
}
