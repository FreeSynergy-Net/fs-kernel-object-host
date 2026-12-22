//! The floor of the write path: no word, shared or native, carries the VALUE of a `secret` field as an argument.
//!
//! Pattern: Specification (one object answers "does this command carry a secret field?"; the word handler asks it today, the wrapper
//! around every native handler asks the SAME object, so the rule stands in one place). The match is on the path SEGMENTS: `token`,
//! `token.x`, `token[0]`, `owned.token` and `owned[2].token` all name the field `token`, so a nested or structured form of the path
//! never gets round the exact-name check.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fs_kernel_interfaces::object::{CheckedName as _, KindName, Stamped};
use fs_kernel_types::BasicType;
use fs_record_words::ResolvedKind;

use crate::HostedKind;

/// The secret fields of every hosted kind, asked by the NAME of the kind a command is for.
#[derive(Clone, Default)]
pub struct SecretArgs {
    kinds: BTreeMap<String, Arc<ResolvedKind>>,
    /// Every secret field name of every kind: a command for a kind that is not known is judged against all of them (fail closed).
    all: BTreeSet<String>,
}

fn secret_names(kind: &ResolvedKind) -> impl Iterator<Item = String> + '_ {
    kind.description()
        .fields
        .iter()
        .filter(|f| f.basic == BasicType::Secret)
        .map(|f| f.name.clone())
}

fn resolves_to_secret(kind: &ResolvedKind, name: &str) -> bool {
    kind.description()
        .find_field(name)
        .is_some_and(|f| f.basic == BasicType::Secret)
}

impl SecretArgs {
    /// The floor of the hosted kinds.
    #[must_use]
    pub fn from_kinds(kinds: &[HostedKind]) -> Self {
        let mut out = Self::default();
        for k in kinds {
            out.add(&k.kind);
        }
        out
    }

    /// The floor of ONE kind (the word handler of that kind asks it).
    #[must_use]
    pub fn of_kind(kind: &Arc<ResolvedKind>) -> Self {
        let mut out = Self::default();
        out.add(kind);
        out
    }

    fn add(&mut self, kind: &Arc<ResolvedKind>) {
        self.all.extend(secret_names(kind));
        self.kinds
            .insert(kind.description().name.clone(), Arc::clone(kind));
    }

    /// Whether `path` names a secret field of the kind `kind` at any depth: resolved like the words resolve an argument (`find_field`, so an
    /// alias counts), or a segment of the path (split at `.`, `[` and `]`) is a secret field name. Every name is also judged against the secret
    /// names of ALL kinds (fail closed: an owned part's secret is reached through the parent).
    #[must_use]
    pub fn names_secret(&self, kind: &KindName, param: &str) -> bool {
        let known = self.kinds.get(kind.as_str());
        // A name is judged against the kind itself (resolved like the words resolve it) AND against the secret names of ALL kinds: a path
        // that reaches an owned part (`parts[0].pin`) names a field of ANOTHER kind. Fail closed: a plain field that shares its name with
        // the secret of another hosted kind is refused too.
        let hit = |name: &str| {
            self.all.contains(name) || known.is_some_and(|k| resolves_to_secret(k, name))
        };
        hit(param)
            || param
                .split(['.', '[', ']'])
                .filter(|s| !s.is_empty())
                .any(hit)
    }

    /// `fields` without the ones that name a secret of `kind` at any depth: the ONE guard of the history cut. An entry of a history kind
    /// (a log entry, a run step) and the view of the past versions of a record are made from this, never from a copy of the rule.
    #[must_use]
    pub fn stripped(
        &self,
        kind: &KindName,
        fields: &fs_record_words::Fields,
    ) -> fs_record_words::Fields {
        fields
            .iter()
            .filter(|(name, _)| !self.names_secret(kind, name))
            .map(|(name, values)| (name.clone(), values.clone()))
            .collect()
    }

    /// Whether the command carries an argument for a secret field of the kind it is for.
    #[must_use]
    pub fn carries(&self, kind: &KindName, sent: &Stamped) -> bool {
        sent.command()
            .what
            .args
            .iter()
            .any(|a| self.names_secret(kind, &a.path))
    }

    /// Whether the command carries one, by the kind the command itself names (the word handler of a kind asks this).
    #[must_use]
    pub fn carries_command(&self, sent: &Stamped) -> bool {
        self.carries(&sent.command().kind, sent)
    }
}

impl std::fmt::Debug for SecretArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretArgs")
            .field("kinds", &self.kinds.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}
