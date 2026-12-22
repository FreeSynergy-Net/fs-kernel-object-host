//! The start of the host: one handler per joined word of every kind, or no start.
//!
//! Pattern: Registry (`Handlers`) built from data - the sheets say which kinds are served and which words each joined; this module
//! only makes sure every one of them can be served (fail closed, M11): a joined word without a word object, a rule that names a
//! maker nobody knows, or two handlers for one key do not start the host.

use std::fmt;
use std::sync::Arc;

use fs_kernel_interfaces::module::Declaration;
use fs_kernel_interfaces::object::{Handler, Handlers, Keyed};
use fs_record_words::{RecordWord, ResolvedKind, record_words};

use crate::limits::reason;
use crate::{HostRights, HostUnit, WordHandler};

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
    _bound: &HostRights,
) -> Result<Handlers<HostUnit>, StartProblem> {
    let mut handlers: Handlers<HostUnit> = Handlers::new();
    for hosted in kinds {
        if let Some(maker) = hosted.kind.unknown_makers().into_iter().next() {
            return Err(problem("host.start.unknown-maker", &hosted.key, &maker));
        }
        for joined in hosted.kind.words() {
            let word = words
                .iter()
                .find(|w| w.key() == joined)
                .ok_or_else(|| problem("host.start.no-word", &hosted.key, joined))?;
            let handler = WordHandler::new(&hosted.key, Arc::clone(word), Arc::clone(&hosted.kind));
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

/// Adds the native handlers of a hybrid module (a module that serves hosted kinds AND words of its own) to `handlers`, then checks that
/// the handlers and `declared` say the same (fail closed): a native key that a shared word already holds does not start
/// (`host.start.key-taken`), a native handler the sheet does not declare does not start, and a declared word with no handler does not
/// start. With no natives this is the check of a host of sheets only.
///
/// # Errors
/// [`StartProblem`]: one of the three cases above.
pub fn with_natives(
    mut handlers: Handlers<HostUnit>,
    natives: Vec<Box<dyn Handler<HostUnit>>>,
    declared: &Declaration,
) -> Result<Handlers<HostUnit>, StartProblem> {
    for native in natives {
        let key = native.key().to_owned();
        if declared.get(&key).is_none() {
            return Err(problem(reason::NATIVE_UNDECLARED, NATIVE, &key));
        }
        handlers
            .register(native)
            .map_err(|_| problem(reason::KEY_TAKEN, NATIVE, &key))?;
    }
    if let Some(key) = declared.keys().find(|key| handlers.get(key).is_none()) {
        return Err(problem(reason::DECLARED_WITHOUT_HANDLER, NATIVE, key));
    }
    Ok(handlers)
}
