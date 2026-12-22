//! The open start of the host, for rows and kits only (feature `test-support`).
//!
//! Pattern: Factory Method (a named start that hands in the OPEN policy; the old constructors hand in the closed one). Deviation: none.

use std::sync::Arc;

use fs_kernel_interfaces::module::Declaration;
use fs_kernel_types::{BasicValue as _, PersonRef};
use fs_objects::Store;
use fs_record_words::RecordWord;

use crate::sees::Policy;
use crate::{HostRights, HostUnit, HostedKind, Natives, ObjectHost, PartLimits, StartProblem};

impl ObjectHost {
    /// As [`ObjectHost::start`] under the OPEN policy (no rule, nothing asked of an AI): for the rows of this crate and the kits of
    /// other crates only.
    ///
    /// # Errors
    /// [`StartProblem`]: see [`ObjectHost::start`].
    #[cfg(feature = "test-support")]
    pub fn start_open(
        provider: &str,
        store: Arc<dyn Store>,
        owner: PersonRef,
        rights: HostRights,
        declared: Declaration,
        kinds: Vec<HostedKind>,
        words: &[Arc<dyn RecordWord<HostUnit>>],
    ) -> Result<Self, StartProblem> {
        let policy = Policy::open(&owner.id.canonical());
        Self::start_policed(
            provider,
            store,
            owner,
            rights,
            declared,
            kinds,
            words,
            Natives::none(),
            &PartLimits::default(),
            policy,
        )
    }

    /// As [`ObjectHost::start_composed`] under the OPEN policy: for the rows of this crate and the kits of other crates only.
    ///
    /// # Errors
    /// [`StartProblem`]: see [`ObjectHost::start_composed`].
    #[cfg(feature = "test-support")]
    #[allow(clippy::too_many_arguments)] // the parts of one start; a struct would only rename them
    pub fn start_composed_open(
        provider: &str,
        store: Arc<dyn Store>,
        owner: PersonRef,
        rights: HostRights,
        declared: Declaration,
        kinds: Vec<HostedKind>,
        words: &[Arc<dyn RecordWord<HostUnit>>],
        natives: Natives,
        limits: &PartLimits,
    ) -> Result<Self, StartProblem> {
        let policy = Policy::open(&owner.id.canonical());
        Self::start_policed(
            provider, store, owner, rights, declared, kinds, words, natives, limits, policy,
        )
    }
}
