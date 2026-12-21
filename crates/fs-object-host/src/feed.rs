//! What the feed says about a log entry.
//!
//! Pattern: Strategy (`Describe`) - the host knows the record a change is about from the entry itself and keeps no scopes.

#![allow(clippy::unused_async_trait_impl)] // the contract methods are async

use std::collections::BTreeSet;
use std::convert::Infallible;

use fs_kernel_service_kit::change::Seen;
use fs_kernel_service_kit::feed::Describe;
use fs_objects::Activity;

use crate::map::record_id;

pub(crate) struct Described;

impl Describe for Described {
    type Error = Infallible;

    async fn seen(&self, a: &Activity) -> Result<Seen, Infallible> {
        Ok(Seen {
            object: record_id(a.object),
            undoes: None,
        })
    }

    async fn scopes(&self, _: &Activity) -> Result<BTreeSet<String>, Infallible> {
        Ok(BTreeSet::new())
    }
}
