//! The floor of the write path: no word, shared or native, carries the VALUE of a `secret` field as an argument.
//!
//! Pattern: Specification (one object answers "does this command carry a secret field?"; the word handler asks it today, the wrapper
//! around every native handler asks the SAME object, so the rule stands in one place). The match is on the path SEGMENTS: `token`,
//! `token.x`, `token[0]`, `owned.token` and `owned[2].token` all name the field `token`, so a nested or structured form of the path
//! never gets round the exact-name check.

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_interfaces::object::Stamped;
use fs_record_words::ResolvedKind;
use fs_types::BasicType;

/// The names of the secret fields a command must not carry.
#[derive(Clone, Default)]
pub struct SecretArgs {
    names: BTreeSet<String>,
    /// The kind itself: a name is also resolved the way the words resolve an argument (`find_field`), so any spelling the words accept
    /// for a secret field is refused here too, now or later.
    kind: Option<Arc<ResolvedKind>>,
}

impl SecretArgs {
    /// The secret fields of one hosted kind.
    #[must_use]
    pub fn of_kind(kind: &Arc<ResolvedKind>) -> Self {
        let names = kind
            .description()
            .fields
            .iter()
            .filter(|f| f.basic == BasicType::Secret)
            .map(|f| f.name.as_str().to_owned())
            .collect();
        Self {
            names,
            kind: Some(Arc::clone(kind)),
        }
    }

    /// Whether `path` names a secret field, at any depth: a segment of the path (split at `.`, `[` and `]`) is a secret field name.
    #[must_use]
    pub fn names(&self, path: &str) -> bool {
        let resolves_to_secret = |name: &str| {
            self.kind.as_ref().is_some_and(|k| {
                k.description()
                    .find_field(name)
                    .is_some_and(|f| f.basic == BasicType::Secret)
            })
        };
        resolves_to_secret(path)
            || path
                .split(['.', '[', ']'])
                .filter(|s| !s.is_empty())
                .any(|segment| self.names.contains(segment) || resolves_to_secret(segment))
    }

    /// Whether the command carries an argument for a secret field.
    #[must_use]
    pub fn carries(&self, sent: &Stamped) -> bool {
        sent.command().what.args.iter().any(|a| self.names(&a.path))
    }
}

impl std::fmt::Debug for SecretArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretArgs")
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}
