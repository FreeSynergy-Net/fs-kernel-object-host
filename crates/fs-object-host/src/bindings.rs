//! Which workflow a word starts for a kind: the binding walk up the extends graph (cut §5a), resolved once.
//!
//! Pattern: Chain of Responsibility up the extends graph - the nearest binding of the word wins; two nearest bindings that name
//! different workflows are a CONFLICT, refused (never decided by the order of the parents). Deviation: none.
//!
//! The bindings are data (the metadata `for` and `word` of the workflow objects, root bindings on `Object`); this module only walks
//! them. Where they are read from (the workflow catalog) and the settings `action.<word>` that chooses another one are the
//! callers' business.

use std::collections::{BTreeMap, BTreeSet};

use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::{CommandWord, WorkflowName};

/// Pattern: Value Object - the workflow `workflow` is bound to the word `word` of the kind `kind` (and every kind below it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    kind: KindName,
    word: CommandWord,
    workflow: WorkflowName,
}

impl Binding {
    /// The binding of `word` on `kind` to `workflow`.
    #[must_use]
    pub fn new(kind: KindName, word: CommandWord, workflow: WorkflowName) -> Self {
        Self {
            kind,
            word,
            workflow,
        }
    }
}

/// Pattern: Port - the kinds a kind extends (its direct parents; none for a root).
pub trait Ancestry {
    /// The direct parents of `kind`.
    fn parents(&self, kind: &KindName) -> Vec<KindName>;
}

impl Ancestry for BTreeMap<KindName, Vec<KindName>> {
    fn parents(&self, kind: &KindName) -> Vec<KindName> {
        self.get(kind).cloned().unwrap_or_default()
    }
}

/// Why a word has no single answer: two nearest bindings name different workflows. The kind's own sheet binds the word to settle it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingConflict {
    /// The kind asked about.
    pub kind: KindName,
    /// The word with two answers.
    pub word: CommandWord,
    /// The workflows that compete, in name order.
    pub workflows: Vec<WorkflowName>,
}

/// Pattern: Registry - the bindings of all workflow objects, asked per kind and word.
#[derive(Clone, Debug, Default)]
pub struct Bindings(Vec<Binding>);

impl Bindings {
    /// The registry of `bindings`.
    #[must_use]
    pub fn of(bindings: Vec<Binding>) -> Self {
        Self(bindings)
    }

    /// `kind` and everything it extends, however far.
    fn line_of(kind: &KindName, ancestry: &dyn Ancestry) -> BTreeSet<KindName> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![kind.clone()];
        while let Some(next) = todo.pop() {
            if seen.insert(next.clone()) {
                todo.extend(ancestry.parents(&next));
            }
        }
        seen
    }

    /// The workflow `word` starts for `kind`: the nearest binding of the kind or of what it extends; `None` when nothing binds it.
    ///
    /// # Errors
    /// [`BindingConflict`]: the nearest bindings, from kinds that do not extend each other, name different workflows (or one kind
    /// binds the word twice to different workflows).
    pub fn answer(
        &self,
        kind: &KindName,
        word: &CommandWord,
        ancestry: &dyn Ancestry,
    ) -> Result<Option<WorkflowName>, BindingConflict> {
        let line = Self::line_of(kind, ancestry);
        let found: Vec<&Binding> = self
            .0
            .iter()
            .filter(|b| &b.word == word && line.contains(&b.kind))
            .collect();
        // Nearest = no other found binding sits on a kind that extends this one's kind.
        let nearest = found.iter().filter(|b| {
            !found
                .iter()
                .any(|o| o.kind != b.kind && Self::line_of(&o.kind, ancestry).contains(&b.kind))
        });
        let workflows: BTreeSet<WorkflowName> = nearest.map(|b| b.workflow.clone()).collect();
        let mut names = workflows.into_iter();
        match (names.next(), names.next()) {
            (None, _) => Ok(None),
            (Some(only), None) => Ok(Some(only)),
            (Some(first), Some(second)) => Err(BindingConflict {
                kind: kind.clone(),
                word: word.clone(),
                workflows: [first, second].into_iter().chain(names).collect(),
            }),
        }
    }
}
