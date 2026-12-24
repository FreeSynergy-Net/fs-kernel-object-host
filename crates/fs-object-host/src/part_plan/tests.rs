//! The append-only floor of a part plan: a part of a history kind is never rewritten or dropped through its owner's list.
//!
//! Pattern: unit rows over `PartPlan::rewrites`.

use std::collections::BTreeSet;

use fs_kernel_types::{BasicType, FieldDescription, TypeDescription};
use fs_record_words::{Fields, ResolvedKind};
use serde_json::json;

use super::*;

pub(super) fn composed() -> Composed {
    let description = TypeDescription::new("Entry", "entries", "as2:Note", "Entry")
        .field(FieldDescription::new("text", BasicType::Text).required());
    Composed {
        field: "entries".into(),
        part: Arc::new(ResolvedKind::new(description)),
        multiple: true,
        required: false,
        read_only: false,
        max: 10,
    }
}

pub(super) fn stored(text: &str) -> StoredObject {
    StoredObject::new(
        Envelope::new("Entry", "x"),
        "Entry",
        json!({ "text": [text] }),
    )
}

pub(super) fn entry(id: Option<&StoredObject>, text: &str) -> Entry {
    let mut values = Fields::new();
    values.insert("text".into(), vec![text.into()]);
    Entry {
        id: id.map(|o| record_id(o.envelope.id)),
        values,
        children: std::collections::BTreeMap::new(),
    }
}

/// A plan that changes or drops an existing part of a history kind `rewrites`; one that keeps all and adds a new part does not.
#[test]
fn a_history_part_is_never_rewritten_or_dropped_by_a_plan() {
    let history = BTreeSet::from(["Entry".to_owned()]);
    let (one, two) = (stored("one"), stored("two"));
    let existing = [one.clone(), two.clone()];
    let plan = |entries: Vec<Entry>| {
        PartPlan::empty()
            .with_field(&composed(), &existing, entries)
            .expect("a plan")
    };
    assert!(
        !plan(vec![
            entry(Some(&one), "one"),
            entry(Some(&two), "two"),
            entry(None, "three")
        ])
        .rewrites(&history),
        "keep and append"
    );
    assert!(
        plan(vec![entry(Some(&one), "one")]).rewrites(&history),
        "a drop"
    );
    assert!(
        plan(vec![entry(Some(&one), "changed"), entry(Some(&two), "two")]).rewrites(&history),
        "a change"
    );
    assert!(
        !plan(vec![entry(Some(&one), "changed"), entry(Some(&two), "two")])
            .rewrites(&BTreeSet::new()),
        "a kind that is not a history kind is free"
    );
}

// ---- nested parts (a part of a part), staged head 1: bounds, parse, plan ------------------------------------------------------------

fn shape_kind() -> Arc<ResolvedKind> {
    let description = TypeDescription::new("Shape", "shapes", "as2:Object", "Shape")
        .field(FieldDescription::new("name", BasicType::Text).required());
    Arc::new(ResolvedKind::new(description))
}

/// `Drawing.shapes` holds Shapes; a Shape holds Shapes in `children` (the Group of the drawing).
pub(super) fn tree_kinds(max_depth: usize, max: usize) -> (PartKinds, Composed) {
    let shape = shape_kind();
    let make = |field: &str| Composed {
        field: field.into(),
        part: Arc::clone(&shape),
        multiple: true,
        required: false,
        read_only: false,
        max,
    };
    let mut kinds = PartKinds::none().with_parent("Shape", make("children"));
    kinds = kinds.with_depth_for_tests(max_depth);
    (kinds, make("shapes"))
}

pub(super) fn named(name: &str, children: Vec<Entry>) -> Entry {
    let mut values = Fields::new();
    values.insert("name".into(), vec![name.into()]);
    let mut below = std::collections::BTreeMap::new();
    if !children.is_empty() {
        below.insert("children".to_owned(), children);
    }
    Entry {
        id: None,
        values,
        children: below,
    }
}

pub(super) fn nest(levels: usize) -> Entry {
    let mut entry = named("leaf", vec![]);
    for _ in 1..levels {
        entry = named("group", vec![entry]);
    }
    entry
}

