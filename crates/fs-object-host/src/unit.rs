//! The unit of work of the host: the port of the words over the object store.
//!
//! Pattern: Ports and Adapters - `HostUnit` implements `RecordUnit` over `ObjectRepository::write_by`: one batch is one
//! `write_by` (one transaction, one undo unit), the trash is the index field `trashed`, a purge is the store's delete followed by
//! `purge_object`. Deviation: the unit is made once per request from the connection (`HostUnit::new`) and is scoped to a kind only
//! when a word runs (`scoped`), because the batch of a word names no kind.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{ChangeRef, Refusal, kinds};
use fs_kernel_interfaces::object::Reply;
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, Write as StoreWrite};
use fs_record_words::{Fields, RecordUnit, ResolvedKind, Stored, Write, WriteKind};
use fs_types::BasicValue as _;

use crate::failure::{of_error, of_outcome};
use crate::map::DROPPED;
use crate::map::{
    PART_OF, content_of, fields_of, object_id, record_id, stored_of, trashing, types_of,
};
use crate::part_plan::{Entry, PartPlan};
use crate::parts::PartKinds;
use crate::store_shelf::{refuse_layer_named, refuse_shipped_row};

/// What a unit may touch while a word of ONE kind runs: the types of the kind and of its owned parts, and the field that names a record.
#[derive(Clone)]
struct Scope {
    own: String,
    types: BTreeSet<String>,
    names: Option<String>,
}

/// Pattern: Ports and Adapters - the unit of work of ONE request over the store of the module.
#[derive(Clone)]
pub struct HostUnit {
    store: Arc<dyn Store>,
    by: By,
    scope: Option<Scope>,
    /// The records this unit removed in a batch of its own: the only ones it may purge. Shared by every scoped copy.
    removed: Arc<Mutex<BTreeSet<String>>>,
    /// The composed fields of the hosted kinds: which records are parts of a parent.
    parts: Arc<PartKinds>,
    /// The part writes of the word that runs (set by the handler of a create or update that carries parts).
    plan: Option<Arc<PartPlan>>,
    /// The parts this unit has seen listed by their parent: the only parts it may read or write ("valid only together with its parent").
    opened: Arc<Mutex<BTreeSet<String>>>,
    /// The parts earlier updates dropped, by the parent this unit removed: a purge of the parent purges them too.
    dropped: Arc<Mutex<BTreeMap<String, Vec<String>>>>,
}

/// What a helper that wrote a part (or a record with its parts) answers: the id and the change to undo.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Added {
    /// The id of the part (`add_part`) or of the new record (`create_with_parts`).
    pub id: String,
    /// The one change (one undo unit) that wrote the record and its parts.
    pub change: ChangeRef,
}

impl HostUnit {
    /// The unit for the request `by` (who and from where), over `store`. It touches nothing until a word runs on a scoped copy.
    #[must_use]
    pub fn new(store: Arc<dyn Store>, by: By) -> Self {
        Self {
            store,
            by,
            scope: None,
            removed: Arc::default(),
            parts: Arc::default(),
            plan: None,
            opened: Arc::default(),
            dropped: Arc::default(),
        }
    }

    /// The same unit over the hosted kinds' composed fields: a part is then reached only through its parent, and the helpers
    /// ([`HostUnit::add_part`], [`HostUnit::set_part`], [`HostUnit::create_with_parts`]) know the part kinds.
    #[must_use]
    pub fn with_parts(mut self, parts: Arc<PartKinds>) -> Self {
        self.parts = parts;
        self
    }

    pub(crate) fn planned(&self, plan: PartPlan) -> Self {
        Self {
            plan: Some(Arc::new(plan)),
            ..self.clone()
        }
    }

    /// The same unit for the words of `kind`; the type field that names a record is the kind's.
    #[must_use]
    pub fn scoped(&self, kind: &ResolvedKind) -> Self {
        let description = kind.description();
        let targets = kind
            .owned_fields()
            .iter()
            .filter_map(|field| description.find_field(field))
            .map(|field| field.target.clone());
        Self {
            scope: Some(Scope {
                own: description.name.clone(),
                types: types_of(&description.name, targets),
                names: kind.names().map(ToString::to_string),
            }),
            ..self.clone()
        }
    }

