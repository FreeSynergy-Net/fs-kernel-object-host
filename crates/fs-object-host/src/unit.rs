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
use crate::part_plan::PartPlan;
use crate::parts::PartKinds;
use crate::sample::{Sampling, mark_sample};
use crate::sees::{Guard, Session};
use crate::store_shelf::{refuse_layer_named, refuse_shipped_row};
use crate::text::{TextFields, TextPlan};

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
    /// Set only by the sample start: the records this unit makes get stable ids and are marked as sample rows (read-only).
    sampling: Option<Arc<Sampling>>,
    /// The text fields of the hosted kinds (maps live in the record's index).
    texts: Arc<TextFields>,
    /// The text maps the word that runs sets.
    text_plan: Option<Arc<TextPlan>>,
    /// Who may see which record: set for a request of a guarded host. A record the reader does not see is as good as not there, for the
    /// shared words and for the natives alike (S1: ONE decision).
    guard: Option<Guard>,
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
            sampling: None,
            texts: Arc::default(),
            text_plan: None,
            guard: None,
        }
    }

    /// The same unit for a request whose reader the guard names: records the reader does not see are not there, and a new record is
    /// the reader's own (S6: the owner of an AI-made record is the person the AI acts for).
    #[must_use]
    pub fn with_guard(mut self, guard: Guard) -> Self {
        self.guard = Some(guard);
        self
    }

    /// The same unit for the sample start (host composition only, never a request): see [`Sampling`].
    pub(crate) fn sampling(mut self, sampling: Arc<Sampling>) -> Self {
        self.sampling = Some(sampling);
        self
    }

    pub(crate) fn sample_ids(&self) -> Option<Arc<Sampling>> {
        self.sampling.clone()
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
        // `sees`: a record the reader may not see is not there (a part is judged through its parent, which was asked first).
        if let (Some(guard), Some(object)) = (&self.guard, &found)
            && !object.index.contains_key(PART_OF)
            && !guard.allows(&Session::default(), object).await
        {
            return Ok(None);
        }
        // A part is valid only together with its parent: one the parent did not list in this unit is as good as not there.
        Ok(found.filter(|o| !o.index.contains_key(PART_OF) || self.is_opened(o.envelope.id)))
    }

    fn anchored(&self, id: ObjectId) -> bool {
        self.by.owner.id.canonical() == record_id(id)
    }

    fn created(&self, fields: &Fields) -> Result<StoreWrite, Refusal> {
        refuse_layer_named(fields)?;
        let scope = self.scope()?;
        let mut envelope = Envelope::new(&scope.own, name_of(scope, fields, &scope.own));
        if let Some(person) = self.guard.as_ref().and_then(|g| g.reader().person()) {
            envelope.attributed_to = Some(person.to_owned());
        }
        if let Some(id) = self.sampling.as_ref().and_then(|s| s.record_id()) {
            envelope.id = id;
        }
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
            self.guarded_grants(write).await?;
            let mut one = match &write.kind {
                WriteKind::Create(fields) => self.created(fields)?,
                kind => self.changed(write, kind).await?,
            };
            if head.is_empty() {
                // the part writes follow the record in the SAME batch: one transaction, one undo unit, the record's revision covers them
                if let (Some(plan), StoreWrite::Put { object, .. }) = (&self.plan, &mut one) {
                    parts = plan.apply(object);
                }
                if let (Some(plan), StoreWrite::Put { object, .. }) = (&self.text_plan, &mut one) {
                    plan.apply(object);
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
        for (at, write) in writes.iter_mut().enumerate() {
            if let StoreWrite::Put { object, .. } = write {
                self.settle_texts(object, at == 0);
            }
        }
        if self.sampling.is_some() {
            mark_sample(&mut writes);
        }
        let outcome = self
            .store
            .write_by(&self.by, writes)
            .await
            .map_err(|e| of_error(&e))?;
        let change = of_outcome(outcome, &head)?;
        self.note_removed(&batch);
        Ok(change)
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

impl RecordUnit for HostUnit {
    fn get<'a>(&'a self, id: &'a str) -> Reply<'a, Option<Stored>> {
        Box::pin(async move {
            let found = self.object(id).await?;
            if let Some(object) = &found {
                self.open_parts_of(object);
            }
            Ok(found.map(|object| {
                let mut stored = stored_of(&object, self.anchored(object.envelope.id));
                self.see_whole_texts(&object, &mut stored);
                stored
            }))
        })
    }

    fn write(&self, batch: Vec<Write>) -> Reply<'_, ChangeRef> {
        Box::pin(self.written(batch))
    }

    fn purge<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(self.purged(id))
    }
}

mod helpers;
mod texts;
use self::helpers::{expected, name_of};
mod opened;
mod purge;
#[cfg(test)]
mod tests;
