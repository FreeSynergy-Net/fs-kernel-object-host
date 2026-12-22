//! The two things a guarded host holds beside its store: the rules of who sees what and the ceilings of what an AI may do.
//!
//! Pattern: Parameter Object - handed in once at start ([`crate::ObjectHost::start_policed`]); a host started without one serves as it
//! did before this existed (the library seam for hybrid modules that have no sheet policy yet). The service that reads a sheet ALWAYS
//! makes one, so a sheet with no `sees` key is OWNER ONLY. Deviation: none.

use std::sync::Arc;

use super::{AiCeilings, Sees};

/// Pattern: Parameter Object - `sees` and `ai_access` of one host.
#[derive(Clone)]
pub struct Policy {
    sees: Arc<Sees>,
    ceilings: AiCeilings,
}

impl Policy {
    /// The policy of `sees` and `ceilings`.
    #[must_use]
    pub fn new(sees: Sees, ceilings: AiCeilings) -> Self {
        Self {
            sees: Arc::new(sees),
            ceilings,
        }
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
