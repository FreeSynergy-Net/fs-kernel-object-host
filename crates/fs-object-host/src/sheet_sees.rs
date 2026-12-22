//! The two sheet keys of a kind that decide who may do what with its records: `ai_access` and `sees`, read from `commands.json`.
//!
//! Pattern: Tolerant Reader (the same text the kinds come from, read as plain JSON beside the typed reader) + start check (fail closed).
//! A sheet of the OLD format (no `ai_access` in any kind) reads as `no` everywhere; in the new format every kind says it and any other
//! word is no start (`host.sheet.ai-access`). A kind with no `sees` is owner only. Deviation: none.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use crate::limits::reason;
use crate::sees::{AiAccess, AiCeilings, GroupRights, Policy, Sees, SeesLimits, rules_of};
use crate::start::problem;
use crate::{HostedKind, JsonSheet, PartKinds, StartProblem};

impl JsonSheet {
    fn root(&self) -> Result<Value, StartProblem> {
        serde_json::from_str(&self.commands)
            .map_err(|e| problem("host.sheet.json", "", &e.to_string()))
    }

    /// The `ai_access` ceiling of every hosted kind, by type name.
    ///
    /// # Errors
    /// `host.sheet.ai-access`: a word other than `no`, `read`, `write` (a bool, another case), or a kind without the key in a sheet where
    /// another kind has it.
    pub fn ai_ceilings(&self, kinds: &[HostedKind]) -> Result<AiCeilings, StartProblem> {
        let root = self.root()?;
        let entries = root.get("kinds").and_then(Value::as_array);
        let entry = |key: &str| {
            entries
                .into_iter()
                .flatten()
                .find(|e| e.get("kind").and_then(Value::as_str) == Some(key))
        };
        let new_format = entries
            .into_iter()
            .flatten()
            .any(|e| e.get("ai_access").is_some());
        let mut by_type = BTreeMap::new();
        for hosted in kinds {
            let said = entry(&hosted.key).and_then(|e| e.get("ai_access"));
            let ceiling = match (said, new_format) {
                (None, false) => AiAccess::No,
                (Some(value), _) => {
                    value.as_str().and_then(AiAccess::of_word).ok_or_else(|| {
                        problem(reason::SHEET_AI_ACCESS, &hosted.key, "no, read or write")
                    })?
                }
                (None, true) => {
                    return Err(problem(
                        reason::SHEET_AI_ACCESS,
                        &hosted.key,
                        "the key is missing",
                    ));
                }
            };
            by_type.insert(hosted.kind.description().name.clone(), ceiling);
        }
        Ok(AiCeilings::of(by_type))
    }

    /// The bounds of one `sees` decision: the sheet's `sees_limits` (`hops`, `scan`) under the floor of the code.
    #[must_use]
    pub fn sees_limits(&self) -> SeesLimits {
        let limits = self
            .root()
            .ok()
            .and_then(|root| root.get("sees_limits").cloned());
        let number = |name: &str, default: usize| {
            limits
                .as_ref()
                .and_then(|l| l.get(name))
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(default)
        };
        let base = SeesLimits::default();
        SeesLimits::new(number("hops", base.hops()), number("scan", base.scan()))
    }

    /// The whole policy of the sheet over the store of `store_owner` (a person's canonical id): the `sees` rules, the ceilings and the
    /// bounds; membership is asked of `groups` (the group module's rights; `NoGroups` until that adapter is released).
    ///
    /// # Errors
    /// `host.sheet.sees` or `host.sheet.ai-access`: see [`crate::sees`].
    pub fn policy(
        &self,
        kinds: &[HostedKind],
        parts: &PartKinds,
        store_owner: &str,
        groups: Arc<dyn GroupRights>,
    ) -> Result<Policy, StartProblem> {
        let rules = rules_of(&self.root()?, kinds, parts)?;
        let sees = Sees::new(rules, store_owner)
            .with_groups(groups)
            .with_limits(self.sees_limits());
        Ok(Policy::new(sees, self.ai_ceilings(kinds)?))
    }
}
