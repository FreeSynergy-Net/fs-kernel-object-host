//! The host as the parts of a module.
//!
//! Pattern: Strategy (`Parts`: the reading half, the handlers, the unit of work and the way back of ONE module) over the shared
//! words. The host holds no kind name: which kinds it serves, their forms, their commands and their rights rule are data of the sheet.
//! Deviation: `command_of` answers `None` until the command of a change is noted in the log (card), so a revert is refused
//! (`not-revertible`), never guessed.

#![allow(clippy::result_large_err, clippy::unused_async_trait_impl)] // `Refusal` is the one refusal type of the contract; the contract methods are async

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_interfaces::forms::FORM_SOURCE_LEVEL;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    FeedBreak, ModuleRead, Page, PageQuery, Refusal, RightsRules, StepRef, kinds,
};
use fs_kernel_interfaces::object::Handlers;
use fs_kernel_service_kit::feed::Feeds;
use fs_objects::{By, Store};
use fs_record_words::RecordWord;
use fs_rpc::handled::Parts;
use fs_types::{BasicType, PersonRef, Utc};

use crate::by::by_of;
use crate::changes::changes_of;
use crate::feed::Described;
use crate::page::page_of;
use crate::revert::reverted;
use crate::sample::Sampling;
use crate::text::TextFields;
use crate::{
    HostRights, HostUnit, HostedKind, Natives, PartKinds, PartLimits, SecretArgs, StartProblem,
    handlers_with_parts, with_natives,
};

/// Pattern: Strategy (`Parts`) - the parts of the object host.
pub struct ObjectHost {
    provider: String,
    rights: HostRights,
    declared: Declaration,
    handlers: Handlers<HostUnit>,
    store: Arc<dyn Store>,
    owner: PersonRef,
    kinds: Vec<HostedKind>,
    parts: Arc<PartKinds>,
    texts: Arc<TextFields>,
    feeds: Feeds,
}

impl ObjectHost {
    /// The host of `kinds` over `store` of `owner`, declaring `declared` (the commands of the sheets) under the rule `rights`.
    ///
    /// # Errors
    /// [`StartProblem`]: see [`handlers_with_parts`] and [`with_natives`].
    pub fn start(
        provider: &str,
        store: Arc<dyn Store>,
        owner: PersonRef,
        rights: HostRights,
        declared: Declaration,
        kinds: Vec<HostedKind>,
        words: &[Arc<dyn RecordWord<HostUnit>>],
    ) -> Result<Self, StartProblem> {
        Self::start_with(
            provider,
            store,
            owner,
            rights,
            declared,
            kinds,
            words,
            Natives::none(),
        )
    }

    /// As [`ObjectHost::start`] for a hybrid module: `natives` are the handlers of the words the module answers itself; they run on
    /// the same unit (one store, one write path).
    ///
    /// # Errors
    /// [`StartProblem`]: see [`handlers_with_parts`] and [`with_natives`].
    #[allow(clippy::too_many_arguments)] // the parts of one start; a struct would only rename them
    pub fn start_with(
        provider: &str,
        store: Arc<dyn Store>,
        owner: PersonRef,
        rights: HostRights,
        declared: Declaration,
        kinds: Vec<HostedKind>,
        words: &[Arc<dyn RecordWord<HostUnit>>],
        natives: Natives,
    ) -> Result<Self, StartProblem> {
        Self::start_composed(
            provider,
            store,
            owner,
            rights,
            declared,
            kinds,
            words,
            natives,
            &PartLimits::default(),
        )
    }

