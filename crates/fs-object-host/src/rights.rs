//! The rights rule of the host, found by NAME.
//!
//! Pattern: Registry lookup (`RightsCatalog`) - a sheet names its rule; an unknown or missing name is no start (fail closed, M3).
//! Deviation: none.

use std::collections::BTreeSet;

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{Allowed, Ask, Context, Denied, HiddenReason, RightsRules};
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

impl HostRights {
    /// The same rule, with the floor of the secret fields: a field named in `secret` is hidden (sensitive) from every sender that is
    /// not a person at their own connection, whatever the named rule says (stricter yes, weaker never).
    #[must_use]
    pub fn guarding(self, secret: BTreeSet<String>) -> Self {
        Self {
            rules: Box::new(SecretFloor {
                inner: self.rules,
                secret,
            }),
        }
    }
}

/// Pattern: Decorator (`RightsRules`) - asks the named rule first and adds ONE floor: a secret field is hidden from whoever is not a
/// person in person. The field NAMES are those of the hosted kinds; a name that is secret in one kind and plain in another is hidden in
/// both (fail closed).
struct SecretFloor {
    inner: Box<dyn RightsRules>,
    secret: BTreeSet<String>,
}

impl Decide<Ask<'_>> for SecretFloor {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, given: &Ask<'_>) -> Ruling<Allowed, Denied> {
        self.inner.decide(given)
    }
}

impl RightsRules for SecretFloor {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if self.secret.contains(field) && !crate::sees::Reading::in_person(who) {
            return Some(HiddenReason::Sensitive);
        }
        self.inner.hidden(who, record, field)
    }
}
