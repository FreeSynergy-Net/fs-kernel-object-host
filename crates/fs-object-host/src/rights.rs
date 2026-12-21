//! The rights rule of the host, found by NAME.
//!
//! Pattern: Registry lookup (`RightsCatalog`) - a sheet names its rule; an unknown or missing name is no start (fail closed, M3).
//! Deviation: none.

use fs_kernel_interfaces::module::RightsRules;
use fs_kernel_rights::RightsCatalog;
use fs_types::PersonRef;

use crate::StartProblem;
use crate::start::problem;

/// The rule a package's sheet named, made for the installation owner.
pub struct HostRights {
    rules: Box<dyn RightsRules>,
}

impl HostRights {
    /// The rule `name` of `catalog` for `owner`.
    ///
    /// # Errors
    /// [`StartProblem`]: the catalog has no such name (also an empty one).
    pub fn named(
        name: &str,
        catalog: &RightsCatalog,
        owner: &PersonRef,
    ) -> Result<Self, StartProblem> {
        catalog
            .rules(name, owner)
            .map(|rules| Self { rules })
            .map_err(|_| problem("host.start.unknown-rights", "", name))
    }

    pub(crate) fn rules(&self) -> &dyn RightsRules {
        self.rules.as_ref()
    }
}
