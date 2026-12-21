//! Who a request is, for the store.
//!
//! Pattern: Adapter (`Context` -> `By`) - the actor is the system user of the connection, the origin is what the program claimed, the
//! owner is the installation owner (a new record belongs to it). A step of a run makes the unit repeat-safe.

use fs_kernel_interfaces::module::{Caller, Context, StepRef};
use fs_objects::{By, Origin};
use fs_types::PersonRef;

/// The actor text of a connection; a context that is no connection has none.
fn actor_of(cx: &Context) -> String {
    match cx.caller() {
        Caller::Connection { system_id, .. } => format!("urn:freesynergy:os-user:{system_id}"),
        _ => String::from("urn:freesynergy:no-connection"),
    }
}

/// The `By` of the request of `cx` for the store of `owner`; `step` is the step of a run, with the bytes that name the request.
pub(crate) fn by_of(cx: &Context, owner: &PersonRef, step: Option<(&StepRef, &[u8])>) -> By {
    let claimed = cx.claimed();
    let by = By::new(actor_of(cx), owner.clone()).origin(Origin::new(
        &claimed.program,
        &claimed.instance,
        &claimed.device,
    ));
    match step {
        Some((step, request)) => by.step_for(&step.run, &step.step, request),
        None => by,
    }
}
