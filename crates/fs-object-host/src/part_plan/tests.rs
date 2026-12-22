//! The append-only floor of a part plan: a part of a history kind is never rewritten or dropped through its owner's list.
//!
//! Pattern: unit rows over `PartPlan::rewrites`.

use std::collections::BTreeSet;

use fs_kernel_types::{BasicType, FieldDescription, TypeDescription};
use fs_record_words::{Fields, ResolvedKind};
use serde_json::json;

use super::*;

fn composed() -> Composed {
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

fn stored(text: &str) -> StoredObject {
    StoredObject::new(
        Envelope::new("Entry", "x"),
        "Entry",
        json!({ "text": [text] }),
    )
}

fn entry(id: Option<&StoredObject>, text: &str) -> Entry {
    let mut values = Fields::new();
    values.insert("text".into(), vec![text.into()]);
    Entry {
        id: id.map(|o| record_id(o.envelope.id)),
        values,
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
