//! The guard of ONE request: the rules, the store and the reader, asked by the unit of work and the read paths.
//!
//! Pattern: Facade over [`Sees`] - one object per request that answers "may this reader see this record?" without the caller holding
//! the three parts. Deviation: none.

use std::sync::Arc;

use fs_objects::{Store, StoredObject};

use super::{AiCeilings, Reader, Sees, Session};

/// Pattern: Facade - `Sees` + the store + the reader of one request.
#[derive(Clone)]
pub struct Guard {
    sees: Arc<Sees>,
    store: Arc<dyn Store>,
    reader: Reader,
    /// The `ai_access` ceilings of the kinds, when the host enforces them (`None`: a guard built by hand, no ceiling asked).
    ceilings: Option<AiCeilings>,
}

impl Guard {
    /// The guard of `reader` over `store` under `sees`.
    #[must_use]
    pub fn new(sees: Arc<Sees>, store: Arc<dyn Store>, reader: Reader) -> Self {
        Self {
            sees,
            store,
            reader,
            ceilings: None,
        }
    }

    /// The same guard that also asks the `ai_access` ceiling of the kind a native reads ([`Guard::admits_kind`]).
    #[must_use]
    pub fn with_ceilings(mut self, ceilings: AiCeilings) -> Self {
        self.ceilings = Some(ceilings);
        self
    }

    /// Whether the reader may read records of the kind of type `kind` at all: an AI only under `read` or `write`, a seat nobody can place
    /// never. A guard without ceilings asks nothing (a hand-built guard of a test); a host always sets them.
    #[must_use]
    pub fn admits_kind(&self, kind: &str) -> bool {
        self.ceilings
            .as_ref()
            .is_none_or(|c| c.admits_read(kind, self.reader.initiator()))
    }

    /// Who reads.
    #[must_use]
    pub fn reader(&self) -> &Reader {
        &self.reader
    }

    pub(crate) fn sees(&self) -> &Sees {
        &self.sees
    }

    pub(crate) fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    /// Whether the reader sees `record`, with the reads of `session`.
    pub async fn allows(&self, session: &Session, record: &StoredObject) -> bool {
        self.sees
            .allows(self.store.as_ref(), &self.reader, session, record)
            .await
    }

    /// The scan ceiling of one question.
    pub(crate) fn scan(&self) -> usize {
        self.sees.limits().scan()
    }
}
