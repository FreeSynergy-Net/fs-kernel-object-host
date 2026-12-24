//! The helpers of a native word over a `read_only` owned field (`add_part`, `set_part`, `create_with_parts`).
//!
//! Pattern: Facade over the part plan - one undo unit with the parent. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{ChangeRef, Refusal, kinds};
use fs_record_words::{Fields, RecordUnit, Stored, Write, WriteKind};

use super::{Added, HostUnit, Scope};
use crate::map::{content_of, fields_of};
use crate::part_plan::{Entry, PartPlan};
use crate::sees::Guard;
use crate::store_shelf::refuse_layer_named;
use fs_objects::{Envelope, StoredObject, Write as StoreWrite};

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
        // the other owned fields of the record keep their parts, and those count for the record too (K1b: the native words)
        let mut plan = PartPlan::empty();
        for other in self
            .parts
            .of_parent(&self.scope()?.own)
            .iter()
            .filter(|c| c.field != composed.field)
        {
            let listed = parent.fields.get(&other.field).cloned().unwrap_or_default();
            let stored = self
                .parts_tree(&self.parts, other, &listed, &parent.id, 1)
                .await?;
            plan = plan.with_stored(&stored);
        }
        // the stored parts BELOW the top level of this field stay and count too (a part kind that holds parts itself)
        let own_tree = self
            .parts_tree(&self.parts, composed, &ids, &parent.id, 1)
            .await?;
        plan.with_stored_below(&own_tree)
            .with_field(composed, &existing, keep)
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
                children: std::collections::BTreeMap::new(),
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
        entries.push(Entry {
            id: None,
            values,
            children: std::collections::BTreeMap::new(),
        });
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
        let mut plan = PartPlan::empty().deriving(self.sample_ids());
        for composed in self.parts.of_parent(&own) {
            let entries: Vec<Entry> = parts
                .iter()
                .filter(|(field, _)| *field == composed.field)
                .map(|(_, values)| Entry {
                    id: None,
                    values: values.clone(),
                    children: std::collections::BTreeMap::new(),
                })
                .collect();
            if entries.is_empty() && !composed.required {
                continue;
            }
            plan = plan.with_field(composed, &[], entries)?;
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

/// The revision the writer saw, as the store counts it.
pub(super) fn expected(write: &Write) -> Result<Option<u64>, Refusal> {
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
pub(super) fn name_of(scope: &Scope, fields: &Fields, fallback: &str) -> String {
    scope
        .names
        .as_ref()
        .and_then(|field| fields.get(field))
        .and_then(|texts| texts.first())
        .filter(|text| !text.is_empty())
        .map_or_else(|| fallback.to_owned(), Clone::clone)
}

impl HostUnit {
    /// S2: a write that changes a field granting sight needs the writer to see the new target and never writes the writer into the
    /// people of the record. The record itself was asked first (an unseen record is not there). No guard: nothing to check.
    pub(crate) async fn guarded_grants(&self, write: &Write) -> Result<(), Refusal> {
        let (Some(guard), Some(scope)) = (&self.guard, &self.scope) else {
            return Ok(());
        };
        let (WriteKind::Create(new) | WriteKind::Update(new)) = &write.kind else {
            return Ok(());
        };
        let old = match (&write.kind, write.id.as_deref()) {
            (WriteKind::Update(_), Some(id)) => {
                self.object(id).await?.map(|o| fields_of(&o.content))
            }
            _ => None,
        };
        guard.grants_ok(&scope.own, old.as_ref(), new).await
    }
}

impl HostUnit {
    pub(super) fn created(&self, fields: &Fields) -> Result<StoreWrite, Refusal> {
        refuse_layer_named(fields)?;
        let scope = self.scope()?;
        let stamped = self.stamped(&scope.own, fields)?;
        let fields = &stamped;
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

    /// The same unit for a request whose reader the guard names: records the reader does not see are not there, and a new record is
    /// the reader's own (S6: the owner of an AI-made record is the person the AI acts for).
    #[must_use]
    pub fn with_guard(mut self, guard: Guard) -> Self {
        self.guard = Some(guard);
        self
    }

    pub(super) fn note_removed(&self, batch: &[Write]) {
        let gone = batch
            .iter()
            .filter(|w| matches!(w.kind, WriteKind::Remove))
            .filter_map(|w| w.id.clone());
        if let Ok(mut removed) = self.removed.lock() {
            removed.extend(gone);
        }
    }

    pub(super) fn was_removed(&self, record: &str) -> bool {
        self.removed
            .lock()
            .is_ok_and(|removed| removed.contains(record))
    }
}
