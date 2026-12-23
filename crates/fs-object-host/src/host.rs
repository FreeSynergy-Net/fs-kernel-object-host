//! The host as the parts of a module.
//!
//! Pattern: Strategy (`Parts`: the reading half, the handlers, the unit of work and the way back of ONE module) over the shared
//! words. The host holds no kind name: which kinds it serves, their forms, their commands and their rights rule are data of the sheet.
//! Deviation: `command_of` answers `None` until the command of a change is noted in the log (card), so a revert is refused
//! (`not-revertible`), never guessed.

#![allow(clippy::result_large_err, clippy::unused_async_trait_impl)] // `Refusal` is the one refusal type of the contract; the contract methods are async

use std::sync::Arc;

use fs_kernel_interfaces::forms::FORM_SOURCE_LEVEL;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    FeedBreak, ModuleRead, Page, PageQuery, Refusal, RightsRules, StepRef, kinds,
};
use fs_kernel_interfaces::object::Handlers;
use fs_kernel_service_kit::feed::Feeds;
use fs_kernel_types::{BasicValue as _, PersonRef, Utc};
use fs_objects::Store;
use fs_record_words::RecordWord;
use fs_rpc::handled::Parts;

use crate::by::by_of;
use crate::changes::changes_of;
use crate::feed::Described;
use crate::page::page_of;
use crate::page_source::PageSources;
use crate::revert::reverted;
use crate::rights::secret_fields;
use crate::sees::{Guard, Policy, Reader, Reading};
use crate::text::TextFields;
use crate::{
    HostRights, HostUnit, HostedKind, Natives, PartKinds, PartLimits, SecretArgs, StartProblem,
    handlers_policed, with_natives,
};

/// Pattern: Strategy (`Parts`) - the parts of the object host.
pub struct ObjectHost {
    provider: String,
    rights: HostRights,
    declared: Declaration,
    handlers: Handlers<HostUnit>,
    pub(crate) store: Arc<dyn Store>,
    pub(crate) owner: PersonRef,
    pub(crate) kinds: Vec<HostedKind>,
    pub(crate) parts: Arc<PartKinds>,
    pub(crate) texts: Arc<TextFields>,
    feeds: Feeds,
    pub(crate) policy: Policy,
    pages: PageSources,
    facts: Arc<crate::projection::SheetFacts>,
    forms: Vec<fs_kernel_interfaces::module::FormEntry>,
}

impl ObjectHost {
    /// The same host, handing `forms` to whoever asks ([`ModuleRead::forms`]): the entries of the forms a sheet module lists in its
    /// kinds (it ships no `forms.json`; [`JsonSheet::form_entries`] derives them). The default is none: a module that ships its file is
    /// unchanged.
    #[must_use]
    pub fn with_forms(mut self, forms: Vec<fs_kernel_interfaces::module::FormEntry>) -> Self {
        self.forms = forms;
        self
    }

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
        // No policy handed in: the SAFE default (owner only, no AI). A hybrid module moves to `start_policed` to say more.
        let policy = Policy::closed(&owner.id.canonical());
        Self::start_policed(
            provider, store, owner, rights, declared, kinds, words, natives, limits, policy,
        )
    }

    /// As [`ObjectHost::start_composed`], under `policy`: the per-record `sees` rules and the `ai_access` ceilings. EVERY read path asks
    /// the rule once per record (a record the reader does not see is not there), every write and every native on the unit asks it too,
    /// and the shared words refuse a sender the ceiling does not open. The service that reads a sheet always passes one, so a sheet with
    /// no `sees` is owner only.
    ///
    /// # Errors
    /// [`StartProblem`]: see [`handlers_policed`] and [`with_natives`].
    #[allow(clippy::too_many_arguments)] // the parts of one start; a struct would only rename them
    pub fn start_policed(
        provider: &str,
        store: Arc<dyn Store>,
        owner: PersonRef,
        rights: HostRights,
        declared: Declaration,
        kinds: Vec<HostedKind>,
        words: &[Arc<dyn RecordWord<HostUnit>>],
        natives: Natives,
        limits: &PartLimits,
        policy: Policy,
    ) -> Result<Self, StartProblem> {
        let (natives, pages, facts) = natives.split(&kinds)?;
        let secrets = SecretArgs::from_kinds(&kinds);
        let parts = Arc::new(PartKinds::of(&kinds, limits));
        let natives = natives.inheriting(
            &kinds,
            &declared,
            (!policy.is_open()).then(|| policy.ceilings()),
        )?;
        let handlers = with_natives(
            handlers_policed(
                &kinds,
                words,
                &rights,
                limits,
                (!policy.is_open()).then(|| policy.ceilings()),
            )?,
            natives,
            &declared,
            &secrets,
        )?;
        let rights = rights.under(&policy).guarding(secret_fields(&kinds));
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
            policy,
            pages,
            facts,
            forms: Vec::new(),
        })
    }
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

    fn forms(&self) -> Vec<fs_kernel_interfaces::module::FormEntry> {
        self.forms.clone()
    }

    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        if let Some(answer) = self.pages.answer(cx, &self.unit(cx), &query).await {
            return answer;
        }
        let reading = Reading::of(self.enforcing(), &self.store, cx);
        page_of(
            self.store.as_ref(),
            &self.kinds,
            &self.parts,
            &self.texts,
            &query,
            Reading::in_person(cx),
            &reading,
        )
        .await
    }

    async fn blob(&self, cx: &Context, record: &str, _field: &str) -> Result<Blob, Refusal> {
        // The byte path asks `sees` before anything else: a record the reader does not see answers as one that is not there.
        let reading = Reading::of(self.enforcing(), &self.store, cx);
        if !reading.admits_record(self.store.as_ref(), record).await {
            return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"));
        }
        Err(unsupported("blob"))
    }

    async fn changes(&self, cx: &Context, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        let reading = Reading::of(self.enforcing(), &self.store, cx);
        changes_of(self.store.as_ref(), cx, &query, &reading).await
    }

    fn feed(&self, sink: ChangeFeed) {
        // M3: the contract hands the feed no context, so it cannot be cut by `sees` per follower, and a `ChangeRef` names the record. A
        // host under a policy therefore pushes NOTHING (followers poll `changes()`, which is cut per reader); no record id, kind or
        // content leaves through here. Only the open policy of the tests follows the store.
        if self.enforcing().is_some() {
            drop(sink);
            return;
        }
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
        let unit = HostUnit::new(Arc::clone(&self.store), by_of(cx, &self.owner, None))
            .with_parts(Arc::clone(&self.parts))
            .with_texts(Arc::clone(&self.texts))
            .with_facts(Arc::clone(&self.facts));
        match self.enforcing() {
            Some(policy) => unit.with_guard(
                Guard::new(
                    Arc::clone(policy.sees()),
                    Arc::clone(&self.store),
                    Reader::of(cx),
                )
                .with_ceilings(policy.ceilings().clone()),
            ),
            None => unit,
        }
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
