//! The write side of `sees`: a grant field is guarded (S2).
//!
//! Pattern: Specification over a write - changing a field that GRANTS sight (`via`, `group`, `through`, the `on` of a stay, the `who` of
//! a `self`) needs the writer to see the record (the unit already answers `NotFound` for an unseen one) AND the new target; nobody writes
//! themselves into the people of a record; a reader field names the writer and nobody else. Refused the way a missing record is
//! refused, so a write is no oracle either. Deviation: part fields named through `via = "seats.player"` are written with the parent's part
//! list and are not checked here (card).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_record_words::Fields;

use super::{GrantKind, Guard, Session};

fn missing() -> Refusal {
    Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record")
}

impl Guard {
    /// Whether a write of `new` over `old` (`None` at a create) of a record of type `kind` may stand.
    ///
    /// # Errors
    /// `unknown-record`: a record a grant field names is not there or not seen by the writer; `forbidden`: the writer puts themselves into
    /// the people of the record (`sees-self-grant`) or names another person as the reader of a `self` field (`sees-reader`).
    pub(crate) async fn grants_ok(
        &self,
        kind: &str,
        old: Option<&Fields>,
        new: &Fields,
    ) -> Result<(), Refusal> {
        let Some(person) = self.reader().person() else {
            return Err(missing());
        };
        let session = Session::default();
        for source in self.sees().sources_of(kind) {
            for grant in source.grants() {
                let was = old.and_then(|o| o.get(&grant.field));
                let added = new
                    .get(&grant.field)
                    .into_iter()
                    .flatten()
                    .filter(|v| !was.is_some_and(|w| w.contains(v)));
                for value in added {
                    match grant.kind {
                        GrantKind::People if value == person => {
                            return Err(Refusal::saying(&kinds::FORBIDDEN, "sees-self-grant"));
                        }
                        GrantKind::Reader if value != person => {
                            return Err(Refusal::saying(&kinds::FORBIDDEN, "sees-reader"));
                        }
                        GrantKind::Record => {
                            let target = session
                                .load(self.store(), value)
                                .await
                                .ok_or_else(missing)?;
                            if !self.allows(&session, &target).await {
                                return Err(missing());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}
