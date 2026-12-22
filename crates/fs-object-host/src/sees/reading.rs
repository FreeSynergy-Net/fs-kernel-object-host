//! What a read path asks: may this reader read this kind at all (the AI ceiling), and does it see this record (`sees`).
//!
//! Pattern: Decorator over the read paths - `page`, `changes` and the byte path ask the same object once per record; unseen is answered
//! as NOT THERE (a form nobody has, a record that is absent from lists and counts), never as forbidden: no existence oracle. A host
//! with no policy reads open, as before. Deviation: none.

use std::sync::Arc;

use fs_kernel_interfaces::module::Context;
use fs_objects::{Store, StoredObject};

use super::{AiCeilings, Guard, Policy, Reader, Session};

/// Pattern: Decorator - the read gate of one request.
pub(crate) struct Reading {
    guard: Option<Guard>,
    ceilings: AiCeilings,
}

impl Reading {
    /// No policy: every record reads, as before.
    pub(crate) fn open() -> Self {
        Self {
            guard: None,
            ceilings: AiCeilings::default(),
        }
    }

    /// The gate of the sender of `cx` under `policy` (`None`: open).
    pub(crate) fn of(policy: Option<&Policy>, store: &Arc<dyn Store>, cx: &Context) -> Self {
        match policy {
            None => Self::open(),
            Some(p) => Self {
                guard: Some(Guard::new(
                    Arc::clone(p.sees()),
                    Arc::clone(store),
                    Reader::of(cx),
                )),
                ceilings: p.ceilings().clone(),
            },
        }
    }

    /// Whether the sender is a person at their own connection AND no AI: only then a `secret` field is shown. An AI seat is a person-actor
    /// connection (`Actor` has no AI value), so the context alone would call it a person; the initiator says it is not.
    pub(crate) fn in_person(cx: &Context) -> bool {
        cx.in_person() && cx.initiator() == fs_kernel_interfaces::module::Initiator::Person
    }

    /// Whether the sender may read the kind of type `kind` at all (an AI under `no`, a seat nobody can place: no).
    pub(crate) fn admits_kind(&self, kind: &str) -> bool {
        self.guard.as_ref().is_none_or(|g| {
            g.reader().seat() == super::Seat::Neighbour
                || self.ceilings.admits_read(kind, g.reader().initiator())
        })
    }

    /// The most records one question may look at.
    pub(crate) fn scan(&self) -> usize {
        self.guard.as_ref().map_or(usize::MAX, Guard::scan)
    }

    /// Whether the sender sees `record`.
    pub(crate) async fn visible(&self, session: &Session, record: &StoredObject) -> bool {
        match &self.guard {
            None => true,
            Some(guard) => guard.allows(session, record).await,
        }
    }

    /// Whether the sender may read, as a kind, and sees the record named `record` (a record that is not there is not seen).
    pub(crate) async fn admits_record(&self, store: &dyn Store, record: &str) -> bool {
        let object = match crate::map::object_id(record) {
            Some(id) => store.get(id).await.ok().flatten(),
            None => None,
        };
        match &object {
            Some(o) => {
                self.admits_kind(&o.content_type) && self.visible(&Session::default(), o).await
            }
            None => false,
        }
    }

    pub(crate) fn guard(&self) -> Option<&Guard> {
        self.guard.as_ref()
    }
}
