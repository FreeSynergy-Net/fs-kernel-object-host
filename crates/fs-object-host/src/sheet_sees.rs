//! The two sheet keys of a kind that decide who may do what with its records: `ai_access` and `sees`, read from `commands.json`.
//!
//! Pattern: Adapter over the typed catalog + start check (fail closed). A kind that says no `ai_access` reads as `no` (the default of the type
//! `AiAccess`, one place), any other word was already refused by the typed reader. A kind with no `sees` is owner only. Deviation: none.

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_module::AiAccess as CatalogAi;

use crate::limits::reason;
use crate::sees::{AiAccess, AiCeilings, GroupRights, Policy, Sees, SeesLimits, rules_of};
use crate::sheet::count_of;
use crate::start::problem;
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
    ///
    /// # Errors
    /// [`StartProblem`] `host.sheet.sees-bound-over-ceiling` (key named): `hops` or `scan` is zero or above the floor (never clamped);
    /// `host.sheet.bound-unreadable` for a count that does not fit.
    pub fn sees_limits(&self) -> Result<SeesLimits, StartProblem> {
        let base = SeesLimits::default();
        let given = self.catalog.sees_limits;
        let hops = count_of(given.and_then(|l| l.hops), "sees_limits", "", "hops")?;
        let scan = count_of(given.and_then(|l| l.scan), "sees_limits", "", "scan")?;
        SeesLimits::new(hops.unwrap_or(base.hops()), scan.unwrap_or(base.scan())).map_err(|over| {
            problem(
                reason::SEES_BOUND_OVER_CEILING,
                "sees_limits",
                &format!("{} is 0 or above the floor of the code", over.0),
            )
        })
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
            .with_limits(self.sees_limits()?);
        Ok(Policy::new(sees, self.ai_ceilings(kinds)?))
    }
}