    fn scope(&self) -> Result<&Scope, Refusal> {
        self.scope
            .as_ref()
            .ok_or_else(|| Refusal::saying(&kinds::INTERNAL, "unit-not-scoped"))
    }

    /// The object of `record` when it is a record this scope may touch; another type is `None`, as if there were none.
    async fn object(&self, record: &str) -> Result<Option<StoredObject>, Refusal> {
        let scope = self.scope()?;
        let Some(id) = object_id(record) else {
            return Ok(None);
        };
        let found = self.store.get(id).await.map_err(|e| of_error(&e))?;
        let found = found.filter(|o| scope.types.contains(&o.content_type));
        // A part is valid only together with its parent: one the parent did not list in this unit is as good as not there.
        Ok(found.filter(|o| !o.index.contains_key(PART_OF) || self.is_opened(o.envelope.id)))
    }

    fn is_opened(&self, id: ObjectId) -> bool {
        self.opened
            .lock()
            .is_ok_and(|opened| opened.contains(&record_id(id)))
    }

    /// The parts `object` lists (when it is a record of this scope's kind) may be read and written from now on.
    fn open_parts_of(&self, object: &StoredObject) {
        let Some(scope) = &self.scope else { return };
        if object.content_type != scope.own {
            return;
        }
        let fields = fields_of(&object.content);
        let listed = self
            .parts
            .of_parent(&scope.own)
            .iter()
            .flat_map(|c| fields.get(&c.field).into_iter().flatten().cloned());
        if let Ok(mut opened) = self.opened.lock() {
            opened.extend(listed);
        }
    }

    /// The parts stored under the ids `ids`, in that order (one that is gone is left out).
    ///
    /// Every object found must BE a part: of the part kind `part_type` and owned by `owner` (its `part_of`). Anything else in the list
    /// is not a part, is never written or dropped, and refuses the write (`unknown-record`).
    pub(crate) async fn parts_stored(
        &self,
        ids: &[String],
        part_type: &str,
        owner: &str,
    ) -> Result<Vec<StoredObject>, Refusal> {
        let mut out = Vec::new();
        for id in ids {
            let Some(oid) = object_id(id) else { continue };
            if let Some(object) = self.store.get(oid).await.map_err(|e| of_error(&e))? {
                let mine = object.content_type == part_type
                    && object
                        .index
                        .get(PART_OF)
                        .is_some_and(|o| o.iter().any(|v| v == owner));
                if !mine {
                    return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"));
                }
                out.push(object);
            }
        }
        Ok(out)
    }

    fn anchored(&self, id: ObjectId) -> bool {
        self.by.owner.id.canonical() == record_id(id)
    }

    fn created(&self, fields: &Fields) -> Result<StoreWrite, Refusal> {
        refuse_layer_named(fields)?;
        let scope = self.scope()?;
        let envelope = Envelope::new(&scope.own, name_of(scope, fields, &scope.own));
        let object = StoredObject::new(envelope, &scope.own, content_of(fields));
        Ok(StoreWrite::Put {
            object,
            expect: None,
        })
    }

