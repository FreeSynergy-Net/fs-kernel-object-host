//! What the host offers for a hosted kind: the words it joined, each with the workflow it starts, or locked, or not carried.
//!
//! Pattern: Strategy (`OffersSource`) over two ports - [`WorkflowBindings`] (the bindings of the workflow objects, data the host is
//! given at start) and [`SeatLocks`] (what the asking seat may not do, built by the DOOR per seat from its own rights decision, never an
//! argument of the caller). The sheet names no workflow. An offer is never a permission: the door still asks at invoke.
//! Deviation: none.

use fs_kernel_interfaces::object::{
    CheckedName as _, KindName, Locked, Offer, Offers, OffersScope, OffersSource, Reply, Resolved,
};
use fs_kernel_types::{CommandWord, ObjectName};

use crate::bindings::{Ancestry, Bindings};
use crate::{HostedKind, shipped_words};

/// The reason (name of a text object) of a word whose bindings name two workflows (settled by binding it on the kind itself).
pub const BINDING_CONFLICT: &str = "host.offers.binding-conflict";

/// Pattern: Port - where the bindings of the workflow objects and the extends graph of the kinds come from (the workflow catalog
/// loader fills it at start; settings `action.<word>` are a later layer).
pub trait WorkflowBindings {
    /// The bindings of every workflow object.
    fn bindings(&self) -> &Bindings;
    /// The kinds a kind extends.
    fn ancestry(&self) -> &dyn Ancestry;
}

/// Pattern: Port - what the asking seat may not do. The door builds one per seat from the same rights decision it uses at invoke.
pub trait SeatLocks {
    /// The reason (the name of a text object) the command `key` (`<kind key>.<word>`) is locked for this seat; `None`: not locked.
    fn locked(&self, key: &str) -> Option<ObjectName>;
}

/// Pattern: Null Object - locks nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLocks;

impl SeatLocks for NoLocks {
    fn locked(&self, _key: &str) -> Option<ObjectName> {
        None
    }
}

/// Pattern: Fake - fixed bindings over a fixed graph (kit rows, and a host with no workflow catalog yet).
pub struct StaticBindings {
    bindings: Bindings,
    graph: std::collections::BTreeMap<KindName, Vec<KindName>>,
}

impl StaticBindings {
    /// The bindings `bindings` over the extends graph `graph`.
    #[must_use]
    pub fn of(
        bindings: Bindings,
        graph: std::collections::BTreeMap<KindName, Vec<KindName>>,
    ) -> Self {
        Self { bindings, graph }
    }
}

impl WorkflowBindings for StaticBindings {
    fn bindings(&self) -> &Bindings {
        &self.bindings
    }
    fn ancestry(&self) -> &dyn Ancestry {
        &self.graph
    }
}

/// Pattern: Strategy - the offers of the hosted kinds for ONE seat.
pub struct HostOffers<'a> {
    kinds: &'a [HostedKind],
    workflows: &'a dyn WorkflowBindings,
    locks: &'a dyn SeatLocks,
}

impl<'a> HostOffers<'a> {
    /// The offers of `kinds`, for the seat whose locks are `locks`.
    #[must_use]
    pub fn new(
        kinds: &'a [HostedKind],
        workflows: &'a dyn WorkflowBindings,
        locks: &'a dyn SeatLocks,
    ) -> Self {
        Self {
            kinds,
            workflows,
            locks,
        }
    }

    fn answers(&self, hosted: &HostedKind, kind: &KindName) -> Vec<Resolved> {
        let mut answers = Vec::new();
        for word in shipped_words() {
            let Ok(command) = CommandWord::parse(word.key()) else {
                continue;
            };
            if !hosted.kind.joins(word.key()) {
                answers.push(Resolved::Absent(command));
                continue;
            }
            let key = format!("{}.{}", hosted.key, word.key());
            let found = self
                .workflows
                .bindings()
                .answer(kind, &command, self.workflows.ancestry());
            match found {
                Err(_) => answers.push(Self::locked(command, BINDING_CONFLICT)),
                Ok(None) => {}
                Ok(Some(workflow)) => answers.push(match self.locks.locked(&key) {
                    Some(reason) => Resolved::Locked(Locked::new(command, reason)),
                    None => Resolved::Offered(Offer::new(command, workflow)),
                }),
            }
        }
        answers
    }

    fn locked(word: CommandWord, reason: &str) -> Resolved {
        match ObjectName::parse(reason) {
            Ok(name) => Resolved::Locked(Locked::new(word, name)),
            Err(_) => Resolved::Absent(word),
        }
    }
}

impl OffersSource for HostOffers<'_> {
    fn offers(&self, scope: &OffersScope) -> Reply<'_, Offers> {
        let offers = self
            .kinds
            .iter()
            .find(|h| KindName::parse(&h.kind.description().name).as_ref() == Ok(scope.kind()))
            .map_or_else(Offers::none, |h| {
                Offers::from_resolved(self.answers(h, scope.kind()))
            });
        Box::pin(std::future::ready(Ok(offers)))
    }
}
