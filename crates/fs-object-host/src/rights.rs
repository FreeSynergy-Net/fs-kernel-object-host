//! The rights rule of the host, found by NAME.
//!
//! Pattern: Registry lookup (`RightsCatalog`) - a sheet names its rule; an unknown or missing name is no start (fail closed, M3).
//! Deviation: none.

use std::collections::BTreeSet;

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, READ_COMMAND, RightsRules,
};
use fs_kernel_rights::RightsCatalog;
use fs_kernel_types::{BasicType, PersonRef};

use crate::start::problem;
use crate::{HostedKind, StartProblem};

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
    /// The same rule as it stands under `policy`: with the read link of a neighbour let through where a policy runs and a rule publishes
    /// (`published`), else unchanged.
    #[must_use]
    pub(crate) fn under(self, policy: &crate::sees::Policy) -> Self {
        if !policy.is_open() && policy.sees().publishes() {
            self.for_neighbours()
        } else {
            self
        }
    }

    /// The same rule, with the read link of a neighbour module let through the READ word: for that seat only (the door-made
    /// `fs_rpc::NeighbourMark` seat) `form.read` is yes and no field is hidden by the named rule; every other word and every other sender
    /// is the named rule. Which records the seat sees is `sees`' say (a `published` source), asked on every read path. Apply it only where
    /// a policy runs: with none, every record reads open.
    #[must_use]
    fn for_neighbours(self) -> Self {
        Self {
            rules: Box::new(NeighbourSeat { inner: self.rules }),
        }
    }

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

/// Pattern: Decorator (`RightsRules`) - for the neighbour read seat the READ word is yes and nothing is hidden by the named rule; the
/// secret floor sits outside this and still hides a `secret` field. It opens no other word: the permit of the link lists `form.read`
/// only, and this says no more than the permit.
struct NeighbourSeat {
    inner: Box<dyn RightsRules>,
}

impl Decide<Ask<'_>> for NeighbourSeat {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, given: &Ask<'_>) -> Ruling<Allowed, Denied> {
        if given.command == READ_COMMAND && crate::sees::neighbour_seat(given.who) {
            return Ruling::Yes(Allowed::new());
        }
        self.inner.decide(given)
    }
}

impl RightsRules for NeighbourSeat {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if crate::sees::neighbour_seat(who) {
            return None;
        }
        self.inner.hidden(who, record, field)
    }
}

/// The names of the fields of the basic type `secret` of every hosted kind.
pub(crate) fn secret_fields(kinds: &[HostedKind]) -> BTreeSet<String> {
    kinds
        .iter()
        .flat_map(|k| k.kind.description().fields.iter())
        .filter(|f| f.basic == BasicType::Secret)
        .map(|f| f.name.clone())
        .collect()
}