    async fn changed(&self, write: &Write, kind: &WriteKind) -> Result<StoreWrite, Refusal> {
        let scope = self.scope()?;
        let record = write.id.as_deref().unwrap_or_default();
        let mut object = self
            .object(record)
            .await?
            .ok_or_else(|| Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"))?;
        let expect = expected(write)?;
        refuse_shipped_row(&object)?;
        match kind {
            WriteKind::Update(edit) => {
                refuse_layer_named(edit)?;
                let mut fields = fields_of(&object.content);
                fields.extend(edit.clone());
                object.envelope.name = name_of(scope, &fields, &object.envelope.name);
                object.content = content_of(&fields);
            }
            WriteKind::Trash(to) => object = trashing(object, *to),
            WriteKind::Remove => {
                if let Some(gone) = object.index.get(DROPPED) {
                    self.dropped
                        .lock()
                        .map_err(|_| Refusal::saying(&kinds::INTERNAL, "dropped-parts-unknown"))?
                        .insert(record_id(object.envelope.id), gone.clone());
                }
                return Ok(StoreWrite::Delete {
                    id: object.envelope.id,
                    expect,
                });
            }
            WriteKind::Create(_) => return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "create")),
            _ => return Err(Refusal::saying(&kinds::UNSUPPORTED, "write")),
        }
        Ok(StoreWrite::Put { object, expect })
    }

    async fn written(&self, batch: Vec<Write>) -> Result<ChangeRef, Refusal> {
        let mut writes = Vec::with_capacity(batch.len());
        let mut head = String::new();
        let mut parts = Vec::new();
        for write in &batch {
            let mut one = match &write.kind {
                WriteKind::Create(fields) => self.created(fields)?,
                kind => self.changed(write, kind).await?,
            };
            if head.is_empty() {
                // the part writes follow the record in the SAME batch: one transaction, one undo unit, the record's revision covers them
                if let (Some(plan), StoreWrite::Put { object, .. }) = (&self.plan, &mut one) {
                    parts = plan.apply(object);
                }
                head = match &one {
                    StoreWrite::Put { object, .. } => record_id(object.envelope.id),
                    StoreWrite::Delete { id, .. } => record_id(*id),
                    _ => String::new(),
                };
            }
            writes.push(one);
        }
        writes.extend(parts);
        let outcome = self
            .store
            .write_by(&self.by, writes)
            .await
            .map_err(|e| of_error(&e))?;
        let change = of_outcome(outcome, &head)?;
        self.note_removed(&batch);
        Ok(change)
    }

    /// Whether the (removed) object `part` was a part of `parent`: of a part kind of this scope's kind and owned by `parent`, as its last
    /// image in the log says. No image, or another kind or owner, is no part: it is never purged by the purge of `parent`.
    #[allow(clippy::field_reassign_with_default)] // `ActivityFilter` is non-exhaustive: it cannot be built with a literal here
    async fn was_part_of(&self, part: ObjectId, parent: ObjectId) -> Result<bool, Refusal> {
        let scope = self.scope()?;
        let types: BTreeSet<String> = self
            .parts
            .of_parent(&scope.own)
            .iter()
            .map(|c| c.part.description().name.clone())
            .collect();
        let mut filter = fs_objects::ActivityFilter::default();
        filter.object = Some(part);
        let log = self
            .store
            .activities(&filter)
            .await
            .map_err(|e| of_error(&e))?;
        let owner = record_id(parent);
        Ok(log.iter().any(|a| {
            serde_json::from_value::<fs_objects::ChangeSet>(a.payload.clone()).is_ok_and(|set| {
                [set.after, set.before].into_iter().flatten().any(|o| {
                    types.contains(&o.content_type)
                        && o.index.get(PART_OF).is_some_and(|v| v.contains(&owner))
                })
            })
        }))
    }

    fn note_removed(&self, batch: &[Write]) {
        let gone = batch
            .iter()
            .filter(|w| matches!(w.kind, WriteKind::Remove))
            .filter_map(|w| w.id.clone());
        if let Ok(mut removed) = self.removed.lock() {
            removed.extend(gone);
        }
    }

    fn was_removed(&self, record: &str) -> bool {
        self.removed
            .lock()
            .is_ok_and(|removed| removed.contains(record))
    }
}

/// The revision the writer saw, as the store counts it.
fn expected(write: &Write) -> Result<Option<u64>, Refusal> {
    write
        .expect
        .as_deref()
        .map(|text| {
            text.parse()
                .map_err(|_| Refusal::saying(&kinds::BAD_ARGUMENTS, "revision"))
        })
        .transpose()
}

/// The name of a record: the first value of the field that names the kind, else `fallback` (never empty).
fn name_of(scope: &Scope, fields: &Fields, fallback: &str) -> String {
    scope
        .names
        .as_ref()
        .and_then(|field| fields.get(field))
        .and_then(|texts| texts.first())
        .filter(|text| !text.is_empty())
        .map_or_else(|| fallback.to_owned(), Clone::clone)
}

