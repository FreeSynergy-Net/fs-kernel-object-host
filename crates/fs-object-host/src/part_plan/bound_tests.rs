//! The bounds of a part plan over a whole record and over a stored tree (cards K1 and K2 of A4, row 6972).
//!
//! Pattern: unit rows over `PartPlan::with_field` / `with_tree`.

use super::tests::{composed, entry, named, nest, stored, tree_kinds};
use super::*;

/// K1 (A4, row 6972): the fields of ONE record together are bound by the code ceiling, not each field alone; over it is a refusal,
/// nothing is cut.
#[test]
fn the_parts_of_all_fields_of_a_record_count_together() {
    let mut wide = composed();
    wide.max = PARTS_HARD_MAX;
    let many = |n: usize| {
        (0..n)
            .map(|i| entry(None, &i.to_string()))
            .collect::<Vec<_>>()
    };
    let half = PartPlan::empty()
        .with_field(&wide, &[], many(PARTS_HARD_MAX / 2))
        .expect("500 in the first field");
    assert!(
        half.with_field(&wide, &[], many(PARTS_HARD_MAX / 2))
            .is_ok(),
        "500 + 500 is the ceiling itself"
    );
    let half = PartPlan::empty()
        .with_field(&wide, &[], many(PARTS_HARD_MAX / 2))
        .expect("500 in the first field");
    assert!(
        half.with_field(&wide, &[], many(PARTS_HARD_MAX / 2 + 1))
            .is_err(),
        "500 + 501 is over the ceiling, though no single field is"
    );
}

/// K2 (A4, row 6972): a stored tree that is over the bound (the bound was lowered after it was written) gets its OWN code
/// (`condition-not-met`, `stored-tree-over-bound`) when a write keeps it over; a request that is itself too deep stays `bad-arguments`.
#[test]
fn a_stored_tree_over_a_lowered_bound_has_its_own_code() {
    let (kinds, shapes) = tree_kinds(2, 10);
    let (top, mid, leaf) = (stored("top"), stored("mid"), stored("leaf"));
    let tree = StoredTree {
        object: top.clone(),
        children: std::collections::BTreeMap::from([(
            "children".to_owned(),
            vec![StoredTree {
                object: mid.clone(),
                children: std::collections::BTreeMap::from([(
                    "children".to_owned(),
                    vec![StoredTree::leaf(leaf.clone())],
                )]),
            }],
        )]),
    };
    let with_id = |mut e: Entry, o: &StoredObject| {
        e.id = Some(record_id(o.envelope.id));
        e
    };
    let again = with_id(
        named(
            "top",
            vec![with_id(
                named("mid", vec![with_id(named("leaf", vec![]), &leaf)]),
                &mid,
            )],
        ),
        &top,
    );
    let refused = PartPlan::empty()
        .with_tree(&kinds, &shapes, std::slice::from_ref(&tree), vec![again])
        .err()
        .expect("the stored tree is three deep, the bound is two");
    let said = format!("{refused:?}");
    assert!(
        said.contains("stored-tree-over-bound") && said.contains("condition-not-met"),
        "{said}"
    );
    // the same depth asked on a record that stores nothing there is the caller's fault: bad-arguments
    let fresh = PartPlan::empty()
        .with_tree(&kinds, &shapes, &[], vec![nest(3)])
        .err()
        .expect("three deep is over two");
    let said = format!("{fresh:?}");
    assert!(
        said.contains("part-too-deep") && said.contains("bad-arguments"),
        "{said}"
    );
    // writing it back under the bound is allowed: the shorter tree drops the part below
    assert!(
        PartPlan::empty()
            .with_tree(
                &kinds,
                &shapes,
                &[tree],
                vec![with_id(named("top", vec![]), &top)]
            )
            .is_ok()
    );
}

/// A3 (row 7153): the stored parts BELOW the top level of a field written flat (a native word's own field) count for the record.
#[test]
fn stored_parts_below_the_top_level_of_a_flat_field_count() {
    let (top, leaf) = (stored("top"), stored("leaf"));
    let tree = StoredTree {
        object: top,
        children: std::collections::BTreeMap::from([(
            "children".to_owned(),
            vec![StoredTree::leaf(leaf)],
        )]),
    };
    let many = |n: usize| {
        (0..n)
            .map(|i| entry(None, &i.to_string()))
            .collect::<Vec<_>>()
    };
    let mut wide = composed();
    wide.max = PARTS_HARD_MAX;
    // one stored part BELOW the top level counts (the top part is the list the word sends): 999 new parts make 1000, 1000 make 1001
    let plan = || PartPlan::empty().with_stored_below(std::slice::from_ref(&tree));
    assert!(plan().with_field(&wide, &[], many(999)).is_ok());
    assert!(plan().with_field(&wide, &[], many(1000)).is_err());
}
