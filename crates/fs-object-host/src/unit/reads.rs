//! The READ helpers of a native word over records of another kind, and the birth of the anchor.
//!
//! Pattern: Facade over the store under the guard - a native asks the unit; it never holds the store. Every record passes the same
//! `sees` guard as a read through the door (a record the reader may not see is not there) and the `ai_access` ceiling of the kind
//! (an AI reads nothing of a kind under `no`). A unit WITHOUT a guard (a host with no policy) is open by design: a native on a sensitive
//! kind must assert that its host is policed. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::{BasicValue as _, CheckedName as _};
use fs_objects::{Envelope, Query, StoredObject};
use fs_record_words::{Fields, Stored};

use super::HostUnit;
use crate::failure::of_error;
use crate::map::{content_of, fields_of, is_trashed, object_id, stored_of};
use crate::sees::Session;

/// The most records one `list` page holds (a floor no caller lifts).
pub const LIST_PAGE_MAX: usize = 200;

/// A record a native reads, with its kind (a [`Stored`] carries none).
#[derive(Clone, Debug)]
pub struct HostRecord {
    /// The kind of the record.
    pub kind: KindName,
    /// The record as the words read it (`stored.trashed`, `stored.anchor`, the revision).
    pub stored: Stored,
}

/// Where the next page of a `list` starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListCursor(usize);

/// One page of a `list`.
#[derive(Clone, Debug)]
pub struct HostPage {
    /// The records of this page.
    pub records: Vec<HostRecord>,
    /// Where the next page starts; `None` at the end.
    pub next: Option<ListCursor>,
}

/// Whether a read also returns records in the trash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trashed {
    /// Only records that are not in the trash.
    Without,
    /// Records in the trash too.
    With,
}

impl HostUnit {
    async fn seen(&self, object: &StoredObject) -> bool {
        match &self.guard {
            Some(guard) => guard.allows(&Session::default(), object).await,
            None => true,
        }
    }

    /// Whether the reader may read this kind at all (the `ai_access` ceiling of the kind: an AI under `no` reads nothing of it). Fails
    /// closed: no records, no refusal text that would tell the kind exists. A unit without a guard (no policy) is open by design.
    fn may_read_kind(&self, kind: &KindName) -> bool {
        self.guard
            .as_ref()
            .is_none_or(|g| g.admits_kind(kind.as_str()))
    }

    fn record(&self, object: &StoredObject, kind: &KindName) -> HostRecord {
        HostRecord {
            kind: kind.clone(),
            stored: stored_of(object, self.anchored(object.envelope.id)),
        }
    }

    async fn of_kind(&self, kind: &KindName) -> Result<Vec<StoredObject>, Refusal> {
        if !self.may_read_kind(kind) {
            return Ok(Vec::new());
        }
        let scan = self
            .guard
            .as_ref()
            .map_or(usize::MAX, crate::sees::Guard::scan);
        let found = self
            .store
            .query(&Query::new().of_type(kind.as_str()))
            .await
            .map_err(|e| of_error(&e))?;
        let mut seen = Vec::new();
        for object in found.into_iter().take(scan) {
            if !object.index.contains_key(crate::map::PART_OF) && self.seen(&object).await {
                seen.push(object);
            }
        }
        Ok(seen)
    }

    /// The record of the store owner (the anchor) when it is of `kind` and the reader sees it; `None` when there is none yet.
    ///
    /// # Errors
    /// The store refuses.
    pub async fn anchor(&self, kind: &KindName) -> Result<Option<HostRecord>, Refusal> {
        if !self.may_read_kind(kind) {
            return Ok(None);
        }
        let Some(id) = object_id(&self.by.owner.id.canonical()) else {
            return Ok(None);
        };
        let found = self.store.get(id).await.map_err(|e| of_error(&e))?;
        let Some(object) = found.filter(|o| o.content_type == kind.as_str()) else {
            return Ok(None);
        };
        Ok(self.seen(&object).await.then(|| self.record(&object, kind)))
    }

    /// The records of `kind` whose `field` names `target` (e.g. the profiles that describe the anchor), in the order of the store.
    ///
    /// # Errors
    /// The store refuses.
    pub async fn referencing(
        &self,
        kind: &KindName,
        field: &str,
        target: &str,
        trashed: Trashed,
    ) -> Result<Vec<HostRecord>, Refusal> {
        Ok(self
            .of_kind(kind)
            .await?
            .iter()
            .filter(|o| trashed == Trashed::With || !is_trashed(o))
            .filter(|o| {
                fields_of(&o.content)
                    .get(field)
                    .is_some_and(|values| values.iter().any(|v| v == target))
            })
            .map(|o| self.record(o, kind))
            .collect())
    }

    /// One page of the records of `kind` that are not in the trash, from `from` (`None`: the start), at most `limit` (never over
    /// [`LIST_PAGE_MAX`]).
    ///
    /// # Errors
    /// The store refuses.
    pub async fn list(
        &self,
        kind: &KindName,
        from: Option<&ListCursor>,
        limit: usize,
    ) -> Result<HostPage, Refusal> {
        let all: Vec<StoredObject> = self
            .of_kind(kind)
            .await?
            .into_iter()
            .filter(|o| !is_trashed(o))
            .collect();
        let start = from.map_or(0, |c| c.0).min(all.len());
        let end = start
            .saturating_add(limit.min(LIST_PAGE_MAX))
            .min(all.len());
        Ok(HostPage {
            records: all[start..end]
                .iter()
                .map(|o| self.record(o, kind))
                .collect(),
            next: (end < all.len()).then_some(ListCursor(end)),
        })
    }

    /// The anchor of `kind`: it is there already, or it is born now with the id of the store owner (the host never creates it on
    /// its own; the module that owns the anchor kind asks for it). Idempotent; one undo unit; the owner is the person it describes.
    ///
    /// # Errors
    /// The store refuses, or the owner id is no object id.
    pub async fn ensure_anchor(
        &self,
        kind: &KindName,
        fields: &Fields,
    ) -> Result<HostRecord, Refusal> {
        if let Some(there) = self.anchor(kind).await? {
            return Ok(there);
        }
        let owner = self.by.owner.id.canonical();
        let id = object_id(&owner)
            .ok_or_else(|| Refusal::saying(&kinds::BAD_ARGUMENTS, "owner-is-no-object-id"))?;
        let name = fields
            .values()
            .find_map(|v| v.first().cloned())
            .unwrap_or_else(|| kind.as_str().to_owned());
        let mut envelope = Envelope::new(kind.as_str(), name);
        envelope.id = id;
        envelope.attributed_to = Some(owner);
        let object = StoredObject::new(envelope, kind.as_str(), content_of(fields));
        self.store
            .birth(&self.by, object)
            .await
            .map_err(|e| of_error(&e))?;
        self.anchor(kind)
            .await?
            .ok_or_else(|| Refusal::saying(&kinds::INTERNAL, "anchor-not-seen-after-birth"))
    }
}
