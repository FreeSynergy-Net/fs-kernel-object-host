//! The source of a `sees` rule: one small object answers "does THIS source let this reader see this record?".
//!
//! Pattern: Strategy (`SeesSource`, one object per sort, OR-combined by the rule) + Context Object (`Look`: the store, the reader, the
//! bounds and the request's one `Session`). A new sort of source is a new object; nothing here branches per kind. Deviation: none.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use async_trait::async_trait;
use fs_objects::{ObjectId, Query, Store, StoredObject};

use super::{Reader, Sees};
use crate::map::is_trashed;

/// What a source needs to answer; copied freely (all of it is a reference or a number).
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub(crate) store: &'a dyn Store,
    pub(crate) sees: &'a Sees,
    pub(crate) reader: &'a Reader,
    pub(crate) session: &'a Session,
    /// How many more `through` hops may be followed (S3).
    pub(crate) hops: usize,
}

impl Look<'_> {
    /// The same look one hop deeper; `None` when the hops are used up (the caller answers UNSEEN, never an error with detail).
    pub(crate) fn deeper(self) -> Option<Self> {
        self.hops.checked_sub(1).map(|hops| Self { hops, ..self })
    }
}

/// The reads of ONE request, kept so a question about many records reads each join kind and each target once. Dropped with the request:
/// nothing here outlives it (S4: no cache beyond one request).
#[derive(Default)]
pub struct Session {
    scans: RefCell<BTreeMap<String, Option<Rc<Vec<StoredObject>>>>>,
    loaded: RefCell<BTreeMap<String, Option<StoredObject>>>,
}

impl Session {
    /// The live records of type `kind`, or `None` when there are more than `ceiling` of them (S7: the question is then UNSEEN).
    pub(crate) async fn scan(
        &self,
        store: &dyn Store,
        kind: &str,
        ceiling: usize,
    ) -> Option<Rc<Vec<StoredObject>>> {
        if let Some(done) = self.scans.borrow().get(kind) {
            return done.clone();
        }
        let found = store.query(&Query::new().of_type(kind)).await.ok();
        let answer = found
            .map(|all| {
                all.into_iter()
                    .filter(|o| !is_trashed(o))
                    .collect::<Vec<_>>()
            })
            .filter(|all| all.len() <= ceiling)
            .map(Rc::new);
        self.scans.borrow_mut().insert(kind.into(), answer.clone());
        answer
    }

    /// The record `id`, if it is there.
    pub(crate) async fn load(&self, store: &dyn Store, id: &str) -> Option<StoredObject> {
        if let Some(done) = self.loaded.borrow().get(id) {
            return done.clone();
        }
        let object = match id.parse::<ObjectId>() {
            Ok(oid) => store.get(oid).await.ok().flatten(),
            Err(_) => None,
        };
        self.loaded.borrow_mut().insert(id.into(), object.clone());
        object
    }
}

/// What a field of a rule is for, when a write changes it (S2: a grant field is guarded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantKind {
    /// Names people or groups: the writer may not put themselves in.
    People,
    /// Names owned parts that name the people (`via = "seats.player"`): the part list is the grant.
    Part,
    /// Names a record whose rule this record follows: the writer must see it.
    Record,
    /// Names the one reader: it can only be the writer.
    Reader,
}

/// A field that grants sight, with what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// The field of THIS record.
    pub field: String,
    /// What it grants.
    pub kind: GrantKind,
}

impl Grant {
    pub(crate) fn new(field: &str, kind: GrantKind) -> Self {
        Self {
            field: field.into(),
            kind,
        }
    }
}

/// Pattern: Strategy - one source of a `sees` rule.
#[async_trait(?Send)]
pub trait SeesSource: Send + Sync {
    /// Whether this source lets the reader of `look` see `record`.
    async fn admits(&self, look: Look<'_>, record: &StoredObject) -> bool;

    /// Whether this source resolves to anyone but `owner` for `record` (another person, any group, a stay of someone else): the question
    /// that decides whether an AI may pass on the owner's say alone. Fail closed: when it cannot tell, it says yes.
    async fn names_others(&self, look: Look<'_>, record: &StoredObject, owner: &str) -> bool;

    /// The fields of THIS record that this source grants sight by.
    fn grants(&self) -> Vec<Grant>;

    /// Whether this source opens its records to the read link of a neighbour module. Only the `published` source says yes.
    fn for_neighbours(&self) -> bool {
        false
    }
}
