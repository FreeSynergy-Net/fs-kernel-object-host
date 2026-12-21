//! The unit of work of the host: the port of the words over the object store.
//!
//! Pattern: Ports and Adapters - `HostUnit` implements `RecordUnit` over `ObjectRepository::write_by`: one batch is one
//! `write_by` (one transaction, one undo unit), the trash is the index field `trashed`, a purge is the store's delete followed by
//! `purge_object`. Deviation: the unit is made once per request from the connection (`HostUnit::new`) and is scoped to a kind only
//! when a word runs (`scoped`), because the batch of a word names no kind.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{ChangeRef, Refusal, kinds};
use fs_kernel_interfaces::object::Reply;
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, Write as StoreWrite};
use fs_record_words::{Fields, RecordUnit, ResolvedKind, Stored, Write, WriteKind};
use fs_types::BasicValue as _;

use crate::failure::{of_error, of_outcome};
use crate::map::{content_of, fields_of, object_id, record_id, stored_of, trashing, types_of};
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
        }
    }

    /// The same unit for the command `key`, as the DOOR stamped it (never read from the arguments): the head of what the unit writes
    /// carries it, so a change can be named (`command_of`) and taken back by its command.
    #[must_use]
    pub fn commanded(&self, key: &str) -> Self {
        Self {
            by: self.by.clone().command(key),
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
        Ok(found.filter(|o| scope.types.contains(&o.content_type)))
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
        for write in &batch {
            let one = match &write.kind {
                WriteKind::Create(fields) => self.created(fields)?,
                kind => self.changed(write, kind).await?,
            };
            if head.is_empty() {
                head = match &one {
                    StoreWrite::Put { object, .. } => record_id(object.envelope.id),
                    StoreWrite::Delete { id, .. } => record_id(*id),
                    _ => String::new(),
                };
            }
            writes.push(one);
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
            Ok(self
                .object(id)
                .await?
                .map(|object| stored_of(&object, self.anchored(object.envelope.id))))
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
            self.store
                .purge_object(id)
                .await
                .map(|_| ())
                .map_err(|e| of_error(&e))
        })
    }
}
