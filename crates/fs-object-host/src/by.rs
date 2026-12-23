//! Who a request is, for the store.
//!
//! Pattern: Adapter (`Context` -> `By`) - the actor is the system user of the connection, the origin is what the program claimed, the
//! owner is the installation owner (a new record belongs to it). A step of a run makes the unit repeat-safe.

use fs_kernel_interfaces::module::{Caller, Context, Initiator, StepRef};
use fs_kernel_types::PersonRef;
use fs_objects::{By, Origin};

/// The actor text of a connection; a context that is no connection has none.
pub(crate) fn actor_of(cx: &Context) -> String {
    match cx.caller() {
        // A.2: an AI never acts in a person's name: what it writes is stamped with the AI actor (so versions and activity say it).
        Caller::Connection(caller) if cx.initiator() == Initiator::Ai => {
            format!("urn:freesynergy:ai:{}", caller.id())
        }
        // The in-process caller (a run link, the kit) is no operating-system user: no os-user actor is made of it (an AI actor still is); a run's actor comes from the run mark only.
        Caller::Connection(caller) if caller.is_in_process() => {
            String::from("urn:freesynergy:no-connection")
        }
        Caller::Connection(caller) => format!("urn:freesynergy:os-user:{}", caller.id()),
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
