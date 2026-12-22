//! The door of a sheet module for IN-PROCESS composition: the `Guarded` the shell builds for a served module, built by the caller.
//!
//! Pattern: Factory Method - the composition root of a process that holds the host and the workflow runner side by side (the workflow
//! host) asks the service for the door of the module and makes the link of a run with `Guarded::connect_run_link`; it never builds a
//! `Context`, a seat or a permit itself. Deviation: none.

use std::io;
use std::sync::Arc;

use fs_kernel_types::PersonRef;
use fs_objects::Store;
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, Ports};

use crate::{HostService, ObjectHost, sees::NoGroups};

impl HostService {
    /// The door of this module over `store`, owned by `owner`, with the `ports` the caller measures identity and permits with. Build it
    /// inside the `LocalSet` of the program (capnp-rpc), as `Guarded::new` asks.
    ///
    /// # Errors
    /// The sheet is not readable or not a start, or a declared word has no handler (the module does not start).
    pub fn door(
        &self,
        store: Arc<dyn Store>,
        owner: &PersonRef,
        ports: Ports,
    ) -> io::Result<Guarded<Handled<ObjectHost>>> {
        let host = self.parts_with(store, owner, Arc::new(NoGroups))?;
        let core =
            Handled::new(host).map_err(|refused| io::Error::other(refused.detail().to_owned()))?;
        Ok(Guarded::new(core, ports))
    }
}
