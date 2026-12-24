//! The recursive part of a part plan: the writes of a planned list, one list planned top-down (depth and count checked on every write)
//! and one part planned with the parts it holds.
//!
//! Pattern: Plan (see the parent module). Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_objects::Write as StoreWrite;
use fs_record_words::{ReadOnly, checked_fields, require_complete};

use super::{Entry, MADE_BY_THE_STORE, Planned, PlannedField, StoredTree, bad, stored};
use crate::map::{fields_of, object_id, record_id};
use crate::parts::{Composed, PartKinds};
use crate::sample::Sampling;
use crate::store_shelf::refuse_layer_named;

/// The writes of one planned list and of the lists below its parts, in the order: the part, then what it holds.
pub(super) fn apply_field(field: &PlannedField, owner: &str, writes: &mut Vec<StoreWrite>) {
    for part in &field.parts {
        if part.changed() {
            writes.push(StoreWrite::Put {
                object: stored(&field.composed, part, owner),
                expect: None,
            });
        }
        for below in &part.below {
            apply_field(below, &record_id(part.id), writes);
        }
    }
    // the parts below a dropped part go with it (they are in `dropped`, ids only)
    writes.extend(field.dropped.iter().map(|id| StoreWrite::Delete {
        id: *id,
        expect: None,
    }));
}

/// The refusal of a list that is over its bound: the caller's arguments (`bad-arguments`) when nothing stored is over the bound, its own
/// code `condition-not-met` with the word `stored-tree-over-bound` when the STORED tree is (the bound was lowered after it was written; reads
/// stay possible, writes that keep it over the bound are refused until it is back under).
fn over_stored(existing: &[StoredTree], says: &'static str) -> Refusal {
    if existing.is_empty() {
        bad(says)
    } else {
        Refusal::saying(&kinds::CONDITION_NOT_MET, "stored-tree-over-bound")
    }
}

/// One list of parts, planned top-down: depth and count are checked here, on every write, before anything is written.
#[allow(clippy::too_many_arguments)] // one recursion, the bounds ride with it
pub(super) fn plan_field(
    kinds: &PartKinds,
    composed: &Composed,
    existing: &[StoredTree],
    entries: Vec<Entry>,
    sampling: Option<&Sampling>,
    depth: usize,
    max_total: usize,
    count: &mut usize,
) -> Result<PlannedField, Refusal> {
    if depth > kinds.max_depth() {
        // stored parts at this depth: the tree was written under a bound that was lowered later, the caller's words are not wrong
        return Err(over_stored(existing, "part-too-deep"));
    }
    if entries.len() > composed.max {
        return Err(if existing.len() > composed.max {
            over_stored(existing, "too-many-parts")
        } else {
            bad("too-many-parts")
        });
    }
    if entries.len() > 1 && !composed.multiple {
        return Err(bad("two values for a one-value field"));
    }
    if entries.is_empty() && composed.required {
        return Err(bad("a required field is missing"));
    }
    let mut parts: Vec<Planned> = Vec::new();
    for entry in entries {
        *count += 1;
        if *count > max_total {
            return Err(bad("too-many-parts"));
        }
        parts.push(planned(
            kinds, composed, existing, entry, &parts, sampling, depth, max_total, count,
        )?);
    }
    let mut dropped = Vec::new();
    for tree in existing
        .iter()
        .filter(|t| !parts.iter().any(|p| p.id == t.object.envelope.id))
    {
        tree.all_ids(&mut dropped);
    }
    Ok(PlannedField {
        composed: composed.clone(),
        parts,
        dropped,
    })
}

#[allow(clippy::too_many_arguments)] // one recursion, the bounds ride with it
fn planned(
    kinds: &PartKinds,
    composed: &Composed,
    existing: &[StoredTree],
    entry: Entry,
    before: &[Planned],
    sampling: Option<&Sampling>,
    depth: usize,
    max_total: usize,
    count: &mut usize,
) -> Result<Planned, Refusal> {
    let unknown = || Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record");
    let (id, was) = if let Some(text) = &entry.id {
        let id = object_id(text).ok_or_else(unknown)?;
        let was = existing
            .iter()
            .find(|t| t.object.envelope.id == id)
            .ok_or_else(unknown)?;
        if before.iter().any(|p| p.id == id) {
            return Err(bad("one part twice"));
        }
        (id, Some(was))
    } else {
        let derived = sampling.and_then(|s| s.part_id(&composed.field, before.len()));
        (derived.unwrap_or_default(), None)
    };
    refuse_layer_named(&entry.values)?;
    // The host's part has no `id` field a caller may name (the id is the entry's, `field[N].id`): an unknown field under every lock.
    if entry.values.contains_key(MADE_BY_THE_STORE) {
        return Err(bad("an unknown field"));
    }
    let lock = if was.is_some() {
        ReadOnly::Refused
    } else {
        ReadOnly::OnceStored
    };
    let mut content = was
        .map(|t| fields_of(&t.object.content))
        .unwrap_or_default();
    content.extend(checked_fields(&composed.part, &entry.values, lock)?);
    // the parts this part holds: the lists the entry names are planned (replacing the stored list); the others stay as they are
    let held = kinds.of_parent(&composed.part.description().name);
    let mut below = Vec::new();
    for (field, list) in entry.children {
        let Some(child) = held.iter().find(|c| c.field == field) else {
            return Err(bad("an unknown field"));
        };
        let stored_below: &[StoredTree] = was
            .and_then(|t| t.children.get(&field))
            .map_or(&[], Vec::as_slice);
        let planned_below = plan_field(
            kinds,
            child,
            stored_below,
            list,
            sampling,
            depth + 1,
            max_total,
            count,
        )?;
        content.insert(
            field,
            planned_below
                .parts
                .iter()
                .map(|p| record_id(p.id))
                .collect(),
        );
        below.push(planned_below);
    }
    require_complete(&composed.part, &content)?;
    Ok(Planned {
        id,
        before: was.map(|t| t.object.clone()),
        content,
        below,
    })
}
