//! The in-memory host of a sheet: the kit's and the rows' way to start a module without a data folder.
//!
//! Pattern: Facade over [`HostService`] - the same sheet, rights and policy as the service, an empty store in memory owned by a fresh
//! person, no sample rows. Never a host a user talks to. Deviation: none.

use std::io;
use std::sync::Arc;

use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::{ObjectId, OpenOptions, Store, TursoStore};

use crate::sees::GroupRights;
use crate::{HostService, JsonSheet, ObjectHost, StartProblem};

impl HostService {
    /// The in-memory host of the kit and of the rows: the sheet's host over an empty store owned by a fresh person, no sample rows, group
    /// membership asked of `groups` (a fake). Never a host a user talks to.
    ///
    /// # Errors
    /// The sheet is not readable or not a start (the text names the reason word).
    pub fn in_memory(
        &self,
        groups: Arc<dyn GroupRights>,
    ) -> io::Result<(ObjectHost, Arc<dyn Store>, PersonRef)> {
        let me = PersonRef {
            id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new()))
                .map_err(io::Error::other)?,
            art: PersonArt::Person,
            abzug: None,
        };
        let options = OpenOptions::default()
            .with_sensitive_unencrypted()
            .with_owner(me.clone());
        let store: Arc<dyn Store> = Arc::new(
            futures_executor::block_on(TursoStore::open_with(":memory:", options))
                .map_err(io::Error::other)?,
        );
        let parts = self.parts_with(Arc::clone(&store), &me, groups)?;
        Ok((parts, store, me))
    }

    /// The sheet the host reads, for the kit's own derived rows.
    pub(crate) fn kit_sheet(&self) -> Result<JsonSheet, StartProblem> {
        self.sheet()
    }
}
