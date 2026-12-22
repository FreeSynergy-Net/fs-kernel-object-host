//! The purge of a removed record and of the parts earlier updates dropped.
//!
//! Pattern: Guard - only what this unit removed, only what was a part of that parent; a lock that cannot be read refuses (fail closed).
//! Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};

use super::HostUnit;
use crate::failure::of_error;
use crate::map::{object_id, record_id};

impl HostUnit {
    /// Purge the old images of `id` (the record this unit removed) and of the parts earlier updates dropped.
    pub(super) async fn purged(&self, id: &str) -> Result<(), Refusal> {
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
    }
}
