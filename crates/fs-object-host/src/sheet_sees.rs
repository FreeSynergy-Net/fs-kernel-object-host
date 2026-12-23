//! The two sheet keys of a kind that decide who may do what with its records: `ai_access` and `sees`, read from `commands.json`.
//!
//! Pattern: Adapter over the typed catalog + start check (fail closed). A kind that says no `ai_access` reads as `no` (the default of the type
//! `AiAccess`, one place), any other word was already refused by the typed reader. A kind with no `sees` is owner only. Deviation: none.

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_module::AiAccess as CatalogAi;

use crate::sees::{AiAccess, AiCeilings, GroupRights, Policy, Sees, SeesLimits, rules_of};
use crate::{HostedKind, JsonSheet, PartKinds, StartProblem};

impl JsonSheet {
    /// The AI ceiling of each hosted kind (`ai_access`): a kind that says nothing reads as `no` (the type's default, fail closed).
    ///
    /// # Errors
    /// None today (the typed catalog already refused any other word); kept fallible for the policy that builds on it.
    pub fn ai_ceilings(&self, kinds: &[HostedKind]) -> Result<AiCeilings, StartProblem> {
        let mut by_type = BTreeMap::new();
        for hosted in kinds {
            let ceiling = self
                .catalog
                .kinds
                .iter()
                .find(|e| e.kind.to_string() == hosted.key)
                .map_or(AiAccess::No, |e| match e.ai_access {
                    CatalogAi::Read => AiAccess::Read,
                    CatalogAi::Write => AiAccess::Write,
                    _ => AiAccess::No,
                });
            by_type.insert(hosted.kind.description().name.clone(), ceiling);
        }
        Ok(AiCeilings::of(by_type))
    }

    /// The bounds of one `sees` decision: the sheet's `sees_limits` (`hops`, `scan`) under the floor of the code.
    #[must_use]
    pub fn sees_limits(&self) -> SeesLimits {
        let base = SeesLimits::default();
        let given = self.catalog.sees_limits;
        let number = |count: Option<fs_kernel_module::LimitCount>, default: usize| {
            count
                .and_then(|n| usize::try_from(n.get()).ok())
                .unwrap_or(default)
        };
        SeesLimits::new(
            number(given.and_then(|l| l.hops), base.hops()),
            number(given.and_then(|l| l.scan), base.scan()),
        )
    }

    /// The access policy of the sheet: who sees which record (`sees`, from the typed kinds), the AI ceilings and the bounds of a decision.
    ///
    /// # Errors
    /// `host.sheet.sees`: a rule that does not fit the kinds (see `rules_of`).
    pub fn policy(
        &self,
        kinds: &[HostedKind],
        parts: &PartKinds,
        store_owner: &str,
        groups: Arc<dyn GroupRights>,
    ) -> Result<Policy, StartProblem> {
        let rules = rules_of(&self.catalog, kinds, parts)?;
        let sees = Sees::new(rules, store_owner)
            .with_groups(groups)
            .with_limits(self.sees_limits());
        Ok(Policy::new(sees, self.ai_ceilings(kinds)?))
    }
}