    /// As [`ObjectHost::start_with`], with the ceilings `limits` for the owned parts (`max_parts` of the sheet): a part is written
    /// through its parent's create and update, read through its parent's page, and never alone.
    ///
    /// # Errors
    /// [`StartProblem`]: see [`handlers_with_parts`] and [`with_natives`].
    #[allow(clippy::too_many_arguments)] // the parts of one start; a struct would only rename them
    pub fn start_composed(
        provider: &str,
        store: Arc<dyn Store>,
        owner: PersonRef,
        rights: HostRights,
        declared: Declaration,
        kinds: Vec<HostedKind>,
        words: &[Arc<dyn RecordWord<HostUnit>>],
        natives: Natives,
        limits: &PartLimits,
    ) -> Result<Self, StartProblem> {
        let secrets = SecretArgs::from_kinds(&kinds);
        let parts = Arc::new(PartKinds::of(&kinds, limits));
        let handlers = with_natives(
            handlers_with_parts(&kinds, words, &rights, limits)?,
            natives,
            &declared,
            &secrets,
        )?;
        let rights = rights.guarding(secret_fields(&kinds));
        Ok(Self {
            provider: provider.into(),
            rights,
            declared,
            handlers,
            store,
            owner,
            kinds,
            parts,
            texts: Arc::new(limits.texts().clone()),
            feeds: Feeds::default(),
        })
    }
}

impl ObjectHost {
    /// The unit of the sample start: the sample person's, over the parts of the kinds, with the stable ids of `sampling` and every row
    /// it writes marked as a sample row.
    pub(crate) fn sample_unit(&self, sampling: Arc<Sampling>) -> HostUnit {
        let by = By::new("urn:freesynergy:object-host:sample", self.owner.clone());
        HostUnit::new(Arc::clone(&self.store), by)
            .with_parts(Arc::clone(&self.parts))
            .with_texts(Arc::clone(&self.texts))
            .sampling(sampling)
    }

    /// The kinds the host serves.
    pub(crate) fn hosted(&self) -> &[HostedKind] {
        &self.kinds
    }

    /// The text fields (`line` / `prose`) of the kinds.
    pub(crate) fn text_fields(&self) -> &TextFields {
        &self.texts
    }

    /// The composed fields of the kinds.
    pub(crate) fn part_kinds(&self) -> &PartKinds {
        &self.parts
    }
}

/// The names of the fields of the basic type `secret` of every hosted kind.
fn secret_fields(kinds: &[HostedKind]) -> BTreeSet<String> {
    kinds
        .iter()
        .flat_map(|k| k.kind.description().fields.iter())
        .filter(|f| f.basic == BasicType::Secret)
        .map(|f| f.name.clone())
        .collect()
}

fn unsupported(what: &str) -> Refusal {
    Refusal::saying(&kinds::UNSUPPORTED, what)
}

impl ModuleRead for ObjectHost {
    fn level(&self) -> u32 {
        FORM_SOURCE_LEVEL
    }

    fn provider(&self) -> &str {
        &self.provider
    }

    fn rules(&self) -> &dyn RightsRules {
        self.rights.rules()
    }

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        page_of(
            self.store.as_ref(),
            &self.kinds,
            &self.parts,
            &self.texts,
            &query,
            cx.in_person(),
        )
        .await
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(unsupported("blob"))
    }

    async fn changes(&self, cx: &Context, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        changes_of(self.store.as_ref(), cx, &query).await
    }

    fn feed(&self, sink: ChangeFeed) {
        self.feeds
            .follow(Ok::<_, ()>(self.store.subscribe()), Described, sink);
    }

    fn on_feed_break(&self, sink: FeedBreak) {
        self.feeds.on_break(sink);
    }
}

impl Parts for ObjectHost {
    type Unit = HostUnit;

    fn handlers(&self) -> &Handlers<HostUnit> {
        &self.handlers
    }

    fn unit(&self, cx: &Context) -> HostUnit {
        HostUnit::new(Arc::clone(&self.store), by_of(cx, &self.owner, None))
            .with_parts(Arc::clone(&self.parts))
            .with_texts(Arc::clone(&self.texts))
    }

    async fn revert(
        &self,
        cleared: ClearedRevert<'_>,
        step: StepRef,
        _at: Utc,
    ) -> Result<Applied, Refusal> {
        reverted(self.store.as_ref(), &cleared, &step, &self.owner).await
    }

    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