impl RecordUnit for HostUnit {
    fn get<'a>(&'a self, id: &'a str) -> Reply<'a, Option<Stored>> {
        Box::pin(async move {
            let found = self.object(id).await?;
            if let Some(object) = &found {
                self.open_parts_of(object);
            }
            Ok(found.map(|object| stored_of(&object, self.anchored(object.envelope.id))))
        })
    }

    fn write(&self, batch: Vec<Write>) -> Reply<'_, ChangeRef> {
        Box::pin(self.written(batch))
    }

    fn purge<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.scope()?;
            // only what this very unit just removed: a purge is never a way to forget an image of another record
            if !self.was_removed(id) {
                return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "not-removed"));
            }
            let id = object_id(id)
                .ok_or_else(|| Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"))?;
            // Fail closed: a lock that cannot be read would silently leave earlier-dropped parts behind, so the purge is refused.
            let earlier = self
                .dropped
                .lock()
                .map_err(|_| Refusal::saying(&kinds::INTERNAL, "dropped-parts-unknown"))?
                .remove(&record_id(id))
                .unwrap_or_default();
            self.store
                .purge_object(id)
                .await
                .map_err(|e| of_error(&e))?;
            // the parts earlier updates dropped: their old images go with the parent, but only what WAS a part of this parent
            for part in earlier.iter().filter_map(|p| object_id(p)) {
                if self.was_part_of(part, id).await? {
                    self.store
                        .purge_object(part)
                        .await
                        .map_err(|e| of_error(&e))?;
                }
            }
            Ok(())
        })
    }
}

