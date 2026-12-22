//! The group membership the `group` and `via` sources ask: a port, never raw membership.
//!
//! Pattern: Ports and Adapters - `GroupRights` is the port of the group module's rights object (C10: expiry is checked at the read);
//! the host holds no copy and no cache beyond one request (S4). An AI is NEVER asked: AI status never counts as a group member in V1.
//! Deviation: the real adapter (the group module's `GroupRights`) is not released yet; today only the fakes below exist.

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;

/// Pattern: Port - whether `person` is a member of `group` right now (expiry and consent decided by the group module).
#[async_trait(?Send)]
pub trait GroupRights: Send + Sync {
    /// Whether `person` belongs to `group` now. A value that names no group is `false`.
    async fn is_member(&self, group: &str, person: &str) -> bool;
}

/// No group knows anybody (the default: fail closed).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoGroups;

#[async_trait(?Send)]
impl GroupRights for NoGroups {
    async fn is_member(&self, _group: &str, _person: &str) -> bool {
        false
    }
}

/// A fixed table of groups (the fake of the rows and of the kit).
#[derive(Clone, Debug, Default)]
pub struct StaticGroups(BTreeMap<String, BTreeSet<String>>);

impl StaticGroups {
    /// The table with `person` a member of `group`.
    #[must_use]
    pub fn with(mut self, group: &str, person: &str) -> Self {
        self.0
            .entry(group.into())
            .or_default()
            .insert(person.into());
        self
    }
}

#[async_trait(?Send)]
impl GroupRights for StaticGroups {
    async fn is_member(&self, group: &str, person: &str) -> bool {
        self.0.get(group).is_some_and(|m| m.contains(person))
    }
}
