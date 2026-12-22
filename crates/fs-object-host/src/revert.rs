//! Taking a change back.
//!
//! Pattern: Compensating Transaction - `revert_by` of the store takes the whole unit back; nothing here knows what the change was.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, ClearedRevert, Refusal, StepRef, kinds};
use fs_kernel_service_kit::change::{Seen, change_ref};
use fs_kernel_types::PersonRef;
use fs_objects::{ActivityId, Outcome, Store};

use crate::by::by_of;
use crate::failure::of_error;
use crate::map::record_id;

pub(crate) async fn reverted(
    store: &dyn Store,
    cleared: &ClearedRevert<'_>,
    step: &StepRef,
    owner: &PersonRef,
) -> Result<Applied, Refusal> {
    let unknown = || Refusal::saying(&kinds::UNKNOWN_CHANGE, "unknown-change");
    let id: ActivityId = cleared.change().parse().map_err(|_| unknown())?;
    let by = by_of(
        cleared.cx(),
        owner,
        Some((step, cleared.change().as_bytes())),
    );
    match store.revert_by(id, &by).await.map_err(|e| of_error(&e))? {
        Outcome::Done(done) => {
            let seen = Seen {
                object: record_id(done.head.object),
                undoes: Some(id.as_uuid().as_u128()),
            };
            let mut applied = Applied::default();
            applied.record.clone_from(&seen.object);
            "change-reverted".clone_into(&mut applied.text);
            applied.change = Some(change_ref(&done.head, &seen));
            Ok(applied)
        }
        Outcome::NotRevertible(_) => Err(Refusal::saying(&kinds::NOT_REVERTIBLE, "not-revertible")),
        Outcome::Conflict { .. } => Err(Refusal::saying(&kinds::CONFLICT, "the record changed")),
        Outcome::StepReused { .. } => Err(Refusal::saying(&kinds::STEP_REUSED, "step-reused")),
        _ => Err(unknown()),
    }
}
