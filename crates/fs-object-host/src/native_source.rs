//! The hook of a hybrid module into the generic host service: the natives it brings, handed in at every start.
//!
//! Pattern: Strategy (`NativeSource`, one object per hybrid module) + Parameter Object (`NativeParts`, built only by its own methods).
//! The generic [`HostService`](crate::HostService) builds its host from the sheet; a module that also answers words itself and answers
//! computed forms hands these in here, so it does not copy the start (rights, policy, declaration, projections, history, forms).
//! The host keeps every floor; a module can supply NONE of them:
//! 1. every native handler is wrapped in the secret floor by the start (`with_natives`), after the module handed it in;
//! 2. the rights rule is the sheet's rule by name, the same for a native word as for any other word (a person who is not allowed is
//!    refused);
//! 3. every declared native word joins the declaration under the audience of a shared word (barred for an AI), the host chooses it;
//! 4. the parameters the sheet declares for the words are read from the sheet by the host;
//! 5. a clash is no start: a native key a kind of the sheet declares, a key twice, a handler without a declared word, a declared word
//!    without a handler, a computed form a sheet form already names.
//!
//! Deviation: none.

use fs_kernel_interfaces::module::CommandFacts;
use fs_kernel_interfaces::object::{CommandKey, Handler, KindName};
use fs_kernel_types::CheckedName as _;

use crate::declare::audience_of;
use crate::limits::reason;
use crate::start::problem;
use crate::{DeclaredParam, HostUnit, HostedKind, Natives, PageSource, StartProblem};

/// One word a module answers itself, as `commands.toml` says it: the command key, the kind of the object it is about and the AS2 activity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeWord {
    key: String,
    object: String,
    activity: String,
}

impl NativeWord {
    /// The word `key` (`group.verb`) about `object` (a kind name) as AS2 `activity` (`Create`, `Add`, ...).
    #[must_use]
    pub fn new(key: &str, object: &str, activity: &str) -> Self {
        Self {
            key: key.into(),
            object: object.into(),
            activity: activity.into(),
        }
    }

    /// The command key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
}

/// What a hybrid module brings to the host: the handlers of its words, the parameters the sheet declares for them, the computed
/// forms and the declared words. Private fields: the host is handed the parts only through this type, and wraps every handler in the
/// secret floor itself.
#[derive(Default)]
pub struct NativeParts {
    handlers: Vec<Box<dyn Handler<HostUnit>>>,
    pages: Vec<Box<dyn PageSource>>,
    words: Vec<NativeWord>,
}

impl NativeParts {
    /// No native part (the host of sheets only).
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// These handlers. The parameters the sheet declares for them (`JsonSheet::declared_params`) are the HOST's own: it reads them
    /// from the sheet and checks them against the secret floor; a module cannot hand in other ones.
    #[must_use]
    pub fn with_handlers(mut self, handlers: Vec<Box<dyn Handler<HostUnit>>>) -> Self {
        self.handlers = handlers;
        self
    }

    /// These computed forms.
    #[must_use]
    pub fn with_pages(mut self, pages: Vec<Box<dyn PageSource>>) -> Self {
        self.pages = pages;
        self
    }

    /// These words, declared by the host together with the words of the sheet's kinds.
    #[must_use]
    pub fn with_words(mut self, words: Vec<NativeWord>) -> Self {
        self.words = words;
        self
    }

    /// The facts of the declared words, under the audience of a shared word, after the checks that no key is taken twice or by a kind
    /// of the sheet (`taken`: every key the sheet's kinds declare).
    ///
    /// # Errors
    /// [`StartProblem`]: `host.start.native-word-twice`, `host.start.native-word-taken` or `host.start.native-word-bad` (a key or a
    /// kind name that is no name).
    pub(crate) fn facts(&self, taken: &[String]) -> Result<Vec<CommandFacts>, StartProblem> {
        let mut seen: Vec<&str> = Vec::new();
        let mut facts = Vec::new();
        for word in &self.words {
            if seen.contains(&word.key.as_str()) {
                return Err(problem(reason::NATIVE_WORD_TWICE, "native", &word.key));
            }
            if taken.contains(&word.key) {
                return Err(problem(reason::NATIVE_WORD_TAKEN, "native", &word.key));
            }
            seen.push(&word.key);
            let bad = || problem(reason::NATIVE_WORD_BAD, "native", &word.key);
            let key = CommandKey::parse(&word.key).map_err(|_| bad())?;
            let object = KindName::parse(&word.object).map_err(|_| bad())?;
            facts.push(audience_of(CommandFacts::new(key, object, &word.activity)));
        }
        Ok(facts)
    }

    /// The declaration of the host: the words of every hosted kind under `ceilings`, plus the declared native words (checked as
    /// [`Self::facts`] says).
    ///
    /// # Errors
    /// The refusal of a kind's facts or of the declaration, or the [`StartProblem`] of a native word, as an `io::Error`.
    pub(crate) fn declaration(
        &self,
        kinds: &[HostedKind],
        ceilings: &crate::sees::AiCeilings,
    ) -> std::io::Result<fs_kernel_interfaces::module::Declaration> {
        let other = |e: &dyn std::fmt::Debug| std::io::Error::other(format!("{e:?}"));
        let mut facts = Vec::new();
        for hosted in kinds {
            facts.extend(crate::facts_under(hosted, ceilings).map_err(|e| other(&e))?);
        }
        let taken: Vec<String> = facts.iter().map(|f| f.key.to_string()).collect();
        facts.extend(self.facts(&taken).map_err(|e| other(&e))?);
        fs_kernel_interfaces::module::Declaration::of(facts).map_err(|e| other(&e))
    }

    /// The natives for the start: the module's handlers under the parameters of the SHEET, and its computed forms.
    pub(crate) fn into_natives(self, params: Vec<DeclaredParam>) -> Natives {
        Natives::of(self.handlers, params).with_pages(self.pages)
    }
}

/// A hybrid module as the generic host service sees it. Called on EVERY start of the host's parts (the sample start and `open` each
/// ask), so the answers must be equal; it hands out fresh handlers each time because a handler is not Clone.
pub trait NativeSource: Send + Sync {
    /// The natives for the kinds the sheet hosts.
    fn parts(&self, kinds: &[HostedKind]) -> NativeParts;
}

impl crate::HostService {
    /// The same service for a HYBRID module: `source` hands in its natives at every start; the host keeps every floor (see
    /// [`NativeParts`](crate::NativeParts)). One source per service: the last wins.
    #[must_use]
    pub fn with_natives(mut self, source: std::sync::Arc<dyn NativeSource>) -> Self {
        self.natives = Some(source);
        self
    }
}
