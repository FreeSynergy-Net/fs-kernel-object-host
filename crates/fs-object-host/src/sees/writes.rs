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

use super::{GrantKind, Guard, Seat, Session};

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
        let (Some(person), Some(named)) = (self.reader().person(), self.reader().named()) else {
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
                // M4: an AI never widens or narrows who sees a person's data: any change of a grant field is refused, adding AND removing,
                // on create and on update. Only a person does that.
                if self.reader().seat() == Seat::Ai {
                    let gone = was
                        .into_iter()
                        .flatten()
                        .any(|v| new.contains_key(&grant.field) && !new[&grant.field].contains(v));
                    if added.clone().next().is_some() || gone {
                        return Err(Refusal::saying(&kinds::FORBIDDEN, "ai-grant"));
                    }
                }
                for value in added {
                    match grant.kind {
                        GrantKind::People if value == person || value == named => {
                            return Err(Refusal::saying(&kinds::FORBIDDEN, "sees-self-grant"));
                        }
                        GrantKind::Reader if value != named => {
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

impl Guard {
    /// M4 for owned parts: an AI writer may not write the parts of a kind whose rule names its people through them (`via = "seats.player"`):
    /// a part IS a grant there, and only a person widens or narrows who sees.
    ///
    /// # Errors
    /// `forbidden` `ai-grant`: the writer is an AI and `kind` grants sight through its parts.
    pub(crate) fn parts_ok(&self, kind: &str) -> Result<(), Refusal> {
        let grants = self
            .sees()
            .sources_of(kind)
            .iter()
            .any(|s| s.grants().iter().any(|g| g.kind == GrantKind::Part));
        if grants && self.reader().seat() == Seat::Ai {
            return Err(Refusal::saying(&kinds::FORBIDDEN, "ai-grant"));
        }
        Ok(())
    }
}
