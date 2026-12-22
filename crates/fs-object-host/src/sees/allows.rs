//! `Sees::allows(reader, record)`: THE decision of who sees which record (S1), in this one file.
//!
//! Pattern: Specification (one rule per kind, made of [`SeesSource`] objects, OR-combined) + Composite (`through` asks the same function
//! one hop deeper). No per-kind branch: a kind is a row of data; a new sort of source is a new object. The owner always sees; a kind
//! with no rule is OWNER ONLY (fail closed); a data cycle ends at the hop floor as UNSEEN (S3). The door, the reads, the writes and the
//! natives all ask this one function.

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_objects::{Store, StoredObject};

use super::source::{Look, SeesSource, Session};
use super::{GroupRights, NoGroups, Reader, Seat, SeesLimits};

/// Pattern: Specification - the rules of every hosted kind (by type name) and what they need to be asked.
pub struct Sees {
    rules: BTreeMap<String, Vec<Box<dyn SeesSource>>>,
    groups: Arc<dyn GroupRights>,
    limits: SeesLimits,
    store_owner: String,
}

impl Sees {
    /// The rules `rules` (type name -> sources) of the store of `store_owner`: a record nobody attributed is the store owner's.
    #[must_use]
    pub fn new(rules: BTreeMap<String, Vec<Box<dyn SeesSource>>>, store_owner: &str) -> Self {
        Self {
            rules,
            groups: Arc::new(NoGroups),
            limits: SeesLimits::default(),
            store_owner: store_owner.into(),
        }
    }

    /// The same rules asking `groups` for membership.
    #[must_use]
    pub fn with_groups(mut self, groups: Arc<dyn GroupRights>) -> Self {
        self.groups = groups;
        self
    }

    /// The same rules under the bounds `limits`.
    #[must_use]
    pub fn with_limits(mut self, limits: SeesLimits) -> Self {
        self.limits = limits;
        self
    }

    pub(crate) fn groups(&self) -> &dyn GroupRights {
        self.groups.as_ref()
    }

    pub(crate) fn limits(&self) -> SeesLimits {
        self.limits
    }

    pub(crate) fn sources_of(&self, kind: &str) -> &[Box<dyn SeesSource>] {
        self.rules.get(kind).map_or(&[], Vec::as_slice)
    }

    /// The person a record belongs to: whoever made it, else the owner of the store.
    pub(crate) fn owner_of<'a>(&'a self, record: &'a StoredObject) -> &'a str {
        record
            .envelope
            .attributed_to
            .as_deref()
            .unwrap_or(&self.store_owner)
    }

    /// Whether `reader` may see `record`. `session` is the reads of this one request.
    pub async fn allows(
        &self,
        store: &dyn Store,
        reader: &Reader,
        session: &Session,
        record: &StoredObject,
    ) -> bool {
        let look = Look {
            store,
            sees: self,
            reader,
            session,
            hops: self.limits.hops(),
        };
        self.allows_at(look, record).await
    }

    /// Whether any source of the rule of `record` names someone but `owner`.
    pub(crate) async fn names_others_at(
        &self,
        look: Look<'_>,
        record: &StoredObject,
        owner: &str,
    ) -> bool {
        for source in self.sources_of(&record.content_type) {
            if source.names_others(look, record, owner).await {
                return true;
            }
        }
        false
    }

    /// Whether any rule of a hosted kind opens its records to the read link of a neighbour module (a `published` source).
    #[must_use]
    pub fn publishes(&self) -> bool {
        self.rules
            .values()
            .flatten()
            .any(|source| source.for_neighbours())
    }

    pub(crate) async fn allows_at(&self, look: Look<'_>, record: &StoredObject) -> bool {
        if look.reader.seat() == Seat::Neighbour {
            // no person, no owner: only a `published` source of the record's OWN kind admits it. No other source is asked, so `through`
            // never carries the seat: a kind that follows a published parent is not published by that.
            for source in self.sources_of(&record.content_type) {
                if source.for_neighbours() && source.admits(look, record).await {
                    return true;
                }
            }
            return false;
        }
        let Some(person) = look.reader.person() else {
            return false;
        };
        // The owner sees. An AI passes as the owner's only for SOLE data: a record that names nobody else. Where anyone else is named
        // (a participant, a group, a stay, a context that does), the AI ACTOR itself has to be named (invited) by a source below.
        if self.owner_of(record) == person
            && (look.reader.seat() != Seat::Ai || !self.names_others_at(look, record, person).await)
        {
            return true;
        }
        for source in self.sources_of(&record.content_type) {
            if source.admits(look, record).await {
                return true;
            }
        }
        false
    }
}
