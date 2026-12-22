//! Owned parts: which field a write may name (R-O20, R-O21): a read-only field of the parent kind and the id the store makes.
//! Pattern: Conformance kit - a hybrid host whose native words call the helpers of the unit, asked through the handlers by key.
#![allow(clippy::result_large_err)]

mod support;

use support::publication::*;

#[test]
fn r_o20_a_plain_create_naming_a_read_only_field_of_the_parent_kind_is_refused_under_the_strict_lock()
 {
    // The parent's own words never use the lock of a new part (`OnceStored`): the read-only owned field of the parent is refused
    // as a read-only field, also when the part it names is new and sets a read-only field of its own.
    let w = publication_world();
    for path in ["files[0].stamp", "files[0].path"] {
        let refused = run(
            &w,
            "publications.create",
            None,
            &[("title", "T"), (path, "x")],
        )
        .expect_err("a read-only field of the parent");
        assert_eq!(refused.status().code(), 400, "{path}");
        assert!(
            refused.detail().contains("read-only"),
            "{path}: {}",
            refused.detail()
        );
    }
    assert_eq!(w.count("PubFile"), 0);
}

#[test]
fn r_o21_the_id_the_store_makes_is_refused_as_an_unknown_field_under_every_lock() {
    let w = publication_world();
    // a new part (the lock that lets a read-only field be set once)
    let refused = run(
        &w,
        OPEN,
        None,
        &[("title", "T"), ("path", "a.txt"), ("made-id", "urn:uuid:x")],
    )
    .expect_err("a new part cannot name the id");
    assert_eq!(refused.status().code(), 400);
    assert!(
        refused.detail().contains("an unknown field"),
        "{}",
        refused.detail()
    );
    assert_eq!(w.count("PubFile"), 0);
    // a part that is stored (the strict lock)
    let made = run(&w, OPEN, None, &[("title", "T"), ("path", "a.txt")]).expect("a create");
    let first = w.record("publications", &made.record).ids("files")[0].clone();
    let refused = run(
        &w,
        SET,
        Some(&made.record),
        &[("part", &first), ("made-id", "urn:uuid:x")],
    )
    .expect_err("a stored part cannot name the id");
    assert_eq!(refused.status().code(), 400);
    assert!(
        refused.detail().contains("an unknown field"),
        "{}",
        refused.detail()
    );
}
