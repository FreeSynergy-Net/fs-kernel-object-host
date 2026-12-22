//! The guard of ONE request: the rules, the store and the reader, asked by the unit of work and the read paths.
//!
//! Pattern: Facade over [`Sees`] - one object per request that answers "may this reader see this record?" without the caller holding
//! the three parts. Deviation: none.

use std::sync::Arc;

use fs_objects::{Store, StoredObject};

use super::{Reader, Sees, Session};

/// Pattern: Facade - `Sees` + the store + the reader of one request.
#[derive(Clone)]
pub struct Guard {
    sees: Arc<Sees>,
    store: Arc<dyn Store>,
    reader: Reader,
}

impl Guard {
    /// The guard of `reader` over `store` under `sees`.
    #[must_use]
    pub fn new(sees: Arc<Sees>, store: Arc<dyn Store>, reader: Reader) -> Self {
        Self {
            sees,
            store,
            reader,
        }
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
