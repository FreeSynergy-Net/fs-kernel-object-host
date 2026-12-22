//! The stamped fields of a history entry: `at` and `by` are made by the host, never taken from an argument.
//!
//! Pattern: Decorator over the create of a record (the unit stamps what the base kind `history-entry` says is the host's). `at` is the time of
//! the stamp of the command that runs (the door's clock, not the caller's), `by` is who sent it: the person at their own connection, or
//! the AI actor for an AI (an AI is stamped as the AI, never in a person's name). A value the native passes for either is dropped. A record of
//! a history kind made by anything but a native word (no stamp) is refused. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use std::sync::Arc;

use fs_record_words::Fields;

use super::HostUnit;

/// The names of the stamped fields of the base kind.
const AT: &str = "at";
const BY: &str = "by";

/// The native word that runs on a unit and the time of the stamp of its command.
#[derive(Clone)]
pub(crate) struct Running {
    pub(crate) word: Arc<str>,
    pub(crate) at: fs_kernel_types::Utc,
}

impl HostUnit {
    /// The same floor for the part list of an owner: a write whose plan changes or drops a part of a history kind is refused.
    ///
    /// # Errors
    /// `forbidden` `history-append-only`.
    pub(super) fn append_only_plan(&self) -> Result<(), Refusal> {
        match &self.plan {
            Some(plan) if plan.rewrites(&self.facts.history) => {
                Err(Refusal::saying(&kinds::FORBIDDEN, "history-append-only"))
            }
            _ => Ok(()),
        }
    }

    /// The same floor by the TARGET record: a record of a history kind is never changed or removed, whatever kind the unit is scoped to
    /// (a history kind owned as a part of another kind passes the scope check but not this one).
    ///
    /// # Errors
    /// `forbidden` `history-append-only`: the record is of a history kind.
    pub(super) fn refuse_entry(&self, object: &fs_objects::StoredObject) -> Result<(), Refusal> {
        if self.facts.history.contains(&object.content_type) {
            return Err(Refusal::saying(&kinds::FORBIDDEN, "history-append-only"));
        }
        Ok(())
    }

    /// A history entry is APPEND-ONLY: every write that is not a create (update, trash, archive, remove, copy) of a history kind is refused,
    /// so a native cannot rewrite `at` and `by` of an entry or take one away. (Retention and forget are their own person-rooted words, later.)
    ///
    /// # Errors
    /// `forbidden` `history-append-only`: the unit is scoped to a history kind.
    pub(super) fn append_only(&self) -> Result<(), Refusal> {
        // (the unit of a kind that owns a history kind as a part is judged by the TARGET record: see `refuse_entry`)
        let history = self
            .scope
            .as_ref()
            .is_some_and(|scope| self.facts.history.contains(&scope.own));
        if history {
            return Err(Refusal::saying(&kinds::FORBIDDEN, "history-append-only"));
        }
        Ok(())
    }

    /// `fields` of a new record of the kind of type `own`: for a history kind, with `at` and `by` set by the host.
    ///
    /// # Errors
    /// `forbidden` `history-unstamped`: a record of a history kind made outside a native word (no command stamp, or no sender).
    pub(super) fn stamped(&self, own: &str, fields: &Fields) -> Result<Fields, Refusal> {
        if !self.facts.history.contains(own) {
            return Ok(fields.clone());
        }
        let unstamped = || Refusal::saying(&kinds::FORBIDDEN, "history-unstamped");
        let running = self.running.as_ref().ok_or_else(unstamped)?;
        let at = running.at.to_rfc3339().ok_or_else(unstamped)?;
        let by = self
            .guard
            .as_ref()
            .and_then(|g| g.reader().named().map(str::to_owned))
            .unwrap_or_else(|| self.by.actor.clone());
        let mut out = fields.clone();
        out.insert(AT.to_owned(), vec![at]);
        out.insert(BY.to_owned(), vec![by]);
        Ok(out)
    }
}
