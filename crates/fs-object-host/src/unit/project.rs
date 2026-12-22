//! The projection reads of a native: the declared fields of the records of a kind, with the host's own authority.
//!
//! Pattern: Facade over the store under a declared shape (see `crate::projection`). Not bound to the asker's `sees` and `ai_access`: the
//! field list is the control. An unknown projection or kind, an unknown record, a record that is trashed or has no name, and a part all
//! answer ONE refusal (`unknown-record`), so nothing tells which of them it was. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::Utc;
use fs_objects::{Query, StoredObject};

use super::{HostUnit, LIST_PAGE_MAX, Running};
use crate::failure::of_error;
use crate::map::{PART_OF, fields_of, is_trashed, object_id};
use crate::projection::{Match, ProjectedPage, ProjectedRow, Shape};
use crate::sees::SEES_SCAN_DEFAULT;
use crate::store_shelf::LAYER_FIELD;

fn nothing() -> Refusal {
    Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record")
}

fn row_of(object: &StoredObject, shape: &Shape) -> ProjectedRow {
    let held = fields_of(&object.content);
    ProjectedRow {
        id: format!("urn:uuid:{}", object.envelope.id),
        fields: shape
            .fields
            .iter()
            .filter_map(|f| held.get(f).map(|v| (f.clone(), v.clone())))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// A record that has a name: the naming field holds a value (a kind with no naming field names every record).
fn named(object: &StoredObject, shape: &Shape) -> bool {
    shape.naming.as_ref().is_none_or(|field| {
        fields_of(&object.content)
            .get(field)
            .is_some_and(|v| v.iter().any(|t| !t.is_empty()))
    })
}

/// A record of a person's own: not in the trash, no part, and neither a sample nor a shipped row (those are nobody's).
fn real(object: &StoredObject) -> bool {
    !is_trashed(object)
        && !object.index.contains_key(PART_OF)
        && !object.index.contains_key(LAYER_FIELD)
}

impl HostUnit {
    /// The same unit with what the sheet says (the projections `project_get` and `project_find` may read, the history kinds).
    #[must_use]
    pub(crate) fn with_facts(mut self, facts: Arc<crate::projection::SheetFacts>) -> Self {
        self.facts = facts;
        self
    }

    /// The same unit for the native word `word`, whose command carries the stamp time `at`.
    pub(crate) fn running(&self, word: &str, at: Utc) -> Self {
        Self {
            running: Some(Running {
                word: Arc::from(word),
                at,
            }),
            ..self.clone()
        }
    }

    /// The declared fields of ONE record of `kind` (a kind KEY) under the projection `name`.
    ///
    /// The projections of a unit are the sheet's and only the host sets them; nothing outside the crate can put its own on a unit:
    ///
    /// ```compile_fail,E0624
    /// fn forge(unit: fs_object_host::HostUnit, own: std::sync::Arc<fs_object_host::Projections>) {
    ///     let _ = unit.with_facts(own);
    /// }
    /// ```
    ///
    /// # Errors
    /// `unknown-record`: no such projection, kind or record, a trashed record, a part, or a record with no name (all alike).
    pub async fn project_get(
        &self,
        name: &str,
        kind: &str,
        record: &str,
    ) -> Result<ProjectedRow, Refusal> {
        let shape = self
            .facts
            .projections
            .shape(name, kind, self.running.as_ref().map(|r| &*r.word))
            .ok_or_else(nothing)?;
        let id = object_id(record).ok_or_else(nothing)?;
        let object = self
            .store
            .get(id)
            .await
            .map_err(|e| of_error(&e))?
            .filter(|o| o.content_type == shape.type_name)
            .filter(real)
            .filter(|o| named(o, shape))
            .ok_or_else(nothing)?;
        Ok(row_of(&object, shape))
    }

    /// The records of `kind` that match `by`, in id order, from after the id `after`, at most `limit` (never over [`LIST_PAGE_MAX`]),
    /// each with the declared fields only. A `Field` match names a declared field. At most `SEES_SCAN_DEFAULT` records of the kind are
    /// looked at; a kind with more is refused, never cut silently.
    ///
    /// # Errors
    /// `unknown-record`: no such projection or kind, or a `Field` match on a field the projection does not list. `bad-arguments`
    /// `scan-ceiling`: the kind holds more records than the ceiling.
    pub async fn project_find(
        &self,
        name: &str,
        kind: &str,
        by: &Match,
        after: Option<&str>,
        limit: usize,
    ) -> Result<ProjectedPage, Refusal> {
        let shape = self
            .facts
            .projections
            .shape(name, kind, self.running.as_ref().map(|r| &*r.word))
            .ok_or_else(nothing)?;
        if let Match::Field(field, _) = by
            && !shape.fields.contains(field)
        {
            return Err(nothing());
        }
        let ceiling = self
            .guard
            .as_ref()
            .map_or(SEES_SCAN_DEFAULT, crate::sees::Guard::scan);
        let raw = self
            .store
            .query(&Query::new().of_type(&shape.type_name).limit(ceiling + 1))
            .await
            .map_err(|e| of_error(&e))?;
        // the RAW count decides: a trashed, part or layer row among the first `ceiling + 1` must not hide that there are more
        if raw.len() > ceiling {
            return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "scan-ceiling"));
        }
        let mut all: Vec<StoredObject> = raw.into_iter().filter(real).collect();
        all.sort_by_key(|o| format!("urn:uuid:{}", o.envelope.id));
        let matching = |o: &StoredObject| match by {
            Match::Text(text) => {
                let wanted = text.to_lowercase();
                shape.naming.as_ref().is_some_and(|field| {
                    fields_of(&o.content)
                        .get(field)
                        .is_some_and(|v| v.iter().any(|t| t.to_lowercase().contains(&wanted)))
                })
            }
            Match::Field(field, value) => fields_of(&o.content)
                .get(field)
                .is_some_and(|v| v.iter().any(|t| t == value)),
        };
        let found: Vec<ProjectedRow> = all
            .iter()
            .filter(|o| named(o, shape) && matching(o))
            .map(|o| row_of(o, shape))
            .filter(|r| after.is_none_or(|a| r.id.as_str() > a))
            .collect();
        let size = limit.clamp(1, LIST_PAGE_MAX);
        let more = found.len() > size;
        let rows: Vec<ProjectedRow> = found.into_iter().take(size).collect();
        let next = more.then(|| rows.last().map(|r| r.id.clone())).flatten();
        Ok(ProjectedPage { rows, next })
    }
}
