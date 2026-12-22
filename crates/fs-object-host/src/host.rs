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
use crate::sees::{Guard, Policy, Reader, Reading};
use crate::sample::Sampling;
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
    store: Arc<dyn Store>,
    owner: PersonRef,
    kinds: Vec<HostedKind>,
    parts: Arc<PartKinds>,
    texts: Arc<TextFields>,
    feeds: Feeds,
    policy: Option<Policy>,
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
        Self::start_policed(
            provider, store, owner, rights, declared, kinds, words, natives, limits, None,
        )
    }

    /// As [`ObjectHost::start_composed`], under `policy`: the per-record `sees` rules and the `ai_access` ceilings. EVERY read path asks
    /// the rule once per record (a record the reader does not see is not there), every write and every native on the unit asks it too,
    /// and the shared words refuse a sender the ceiling does not open. `None` serves as before (only for a host that has no sheet policy;
    /// the service that reads a sheet always passes one, so a sheet with no `sees` is owner only).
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
        policy: Option<Policy>,
    ) -> Result<Self, StartProblem> {
        let secrets = SecretArgs::from_kinds(&kinds);
        let parts = Arc::new(PartKinds::of(&kinds, limits));
        let handlers = with_natives(
            handlers_policed(
                &kinds,
                words,
                &rights,
                limits,
                policy.as_ref().map(Policy::ceilings),
            )?,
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
            policy,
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

    /// The `ai_access` ceilings of the sheet (`None`: a host with no policy).
    pub(crate) fn ceilings(&self) -> Option<&crate::sees::AiCeilings> {
        self.policy.as_ref().map(Policy::ceilings)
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
        let reading = Reading::of(self.policy.as_ref(), &self.store, cx);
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
        let reading = Reading::of(self.policy.as_ref(), &self.store, cx);
        let object = match crate::map::object_id(record) {
            Some(id) => self.store.get(id).await.ok().flatten(),
            None => None,
        };
        let seen = match &object {
            Some(o) => {
                reading.admits_kind(&o.content_type)
                    && reading.visible(&crate::sees::Session::default(), o).await
            }
            None => false,
        };
        if !seen {
            return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"));
        }
        Err(unsupported("blob"))
    }

    async fn changes(&self, cx: &Context, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        let reading = Reading::of(self.policy.as_ref(), &self.store, cx);
        changes_of(self.store.as_ref(), cx, &query, &reading).await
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
        let unit = HostUnit::new(Arc::clone(&self.store), by_of(cx, &self.owner, None))
            .with_parts(Arc::clone(&self.parts))
            .with_texts(Arc::clone(&self.texts));
        match &self.policy {
            Some(policy) => unit.with_guard(Guard::new(
                Arc::clone(policy.sees()),
                Arc::clone(&self.store),
                Reader::of(cx),
            )),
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
