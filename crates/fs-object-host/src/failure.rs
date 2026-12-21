//! What went wrong in the store, as the refusals of the module contract.
//!
//! Pattern: Adapter (`fs_objects::Error` and `Outcome` -> `Refusal`) - one place; the detail is a word, never the text of a store.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{ChangeRef, Refusal, kinds};
use fs_kernel_service_kit::change::{Seen, change_ref, clash};
use fs_objects::{Error, Outcome};

pub(crate) fn of_error(error: &Error) -> Refusal {
    match error {
        Error::NotFound(_) => Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"),
        Error::Conflict(_) => Refusal::saying(&kinds::CONFLICT, "the record changed"),
        Error::Invalid(_) => Refusal::saying(&kinds::BAD_ARGUMENTS, "not-accepted"),
        _ => Refusal::saying(&kinds::INTERNAL, "store"),
    }
}

/// The change of a done write, or the refusal of everything else; nothing is written in that case.
pub(crate) fn of_outcome(outcome: Outcome, object: &str) -> Result<ChangeRef, Refusal> {
    let seen = Seen {
        object: object.into(),
        undoes: None,
    };
    match outcome {
        Outcome::Done(recorded) => Ok(change_ref(&recorded.head, &seen)),
        Outcome::Conflict { by, fields } => {
            let paths: Vec<String> = fields.into_iter().map(|f| f.path).collect();
            Err(clash(&by, &seen, &paths))
        }
        Outcome::StepReused { .. } => Err(Refusal::saying(&kinds::STEP_REUSED, "step-reused")),
        _ => Err(Refusal::saying(&kinds::INTERNAL, "store")),
    }
}
