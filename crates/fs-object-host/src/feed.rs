//! What the feed says about a log entry.
//!
//! Pattern: Strategy (`Describe`) - the host knows the record a change is about from the entry itself and keeps no scopes.

#![allow(clippy::unused_async_trait_impl)] // the contract methods are async

use std::collections::BTreeSet;
use std::convert::Infallible;

use fs_kernel_service_kit::change::Seen;
use fs_kernel_service_kit::feed::Describe;
use fs_objects::{Activity, ChangeSet};

use crate::map::{PART_OF, record_id};

pub(crate) struct Described;

impl Describe for Described {
    type Error = Infallible;

    async fn seen(&self, a: &Activity) -> Result<Seen, Infallible> {
        Ok(Seen {
            object: owner_of(a).unwrap_or_else(|| record_id(a.object)),
            undoes: None,
        })
    }

    async fn scopes(&self, _: &Activity) -> Result<BTreeSet<String>, Infallible> {
        Ok(BTreeSet::new())
    }
}

/// The record a part belongs to, when the activity is about a part: a part is never named on its own, its activity is the parent's.
fn owner_of(a: &Activity) -> Option<String> {
    let set: ChangeSet = serde_json::from_value(a.payload.clone()).ok()?;
    [set.after, set.before]
        .into_iter()
        .flatten()
        .find_map(|o| o.index.get(PART_OF)?.first().cloned())
}
