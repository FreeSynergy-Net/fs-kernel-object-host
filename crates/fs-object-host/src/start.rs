//! The start of the host: one handler per joined word of every kind, or no start.
//!
//! Pattern: Registry (`Handlers`) built from data - the sheets say which kinds are served and which words each joined; this module
//! only makes sure every one of them can be served (fail closed, M11): a joined word without a word object, a rule that names a
//! maker nobody knows, or two handlers for one key do not start the host.

use std::fmt;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{Handler, Handlers, Keyed, Reply, Stamped};
use fs_record_words::{RecordWord, ResolvedKind, record_words};

use crate::limits::reason;
use crate::sees::AiCeilings;
use crate::{HostRights, HostUnit, PartKinds, PartLimits, SecretArgs, WordHandler};

/// One kind the host serves: the key its commands start with, its resolved description and the field that names a record.
#[derive(Clone)]
pub struct HostedKind {
    /// The first part of its command keys.
    pub key: String,
    /// The resolved kind, with the words it joined, its rules and its owned parts.
    pub kind: Arc<ResolvedKind>,
    /// The forms that list this kind (`catalog/forms.json`), as the sheet says them: a page asked for one of them answers from this kind.
    pub forms: Vec<String>,
}

/// Why the host does not start. `says` is the NAME of the text object of the operator's line; the rest is data for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartProblem {
    /// The name of the text object.
    pub says: &'static str,
    /// The kind key it is about.
    pub kind: String,
    /// The word or maker key it is about.
    pub part: String,
}

impl fmt::Display for StartProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.says, self.kind, self.part)
    }
}

impl std::error::Error for StartProblem {}

pub(crate) fn problem(says: &'static str, kind: &str, part: &str) -> StartProblem {
    StartProblem {
        says,
        kind: kind.into(),
        part: part.into(),
    }
}

/// The handlers of every joined word of `kinds`, the words being `words` (one object per word key). `_bound` is the proof that a
/// rights rule was found BY NAME (S1 catalog): no handler is made for a host without one.
///
/// # Errors
/// [`StartProblem`]: a joined word has no word object, a rule names an unknown maker, or a command key is taken twice.
pub fn handlers_of(
    kinds: &[HostedKind],
    words: &[Arc<dyn RecordWord<HostUnit>>],
    bound: &HostRights,
) -> Result<Handlers<HostUnit>, StartProblem> {
    handlers_with_parts(kinds, words, bound, &PartLimits::default())
}

/// As [`handlers_of`], with the ceilings `limits` for the owned parts a create or update of a kind may carry (`max_parts` of the sheet).
///
/// # Errors
/// [`StartProblem`]: as [`handlers_of`].
pub fn handlers_with_parts(
    kinds: &[HostedKind],
    words: &[Arc<dyn RecordWord<HostUnit>>],
    bound: &HostRights,
    limits: &PartLimits,
) -> Result<Handlers<HostUnit>, StartProblem> {
    handlers_policed(kinds, words, bound, limits, None)
}

/// As [`handlers_with_parts`], under the `ai_access` ceilings `ceilings` (`None`: the host asks nothing of an AI beyond the door).
///
/// # Errors
/// [`StartProblem`]: as [`handlers_of`].
pub fn handlers_policed(
    kinds: &[HostedKind],
    words: &[Arc<dyn RecordWord<HostUnit>>],
    _bound: &HostRights,
    limits: &PartLimits,
    ceilings: Option<&AiCeilings>,
) -> Result<Handlers<HostUnit>, StartProblem> {
    let parts = Arc::new(PartKinds::of(kinds, limits));
    if let Some(path) = parts.nested_secret() {
        return Err(problem("host.start.nested-secret", "", &path));
    }
    let mut handlers: Handlers<HostUnit> = Handlers::new();
    let secrets = SecretArgs::from_kinds(kinds);
    for hosted in kinds {
        if let Some(maker) = hosted.kind.unknown_makers().into_iter().next() {
            return Err(problem("host.start.unknown-maker", &hosted.key, &maker));
        }
        for joined in hosted.kind.words() {
            let word = words
                .iter()
                .find(|w| w.key() == joined)
                .ok_or_else(|| problem("host.start.no-word", &hosted.key, joined))?;
            let handler = WordHandler::floored(
                &hosted.key,
                Arc::clone(word),
                Arc::clone(&hosted.kind),
                secrets.clone(),
            )
            .composing(Arc::clone(&parts))
            .texting(Arc::new(limits.texts().clone()));
            let handler = match ceilings {
                Some(c) => handler.policed(Arc::new(c.clone())),
                None => handler,
            };
            let key = handler.key().to_owned();
            handlers
                .register(Box::new(handler))
                .map_err(|_| problem(reason::KEY_TAKEN, &hosted.key, &key))?;
        }
    }
    Ok(handlers)
}

/// What the operator line names as the kind of a refusal about a native word (it belongs to no hosted kind).
const NATIVE: &str = "native";

