//! One shared word of one kind as a handler of the door.
//!
//! Pattern: Adapter - `WordHandler` is the handler of ONE command key (`<kind>.<word>`): it scopes the unit to its kind and runs the
//! word object on it. The kind is data (an `Arc<ResolvedKind>`), the word is written once for every kind. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Refusal, Value, kinds};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_record_words::{RecordUnit, RecordWord, ResolvedKind};

use crate::part_args::Split;
use crate::part_plan::PartPlan;
use crate::parts::PartKinds;
use crate::sees::AiCeilings;
use crate::text::{TextFields, args as text_args};
use crate::{HostUnit, SecretArgs};

/// Pattern: Adapter - the word `word` for the kind `kind`, registered under the key `<kind key>.<word key>`.
pub struct WordHandler {
    key: String,
    word: Arc<dyn RecordWord<HostUnit>>,
    kind: Arc<ResolvedKind>,
    secrets: SecretArgs,
    parts: Arc<PartKinds>,
    texts: Arc<TextFields>,
    ceilings: Option<Arc<AiCeilings>>,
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
            parts: Arc::default(),
            texts: Arc::default(),
            ceilings: None,
        }
    }

    /// The same handler under the composed fields of the hosted kinds: a create or update of a kind with parts takes the part lists
    /// of its arguments (`field[N].part-field`), and a part is reached only through its parent.
    #[must_use]
    pub fn composing(mut self, parts: Arc<PartKinds>) -> Self {
        self.parts = parts;
        self
    }

    /// The same handler under the text fields of the sheet (`line` / `prose`): a create or update takes `field` and `field.<tag>`.
    #[must_use]
    pub fn texting(mut self, texts: Arc<TextFields>) -> Self {
        self.texts = texts;
        self
    }

    /// The same handler under the `ai_access` ceilings of the sheet: a sender that is not a person is refused unless the ceiling of the
    /// kind opens the word for an AI (bots, module seats and unplaceable senders under no value; `purge` for no AI). The door asks the
    /// declared audience first; this is the host's own check of the same sentence (defence in depth).
    #[must_use]
    pub fn policed(mut self, ceilings: Arc<AiCeilings>) -> Self {
        self.ceilings = Some(ceilings);
        self
    }

    /// The command with the part lists written into the unit, and the unit that carries them: `None` when the command has no part list.
    async fn composed(
        &self,
        unit: &HostUnit,
        sent: &Stamped,
    ) -> Result<Option<(HostUnit, Stamped)>, Refusal> {
        let own = &self.kind.description().name;
        if self.parts.of_parent(own).is_empty() || !matches!(self.word.key(), "create" | "update") {
            return Ok(None);
        }
        let command = sent.command();
        let split = Split::of(&self.parts, own, &command.what.args)?;
        if split.lists.is_empty() {
            return Ok(None);
        }
        let parent = match command.what.record.as_deref().filter(|r| !r.is_empty()) {
            Some(record) => RecordUnit::get(unit, record).await?,
            None => None,
        };
        let mut plan = PartPlan::empty();
        // the fields this write does not carry keep their parts, and those count for the record too (K1 of A3 and A4, rows 7139/7140)
        for composed in self.parts.of_parent(own) {
            if split.lists.contains_key(&composed.field) {
                continue;
            }
            let listed = parent
                .as_ref()
                .and_then(|p| p.fields.get(&composed.field))
                .cloned()
                .unwrap_or_default();
            let owner = parent.as_ref().map(|p| p.id.clone()).unwrap_or_default();
            let stored = unit
                .parts_tree(&self.parts, composed, &listed, &owner, 1)
                .await?;
            plan = plan.with_stored(&stored);
        }
        let mut rest = split.rest;
        for (field, entries) in split.lists {
            let Some(composed) = self.parts.of_parent(own).iter().find(|c| c.field == field) else {
                continue;
            };
            let listed = parent
                .as_ref()
                .and_then(|p| p.fields.get(&field))
                .cloned()
                .unwrap_or_default();
            let owner = parent.as_ref().map(|p| p.id.clone()).unwrap_or_default();
            let existing = unit
                .parts_tree(&self.parts, composed, &listed, &owner, 1)
                .await?;
            plan = plan.with_tree(&self.parts, composed, &existing, entries)?;
            rest.extend(plan.ids(&field).iter().map(|id| Value::new(&field, id)));
        }
        Ok(Some((unit.planned(plan), restamped(sent, rest))))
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
            if let Some(ceilings) = &self.ceilings
                && !ceilings.admits_write(
                    &self.kind.description().name,
                    self.word.key(),
                    sent.who().initiator(),
                )
            {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "ai-not-allowed"));
            }
            let mut unit = state
                .clone()
                .with_parts(Arc::clone(&self.parts))
                .with_texts(Arc::clone(&self.texts))
                .scoped(&self.kind);
            let mut texted = None;
            if matches!(self.word.key(), "create" | "update") {
                let object = &self.kind.description().name;
                if let Some((plan, sent)) =
                    text_args::planned(&self.texts, object, &unit, sent).await?
                {
                    unit = unit.texted(plan);
                    texted = Some(sent);
                }
            }
            let sent = texted.as_ref().unwrap_or(sent);
            if let Some((unit, sent)) = self.composed(&unit, sent).await? {
                return self.word.run(&self.kind, &unit, &sent).await;
            }
            self.word.run(&self.kind, &unit, sent).await
        })
    }
}

/// The same command with the same sender (`who`) and time (`at`), only the arguments differ (the part lists became the ids of the
/// parts the unit writes with the record). `Stamped::with_args` keeps `who` and `at` by construction and drops every proof (the new
/// arguments may name another object, so the re-argued command asks for its proofs anew).
fn restamped(sent: &Stamped, args: Vec<Value>) -> Stamped {
    sent.with_args(args)
}
