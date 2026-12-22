//! The two things a guarded host holds beside its store: the rules of who sees what and the ceilings of what an AI may do.
//!
//! Pattern: Parameter Object - handed in once at start ([`crate::ObjectHost::start_policed`]). A host started WITHOUT one (the old
//! constructors) gets [`Policy::closed`]: owner-only `sees` and `ai_access = no`, so a hybrid module fails closed until it hands in its
//! own. The OPEN policy exists only behind the `test-support` feature. The service that reads a sheet ALWAYS makes one, so a sheet with no
//! `sees` key is OWNER ONLY. Deviation: none.

use std::sync::Arc;

use super::{AiCeilings, Sees};

/// Pattern: Parameter Object - `sees` and `ai_access` of one host.
#[derive(Clone)]
pub struct Policy {
    sees: Arc<Sees>,
    ceilings: AiCeilings,
    open: bool,
}

impl Policy {
    /// The policy of `sees` and `ceilings`.
    #[must_use]
    pub fn new(sees: Sees, ceilings: AiCeilings) -> Self {
        Self {
            sees: Arc::new(sees),
            ceilings,
            open: false,
        }
    }

    /// The safe default: every kind OWNER ONLY (the owner is the owner of the store), no AI access anywhere.
    #[must_use]
    pub fn closed(store_owner: &str) -> Self {
        Self::new(
            Sees::new(std::collections::BTreeMap::new(), store_owner),
            AiCeilings::default(),
        )
    }

    /// No rule at all: every record reads and every sender is asked nothing beyond the door. ONLY for the rows of this crate and the
    /// kits of other crates (feature `test-support`); a shipped host never has it.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn open(store_owner: &str) -> Self {
        let mut policy = Self::closed(store_owner);
        policy.open = true;
        policy
    }

    /// Whether this is the open policy of the tests.
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The same policy under an instance setting that LOWERS the ceilings (never raises them: A-3).
    #[must_use]
    pub fn lowered_by(mut self, lowering: Arc<dyn super::CeilingLowering>) -> Self {
        self.ceilings = self.ceilings.lowered_by(lowering);
        self
    }

    /// The rules.
    #[must_use]
    pub fn sees(&self) -> &Arc<Sees> {
        &self.sees
    }

    /// The ceilings.
    #[must_use]
    pub fn ceilings(&self) -> &AiCeilings {
        &self.ceilings
    }
}
