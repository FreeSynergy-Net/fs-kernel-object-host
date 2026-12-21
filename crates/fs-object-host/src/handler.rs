//! One shared word of one kind as a handler of the door.
//!
//! Pattern: Adapter - `WordHandler` is the handler of ONE command key (`<kind>.<word>`): it scopes the unit to its kind and runs the
//! word object on it. The kind is data (an `Arc<ResolvedKind>`), the word is written once for every kind. Deviation: the handler
//! also carries the field that names a record (`names`), because the batch of a word names no kind.

use std::sync::Arc;

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_record_words::{RecordWord, ResolvedKind};

use crate::HostUnit;

/// Pattern: Adapter - the word `word` for the kind `kind`, registered under the key `<kind key>.<word key>`.
pub struct WordHandler {
    key: String,
    word: Arc<dyn RecordWord<HostUnit>>,
    kind: Arc<ResolvedKind>,
    names: Option<String>,
}

impl WordHandler {
    /// The handler of `word` for the kind that answers to command keys starting with `kind_key`.
    #[must_use]
    pub fn new(
        kind_key: &str,
        word: Arc<dyn RecordWord<HostUnit>>,
        kind: Arc<ResolvedKind>,
        names: Option<String>,
    ) -> Self {
        Self {
            key: format!("{kind_key}.{}", word.key()),
            word,
            kind,
            names,
        }
    }
}

impl Keyed for WordHandler {
    fn key(&self) -> &str {
        &self.key
    }
}

impl Handler<HostUnit> for WordHandler {
    fn run<'a>(&'a self, state: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let unit = state.scoped(&self.kind, self.names.as_deref());
            self.word.run(&self.kind, &unit, sent).await
        })
    }
}