/// The shipped word objects, as the host holds them.
#[must_use]
pub fn shipped_words() -> Vec<Arc<dyn RecordWord<HostUnit>>> {
    record_words::<HostUnit>()
        .into_iter()
        .map(Arc::from)
        .collect()
}

/// One parameter a sheet declares for a command: the command key and the argument path as the sheet spells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredParam {
    /// The command key (`group.nesting.request`).
    pub key: String,
    /// The path of the argument.
    pub path: String,
}

/// The native part of a hybrid module: the handlers of the words it answers itself and the parameters the sheet declares for them.
/// Pattern: Parameter Object (what a hybrid module hands in at start).
#[derive(Default)]
pub struct Natives {
    pub(crate) handlers: Vec<Box<dyn Handler<HostUnit>>>,
    pub(crate) params: Vec<DeclaredParam>,
    pub(crate) pages: Vec<Box<dyn crate::page_source::PageSource>>,
    pub(crate) projections: crate::Projections,
    pub(crate) history: std::collections::BTreeSet<String>,
}

impl Natives {
    /// No native word: a host of sheets only.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// These handlers, whose declared parameters are `params`. The start check trusts the `params` it is given (it is only an early
    /// refusal of a sheet that asks for a secret value); the real floor is [`Floored`] at run time, which looks at the arguments of every
    /// command that arrives.
    #[must_use]
    pub fn of(handlers: Vec<Box<dyn Handler<HostUnit>>>, params: Vec<DeclaredParam>) -> Self {
        Self {
            handlers,
            params,
            pages: Vec::new(),
            projections: crate::Projections::default(),
            history: std::collections::BTreeSet::new(),
        }
    }

    /// The same natives, writing the entries of these history kinds (kind KEYS, from [`JsonSheet::history_kinds`](crate::JsonSheet::history_kinds)):
    /// the host stamps `at` and `by` of every record such a native makes, from the stamp of the command, never from an argument.
    #[must_use]
    pub fn with_history(mut self, kinds: std::collections::BTreeSet<String>) -> Self {
        self.history = kinds;
        self
    }

    /// The same natives, reading these projections (see [`JsonSheet::projections`](crate::JsonSheet::projections)).
    #[must_use]
    pub fn with_projections(mut self, projections: crate::Projections) -> Self {
        self.projections = projections;
        self
    }

    /// The same natives, also answering these computed forms (a form no hosted kind lists; see [`PageSource`]).
    #[must_use]
    pub fn with_pages(mut self, pages: Vec<Box<dyn crate::page_source::PageSource>>) -> Self {
        self.pages = pages;
        self
    }
}

/// Pattern: Decorator - a native handler under the secret floor: a command that carries the VALUE of a `secret` field as an argument is
/// refused before the native word runs (the same refusal as the shared words), so no word of a hybrid module can take a secret value
/// through the host. Natives get ids; typed secret input goes through its own sink.
struct Floored {
    inner: Box<dyn Handler<HostUnit>>,
    secrets: SecretArgs,
}

impl Keyed for Floored {
    fn key(&self) -> &str {
        self.inner.key()
    }
}

impl Handler<HostUnit> for Floored {
    fn run<'a>(&'a self, state: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        if self.secrets.carries_command(sent) {
            return Box::pin(async {
                Err(Refusal::saying(
                    &kinds::BAD_ARGUMENTS,
                    "secret-through-host",
                ))
            });
        }
        Box::pin(async move {
            let unit = state.running(self.inner.key(), sent.at());
            self.inner.run(&unit, sent).await
        })
    }
}

/// Adds the native handlers of a hybrid module to `handlers`, each one under the secret floor, then checks that the handlers and
/// `declared` say the same (fail closed): a native key that a shared word already holds does not start (`host.start.key-taken`), a native
/// handler the sheet does not declare does not start, a native word whose declared parameters name a `secret` field does not start, and
/// a declared word with no handler does not start. With no natives this is the check of a host of sheets only.
///
/// # Errors
/// [`StartProblem`]: one of the cases above.
pub fn with_natives(
    mut handlers: Handlers<HostUnit>,
    natives: Natives,
    declared: &Declaration,
    secrets: &SecretArgs,
) -> Result<Handlers<HostUnit>, StartProblem> {
    for native in natives.handlers {
        let key = native.key().to_owned();
        let Some(facts) = declared.get(&key) else {
            return Err(problem(reason::NATIVE_UNDECLARED, NATIVE, &key));
        };
        if let Some(param) = natives
            .params
            .iter()
            .find(|p| p.key == key && secrets.names_secret(&facts.kind, &p.path))
        {
            return Err(problem(reason::NATIVE_SECRET_PARAM, NATIVE, &param.path));
        }
        let floored = Floored {
            inner: native,
            secrets: secrets.clone(),
        };
        handlers
            .register(Box::new(floored))
            .map_err(|_| problem(reason::KEY_TAKEN, NATIVE, &key))?;
    }
    if let Some(key) = declared.keys().find(|key| handlers.get(key).is_none()) {
        return Err(problem(reason::DECLARED_WITHOUT_HANDLER, NATIVE, key));
    }
    Ok(handlers)
}
