//! A native word that REPLACES a generic word of its kind cannot be weaker than the word it replaces.
//!
//! Pattern: Decorator + Specification - the host wraps the native in the `ai_access` check of the kind (the same `admits_write` the generic
//! word asks before it runs) and refuses the start when the audience the sheet declares for the native is wider than the audience of the
//! generic word under the kind's ceiling (shown = admitted, never wider). Deviation: none.
//!
//! The generic words do not require `expect`: the host reads it when it is sent (a stale revision is a conflict), so there is nothing to
//! inherit there; `human_only` and the AI bar are in the declared facts the door enforces.

use std::sync::Arc;

use fs_kernel_interfaces::module::{AiAccess as DoorAi, Applied, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};

use crate::limits::reason;
use crate::sees::AiCeilings;
use crate::start::problem;
use crate::{HostUnit, HostedKind, Natives, StartProblem, shipped_words};

/// The kind and the word a native key replaces: `<kind key>.<word>` of a hosted kind and a shipped word.
fn replaced<'a>(kinds: &'a [HostedKind], key: &str) -> Option<(&'a HostedKind, String)> {
    let words = shipped_words();
    kinds.iter().find_map(|hosted| {
        let word = key.strip_prefix(&format!("{}.", hosted.key))?;
        words
            .iter()
            .any(|w| w.key() == word)
            .then(|| (hosted, word.to_owned()))
    })
}

/// A native under the `ai_access` check of the generic word it replaces (the same call the generic word makes before it runs).
struct Inheriting {
    inner: Box<dyn Handler<HostUnit>>,
    ceilings: Option<Arc<AiCeilings>>,
    kind: String,
    word: String,
}

impl Keyed for Inheriting {
    fn key(&self) -> &str {
        self.inner.key()
    }
}

impl Handler<HostUnit> for Inheriting {
    fn run<'a>(&'a self, state: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        let initiator = sent.who().initiator();
        let open = match &self.ceilings {
            Some(ceilings) => ceilings.admits_write(&self.kind, &self.word, initiator),
            // no policy: the safe default of an unpoliced host is no AI at all
            None => initiator != fs_kernel_interfaces::module::Initiator::Ai,
        };
        if !open {
            return Box::pin(async { Err(Refusal::saying(&kinds::FORBIDDEN, "ai-not-allowed")) });
        }
        self.inner.run(state, sent)
    }
}

impl Natives {
    /// The natives, each one that replaces a generic word made as strict as that word: its declared audience may not be wider, and it runs
    /// under the kind's `ai_access` check.
    ///
    /// # Errors
    /// `host.start.native-weaker`: the sheet declares a replacing native open to an AI (or without the bar) where the generic word is
    /// barred under the kind's ceiling.
    pub(crate) fn inheriting(
        mut self,
        hosted: &[HostedKind],
        declared: &Declaration,
        ceilings: Option<&AiCeilings>,
    ) -> Result<Self, StartProblem> {
        let shared = ceilings.map(|c| Arc::new(c.clone()));
        let mut made: Vec<Box<dyn Handler<HostUnit>>> = Vec::new();
        for native in self.handlers.drain(..) {
            let Some((kind, word)) = replaced(hosted, native.key()) else {
                made.push(native);
                continue;
            };
            let name = kind.kind.description().name.clone();
            let barred = ceilings.is_none_or(|c| !c.opens_word(&name, &word));
            let facts = declared.get(native.key());
            // a native with NO declared facts is as open as it can be: it is refused where the generic word is barred (fail closed)
            let as_strict = !barred
                || facts.is_some_and(|f| f.ai == DoorAi::Barred || f.human_only || f.seat_only);
            if !as_strict {
                return Err(problem(reason::NATIVE_WEAKER, &kind.key, native.key()));
            }
            made.push(Box::new(Inheriting {
                inner: native,
                ceilings: shared.clone(),
                kind: name,
                word,
            }));
        }
        self.handlers = made;
        Ok(self)
    }
}
