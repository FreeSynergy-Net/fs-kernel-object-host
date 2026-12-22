//! One shared word of one kind as a handler of the door.
//!
//! Pattern: Adapter - `WordHandler` is the handler of ONE command key (`<kind>.<word>`): it scopes the unit to its kind and runs the
//! word object on it. The kind is data (an `Arc<ResolvedKind>`), the word is written once for every kind. Deviation: none.

use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Refusal, kinds};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_record_words::{RecordWord, ResolvedKind};

use crate::{HostUnit, SecretArgs};

/// Pattern: Adapter - the word `word` for the kind `kind`, registered under the key `<kind key>.<word key>`.
pub struct WordHandler {
    key: String,
    word: Arc<dyn RecordWord<HostUnit>>,
    kind: Arc<ResolvedKind>,
    secrets: SecretArgs,
}

impl WordHandler {
    /// The handler of `word` for the kind that answers to command keys starting with `kind_key`, under the secret floor of THIS kind
    /// only. The host itself uses [`WordHandler::floored`].
    #[must_use]
    pub fn new(
        kind_key: &str,
        word: Arc<dyn RecordWord<HostUnit>>,
        kind: Arc<ResolvedKind>,
    ) -> Self {
        let secrets = SecretArgs::of_kind(&kind);
        Self::floored(kind_key, word, kind, secrets)
    }

    /// As [`WordHandler::new`], under the HOST-WIDE secret floor `secrets` (every hosted kind, so a secret of an owned part is refused
    /// through its parent): the same object every native handler runs under.
    #[must_use]
    pub fn floored(
        kind_key: &str,
        word: Arc<dyn RecordWord<HostUnit>>,
        kind: Arc<ResolvedKind>,
        secrets: SecretArgs,
    ) -> Self {
        Self {
            key: format!("{kind_key}.{}", word.key()),
            word,
            secrets,
            kind,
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
            // Floor (H3): a field of the basic type `secret` never goes through the host. The value would enter the store, the revision, the
            // change log and the feed; only a native handler of the module touches it. Refused BEFORE the word runs, nothing is written.
            if self.secrets.carries_command(sent) {
                return Err(Refusal::saying(
                    &kinds::BAD_ARGUMENTS,
                    "secret-through-host",
                ));
            }
            let unit = state.scoped(&self.kind);
            self.word.run(&self.kind, &unit, sent).await
        })
    }
}