fn parent() -> StoredObject {
    StoredObject::new(Envelope::new("Drawing", "d"), "Drawing", json!({}))
}

#[test]
fn a_part_of_a_part_is_planned_and_written_with_its_ids() {
    let (kinds, shapes) = tree_kinds(3, 10);
    let plan = PartPlan::empty()
        .with_tree(
            &kinds,
            &shapes,
            &[],
            vec![named("group", vec![named("a", vec![]), named("b", vec![])])],
        )
        .unwrap();
    let mut drawing = parent();
    let writes = plan.apply(&mut drawing);
    // the group and its two children: three new parts, the parent holds only the group id
    assert_eq!(writes.len(), 3);
    assert_eq!(drawing.content["shapes"].as_array().unwrap().len(), 1);
    let group = writes
        .iter()
        .find_map(|w| match w {
            StoreWrite::Put { object, .. } if object.content.get("children").is_some() => {
                Some(object)
            }
            _ => None,
        })
        .expect("the group holds its children's ids");
    assert_eq!(group.content["children"].as_array().unwrap().len(), 2);
}

#[test]
fn a_tree_deeper_than_the_bound_is_refused_and_one_at_the_bound_is_not() {
    let (kinds, shapes) = tree_kinds(3, 100);
    assert!(
        PartPlan::empty()
            .with_tree(&kinds, &shapes, &[], vec![nest(3)])
            .is_ok()
    );
    let refused = PartPlan::empty().with_tree(&kinds, &shapes, &[], vec![nest(4)]);
    assert!(refused.is_err(), "depth 4 over a bound of 3");
}

#[test]
fn the_whole_tree_counts_against_the_bound_not_each_list() {
    let (kinds, shapes) = tree_kinds(4, 3);
    // three lists of one part each, nested: 3 parts in the tree is at the bound, 4 is over it, though no single list has more than one
    assert!(
        PartPlan::empty()
            .with_tree(&kinds, &shapes, &[], vec![nest(3)])
            .is_ok()
    );
    assert!(
        PartPlan::empty()
            .with_tree(&kinds, &shapes, &[], vec![nest(4)])
            .is_err()
    );
}

#[test]
fn dropping_a_part_drops_every_part_below_it() {
    let (kinds, shapes) = tree_kinds(3, 10);
    let leaf = stored("leaf");
    let mut group = stored("group");
    group.content = json!({ "name": ["group"], "children": [record_id(leaf.envelope.id)] });
    let tree = StoredTree {
        object: group.clone(),
        children: std::collections::BTreeMap::from([(
            "children".to_owned(),
            vec![StoredTree::leaf(leaf.clone())],
        )]),
    };
    let plan = PartPlan::empty()
        .with_tree(&kinds, &shapes, &[tree], vec![])
        .unwrap();
    let mut drawing = parent();
    let writes = plan.apply(&mut drawing);
    let gone: Vec<_> = writes
        .iter()
        .filter_map(|w| match w {
            StoreWrite::Delete { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert!(gone.contains(&group.envelope.id) && gone.contains(&leaf.envelope.id));
}

#[test]
fn a_part_id_under_another_field_or_parent_is_refused() {
    let (kinds, shapes) = tree_kinds(3, 10);
    let stranger = stored("stranger");
    // the id is stored somewhere else: the plan knows only the parts stored under THIS field, so the id is unknown here
    let mut entry = named("x", vec![]);
    entry.id = Some(record_id(stranger.envelope.id));
    let refused = PartPlan::empty().with_tree(&kinds, &shapes, &[], vec![entry]);
    assert!(refused.is_err());
}

#[test]
fn an_entry_naming_a_field_the_part_kind_does_not_hold_is_refused() {
    let (kinds, shapes) = tree_kinds(3, 10);
    let mut entry = named("x", vec![]);
    entry
        .children
        .insert("no-such-field".into(), vec![named("y", vec![])]);
    assert!(
        PartPlan::empty()
            .with_tree(&kinds, &shapes, &[], vec![entry])
            .is_err()
    );
}