/// The helpers of a native word over an owned field the shared words do not write (`read_only`): the part goes in the SAME unit as its
/// parent, checked like a part of a shared write, under the parent's revision. Call them on the unit scoped to the parent's kind.
impl HostUnit {
    async fn parent_of(&self, parent: &str) -> Result<Stored, Refusal> {
        let stored = RecordUnit::get(self, parent)
            .await?
            .filter(|s| !s.trashed)
            .ok_or_else(|| Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"))?;
        Ok(stored)
    }

    fn composed_named(&self, field: &str) -> Result<crate::parts::Composed, Refusal> {
        let scope = self.scope()?;
        self.parts
            .of_parent(&scope.own)
            .iter()
            .find(|c| c.field == field)
            .cloned()
            .ok_or_else(|| Refusal::saying(&kinds::BAD_ARGUMENTS, "not-an-owned-part-field"))
    }

    /// The plan that keeps every part of `field` and sets `values` on the one entry of `at` (`None`: appends a new part with them).
    async fn field_plan(
        &self,
        parent: &Stored,
        composed: &crate::parts::Composed,
        keep: Vec<Entry>,
    ) -> Result<PartPlan, Refusal> {
        let ids = parent
            .fields
            .get(&composed.field)
            .cloned()
            .unwrap_or_default();
        let existing = self
            .parts_stored(&ids, &composed.part.description().name, &parent.id)
            .await?;
        PartPlan::empty().with_field(&self.parts, composed, &existing, keep)
    }

    fn keeping(parent: &Stored, field: &str) -> Vec<Entry> {
        parent
            .fields
            .get(field)
            .into_iter()
            .flatten()
            .map(|id| Entry {
                id: Some(id.clone()),
                values: Fields::new(),
            })
            .collect()
    }

    /// A new part with `values` at the end of `field` of the record `parent`, in one undo unit with the parent.
    ///
    /// # Errors
    /// `unknown-record`: no such parent; `bad-arguments`: `field` is no composed field, a value the part kind refuses, a field that is
    /// missing, too many parts; `conflict`: the parent changed meanwhile.
    pub async fn add_part(
        &self,
        parent: &str,
        field: &str,
        values: Fields,
    ) -> Result<Added, Refusal> {
        let composed = self.composed_named(field)?;
        let stored = self.parent_of(parent).await?;
        let mut entries = Self::keeping(&stored, field);
        entries.push(Entry { id: None, values });
        let plan = self.field_plan(&stored, &composed, entries).await?;
        let id = plan.ids(field).pop().unwrap_or_default();
        let write = Write::on(
            &stored.id,
            &stored.revision,
            WriteKind::Update(Fields::new()),
        );
        let change = self.planned(plan).written(vec![write]).await?;
        Ok(Added { id, change })
    }

    /// Set `values` on the part `part` of the record `parent`, in one undo unit with the parent. A read-only field of the part is
    /// refused (it is set when the part is made).
    ///
    /// # Errors
    /// As [`HostUnit::add_part`]; `unknown-record`: the part is not one of this parent's.
    pub async fn set_part(
        &self,
        parent: &str,
        part: &str,
        values: Fields,
    ) -> Result<ChangeRef, Refusal> {
        let stored = self.parent_of(parent).await?;
        let scope = self.scope()?;
        let composed = self
            .parts
            .of_parent(&scope.own)
            .iter()
            .find(|c| {
                stored
                    .fields
                    .get(&c.field)
                    .is_some_and(|ids| ids.iter().any(|id| id == part))
            })
            .cloned()
            .ok_or_else(|| Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"))?;
        let mut entries = Self::keeping(&stored, &composed.field);
        for entry in &mut entries {
            if entry.id.as_deref() == Some(part) {
                entry.values.clone_from(&values);
            }
        }
        let plan = self.field_plan(&stored, &composed, entries).await?;
        let write = Write::on(
            &stored.id,
            &stored.revision,
            WriteKind::Update(Fields::new()),
        );
        self.planned(plan).written(vec![write]).await
    }

    /// A new record with `fields` and its parts (`parts`: the owned field and the values of each part, in order), in ONE undo unit.
    ///
    /// # Errors
    /// As [`HostUnit::add_part`].
    pub async fn create_with_parts(
        &self,
        fields: Fields,
        parts: Vec<(String, Fields)>,
    ) -> Result<Added, Refusal> {
        let own = self.scope()?.own.clone();
        let mut plan = PartPlan::empty();
        for composed in self.parts.of_parent(&own) {
            let entries: Vec<Entry> = parts
                .iter()
                .filter(|(field, _)| *field == composed.field)
                .map(|(_, values)| Entry {
                    id: None,
                    values: values.clone(),
                })
                .collect();
            if entries.is_empty() && !composed.required {
                continue;
            }
            plan = plan.with_field(&self.parts, composed, &[], entries)?;
        }
        if parts
            .iter()
            .any(|(field, _)| !self.parts.of_parent(&own).iter().any(|c| c.field == *field))
        {
            return Err(Refusal::saying(
                &kinds::BAD_ARGUMENTS,
                "not-an-owned-part-field",
            ));
        }
        let change = self
            .planned(plan)
            .written(vec![Write::create(fields)])
            .await?;
        Ok(Added {
            id: change.object.clone(),
            change,
        })
    }
}

#[cfg(test)]
mod tests {
    //! The one row that needs the private state of the unit: a poisoned `dropped` lock refuses the purge (fail closed).
    use super::*;

    #[test]
    fn a_poisoned_dropped_lock_refuses_the_purge() {
        let store: Arc<dyn Store> = Arc::new(
            futures_executor::block_on(fs_objects::TursoStore::open_in_memory()).expect("a store"),
        );
        let by = By::new(
            "test",
            fs_types::PersonRef {
                id: fs_types::Reference::parse(&format!("urn:uuid:{}", ObjectId::new())).unwrap(),
                art: fs_types::PersonArt::Person,
                abzug: None,
            },
        );
        let kind = ResolvedKind::new(fs_types::TypeDescription::new(
            "Note", "notes", "as2:Note", "Note",
        ));
        let unit = HostUnit::new(store, by).scoped(&kind);
        let id = record_id(ObjectId::new());
        unit.removed.lock().unwrap().insert(id.clone());
        let held = Arc::clone(&unit.dropped);
        let _ = std::thread::spawn(move || {
            let _guard = held.lock().unwrap();
            panic!("poison the lock");
        })
        .join();
        let refused = futures_executor::block_on(RecordUnit::purge(&unit, &id))
            .expect_err("the purge is refused, nothing is purged");
        assert_eq!(refused.status().code(), 500);
    }
}
