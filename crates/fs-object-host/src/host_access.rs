//! What the rest of the crate reads off an [`ObjectHost`]: the unit of the sample start, the kinds, the text fields, the ceilings and the parts.
//!
//! Pattern: Facade (read accessors over the host's own fields, kept out of `host.rs` so that file stays the start and the contract).
//! Deviation: none.

use std::sync::Arc;

use fs_objects::By;

use crate::sample::Sampling;
use crate::sees::Policy;
use crate::text::TextFields;
use crate::{HostUnit, HostedKind, ObjectHost, PartKinds};

impl ObjectHost {
    /// The unit of the sample start: the sample person's, over the parts of the kinds, with the stable ids of `sampling` and every row
    /// it writes marked as a sample row.
    pub(crate) fn sample_unit(&self, sampling: Arc<Sampling>) -> HostUnit {
        let by = By::new("urn:freesynergy:object-host:sample", self.owner.clone());
        HostUnit::new(Arc::clone(&self.store), by)
            .with_parts(Arc::clone(&self.parts))
            .with_texts(Arc::clone(&self.texts))
            .sampling(sampling)
    }

    /// The kinds the host serves.
    pub fn hosted(&self) -> &[HostedKind] {
        &self.kinds
    }

    /// The text fields (`line` / `prose`) of the kinds.
    pub(crate) fn text_fields(&self) -> &TextFields {
        &self.texts
    }

    /// The `ai_access` ceilings in force (`None`: the open policy of the tests).
    pub(crate) fn ceilings(&self) -> Option<&crate::sees::AiCeilings> {
        self.enforcing().map(Policy::ceilings)
    }

    /// The composed fields of the kinds.
    pub(crate) fn part_kinds(&self) -> &PartKinds {
        &self.parts
    }

    /// The policy in force: `None` only for the open policy (feature `test-support`).
    pub(crate) fn enforcing(&self) -> Option<&Policy> {
        (!self.policy.is_open()).then_some(&self.policy)
    }
}
