//! A COMPUTED form: a page of records the module builds itself, not read from the store as one kind.
//!
//! Pattern: Strategy (`PageSource`, one object per computed form, registered with the natives at start) behind the same `ModuleRead::page`
//! as every kind. The host only routes: a form no hosted kind lists and a source names is answered by that source, over the reader-bound
//! [`HostUnit`] (every read through it passes `sees`), and ONLY for a person (or a run a person started): an AI, a bot, a neighbour seat
//! and a module seat are told what is told of a form nobody has (fail closed; nothing here opens a read for them). A form named by a hosted
//! kind AND a source, or by two sources, is no start (`host.start.form-taken`). Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use async_trait::async_trait;
use fs_kernel_interfaces::module::{Context, Page, PageQuery, Refusal, kinds};

use std::sync::Arc;

use crate::limits::reason;
use crate::projection::SheetFacts;
use crate::sees::{Reader, Seat};
use crate::start::problem;
use crate::{HostUnit, HostedKind, Natives, StartProblem};

/// Pattern: Strategy - one computed form. A native module hands these in with [`Natives::with_pages`](crate::Natives::with_pages).
#[async_trait(?Send)]
pub trait PageSource: Send + Sync {
    /// The form this source answers (a name the module's sheet shows; never the name of a hosted kind's form).
    fn form(&self) -> &str;

    /// The page for `query`, read through `unit` (bound to the asker: no record it may not see is read). Paging, the limit and the
    /// cursor are the source's own; the host adds nothing to the answer.
    async fn page(&self, unit: &HostUnit, query: &PageQuery) -> Result<Page, Refusal>;
}

/// The computed forms of one host.
#[derive(Default)]
pub(crate) struct PageSources(Vec<Box<dyn PageSource>>);

impl PageSources {
    pub(crate) fn of(sources: Vec<Box<dyn PageSource>>) -> Self {
        Self(sources)
    }

    /// The first form named twice, or named by one of `taken`.
    pub(crate) fn clash<'a>(&'a self, taken: &[&str]) -> Option<&'a str> {
        let mut seen: Vec<&str> = taken.to_vec();
        for source in &self.0 {
            if seen.contains(&source.form()) {
                return Some(source.form());
            }
            seen.push(source.form());
        }
        None
    }

    /// The answer of the source of `query.form`, `None` when no source has it (then the form is a hosted kind's or nobody's).
    pub(crate) async fn answer(
        &self,
        cx: &Context,
        unit: &HostUnit,
        query: &PageQuery,
    ) -> Option<Result<Page, Refusal>> {
        let source = self.0.iter().find(|s| s.form() == query.form)?;
        if Reader::of(cx).seat() != Seat::Person {
            return Some(Err(Refusal::saying(&kinds::UNKNOWN_FORM, "unknown-form")));
        }
        Some(source.page(unit, query).await)
    }
}

impl Natives {
    /// The natives without the computed forms and the projections, and those two: the forms are checked against the forms of `kinds`
    /// (a form named by a hosted kind or by two sources is no start `host.start.form-taken`).
    ///
    /// # Errors
    /// [`StartProblem`] `host.start.form-taken`.
    pub(crate) fn split(
        mut self,
        kinds: &[HostedKind],
    ) -> Result<(Self, PageSources, Arc<SheetFacts>), StartProblem> {
        let pages = PageSources::of(std::mem::take(&mut self.pages));
        let taken: Vec<&str> = kinds
            .iter()
            .flat_map(|k| k.forms.iter().map(String::as_str))
            .collect();
        if let Some(form) = pages.clash(&taken) {
            return Err(problem(reason::FORM_TAKEN, "", form));
        }
        let keys: Vec<&str> = self.handlers.iter().map(|h| h.key()).collect();
        if let Some(word) = self.projections.unknown_word(&keys) {
            return Err(problem(reason::SHEET_PROJECTION, "", word));
        }
        let history = kinds
            .iter()
            .filter(|k| self.history.contains(&k.key))
            .map(|k| k.kind.description().name.clone())
            .collect();
        let facts = Arc::new(SheetFacts {
            projections: std::mem::take(&mut self.projections),
            history,
        });
        Ok((self, pages, facts))
    }
}
