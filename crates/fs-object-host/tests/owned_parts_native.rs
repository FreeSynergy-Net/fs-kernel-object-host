//! Owned parts of a field only the module's native words write (`read_only`: route B), and the undo of a unit that wrote parts.
//! Pattern: Conformance kit - a hybrid host whose native words call the helpers of the unit (`create_with_parts`, `add_part`, `set_part`).
#![allow(clippy::result_large_err)]

mod support;

use fs_object_host::Natives;
use fs_objects::{ActivityId, By, Outcome, Store as _};
use support::parts::*;
use support::publication::*;
use support::runtime;

#[test]
fn a_plain_create_or_update_that_carries_the_read_only_field_is_refused_by_name() {
    let w = publication_world();
    for path in ["files[0].path", "files[]", "files"] {
        let refused = run(
            &w,
            "publications.create",
            None,
            &[("title", "T"), (path, "x")],
        )
        .expect_err("only the module writes it");
        assert_eq!(refused.status().code(), 400, "{path}");
    }
    assert_eq!(w.count("PubFile"), 0);
    let made = run(&w, "publications.create", None, &[("title", "T")]).expect("a plain create");
    let seen = w.record("publications", &made.record);
    let refused = w
        .run(
            "publications.update",
            "Publication",
            Some(&made.record),
            Some(&seen.revision),
            &a(&[("files[0].path", "x")]),
        )
        .expect_err("refused");
    assert_eq!(refused.status().code(), 400);
    assert_eq!(w.count("PubFile"), 0);
}

#[test]
fn a_native_word_creates_a_record_with_its_parts_in_one_unit() {
    let w = publication_world();
    let made = run(
        &w,
        OPEN,
        None,
        &[
            ("title", "T"),
            ("path", "a.txt"),
            ("path", "b.txt"),
            ("stamp", "s1"),
        ],
    )
    .expect("created with parts");
    let seen = w.record("publications", &made.record);
    let parts = seen.parts("files");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0]["path"], ["a.txt"]);
    assert_eq!(
        parts[1]["stamp"],
        ["s1"],
        "a read-only field is set when the part is made"
    );
    // ONE undo unit: taking it back takes the record and both parts away
    let change = made.change.expect("a change");
    let activity: ActivityId = change.activity.parse().expect("an activity id");
    let by = By::new("test", w.owner.clone());
    let outcome = runtime()
        .block_on(w.store.revert_by(activity, &by))
        .expect("a revert");
    assert!(matches!(outcome, Outcome::Done(_)));
    assert!(w.object(&made.record).is_none());
    assert_eq!(w.count("PubFile"), 0, "the parts went with it");
}

#[test]
fn add_part_and_set_part_write_under_the_parents_revision() {
    let w = publication_world();
    let made = run(&w, OPEN, None, &[("title", "T"), ("path", "a.txt")]).unwrap();
    let before = w.record("publications", &made.record);
    let added = run(
        &w,
        ADD,
        Some(&made.record),
        &[("path", "b.txt"), ("stamp", "s")],
    )
    .expect("an add");
    let after = w.record("publications", &made.record);
    assert_eq!(after.ids("files").len(), 2);
    assert_eq!(
        after.ids("files")[1],
        added.record,
        "the answer names the new part"
    );
    assert_ne!(
        after.revision, before.revision,
        "the parent's revision covers its parts"
    );
    let first = after.ids("files")[0].clone();
    run(
        &w,
        SET,
        Some(&made.record),
        &[("part", &first), ("path", "c.txt")],
    )
    .expect("a set");
    let set = w.record("publications", &made.record);
    assert_eq!(set.parts("files")[0]["path"], ["c.txt"]);
    assert_eq!(set.ids("files"), after.ids("files"), "ids stay");
    // a read-only field of a part is set at create, refused afterwards
    let refused = run(
        &w,
        SET,
        Some(&made.record),
        &[("part", &first), ("stamp", "new")],
    )
    .expect_err("read-only on update");
    assert_eq!(refused.status().code(), 400);
    assert!(
        refused.detail().contains("a read-only field"),
        "{}",
        refused.detail()
    );
    // a part of nobody's: refused like an id that is not there
    let ghost = run(
        &w,
        SET,
        Some(&made.record),
        &[
            ("part", "urn:uuid:01900000-0000-7000-8000-0000000000ff"),
            ("path", "x"),
        ],
    )
    .expect_err("not a part of this parent");
    assert_eq!(ghost.status().code(), 404);
}

#[test]
fn the_most_parts_hold_for_the_helpers_too() {
    let w = publication_world();
    let made = run(
        &w,
        OPEN,
        None,
        &[("title", "T"), ("path", "1"), ("path", "2"), ("path", "3")],
    )
    .expect("three are allowed");
    let refused = run(&w, ADD, Some(&made.record), &[("path", "4")]).expect_err("max_parts is 3");
    assert_eq!(refused.status().code(), 400);
    assert_eq!(w.count("PubFile"), 3);
    let four = run(
        &w,
        OPEN,
        None,
        &[
            ("title", "U"),
            ("path", "1"),
            ("path", "2"),
            ("path", "3"),
            ("path", "4"),
        ],
    );
    assert!(four.is_err());
    assert_eq!(w.count("PubFile"), 3);
}

#[test]
fn trash_restore_purge_carry_parts_of_a_native_made_record() {
    let w = publication_world();
    let made = run(
        &w,
        OPEN,
        None,
        &[("title", "T"), ("path", "a"), ("path", "b")],
    )
    .unwrap();
    let ids = w.record("publications", &made.record).ids("files");
    let spec = &PUB;
    w.word(spec, "delete", Some(&made.record), None, &[])
        .expect("a delete");
    assert!(
        ids.iter()
            .all(|i| w.object(i).is_some_and(|o| o.index.contains_key("trashed")))
    );
    w.word(spec, "restore", Some(&made.record), None, &[])
        .expect("a restore");
    w.word(spec, "delete", Some(&made.record), None, &[])
        .unwrap();
    w.word(spec, "purge", Some(&made.record), None, &[])
        .expect("a purge");
    assert!(ids.iter().all(|i| w.object(i).is_none()));
}

#[test]
fn undoing_an_update_brings_the_dropped_part_back_and_never_after_a_purge() {
    let spec = &MOVIE;
    let w = world_of("movie", "Movie", |_| (Natives::none(), Vec::new()));
    let sent: Vec<Sent> = (0..2).map(|i| fresh((spec.good)(i))).collect();
    let made = w
        .word(
            spec,
            "create",
            None,
            None,
            &args(spec.base, spec.field, &sent),
        )
        .unwrap();
    let seen = w.record(spec.parent_key, &made.record);
    let ids = seen.ids(spec.field);
    let list = [kept(&ids[0], vec![])];
    let updated = w
        .word(
            spec,
            "update",
            Some(&made.record),
            Some(&seen.revision),
            &args(&[], spec.field, &list),
        )
        .expect("drops the second part");
    assert!(w.object(&ids[1]).is_none());
    let by = By::new("test", w.owner.clone());
    let activity: ActivityId = updated.change.expect("a change").activity.parse().unwrap();
    let outcome = runtime()
        .block_on(w.store.revert_by(activity, &by))
        .expect("a revert");
    assert!(
        matches!(outcome, Outcome::Done(_)),
        "the update is taken back"
    );
    assert!(
        w.object(&ids[1]).is_some(),
        "the part is back with its parent"
    );
    assert_eq!(w.record(spec.parent_key, &made.record).ids(spec.field), ids);
    // after a purge nothing comes back
    w.word(spec, "delete", Some(&made.record), None, &[])
        .unwrap();
    w.word(spec, "purge", Some(&made.record), None, &[])
        .unwrap();
    let again = runtime().block_on(w.store.revert_by(activity, &by));
    assert!(
        !matches!(again, Ok(Outcome::Done(_))),
        "a purged unit is not revertible"
    );
    assert!(w.object(&ids[1]).is_none());
}

#[test]
fn k1b_the_native_add_word_counts_the_other_fields_of_the_record() {
    let w = publication_two_world();
    // 999 files in one native create, then one attachment brings the record to the ceiling of 1000, the next one is over it
    let mut args: Vec<(String, String)> = vec![("title".into(), "T".into())];
    args.extend((0..999).map(|n| ("path".to_owned(), format!("f{n}"))));
    let made = w
        .run(OPEN, "Publication", None, None, &args)
        .expect("999 files");
    let add = |n: usize| {
        run(
            &w,
            ADD,
            Some(&made.record),
            &[("field", "attachments"), ("path", &format!("a{n}"))],
        )
    };
    add(0).expect("the 1000th part of the record");
    let over = add(1).expect_err("the 1001st part of the record, though attachments holds one");
    assert_eq!(over.status().code(), 400);
    assert_eq!(
        w.count("PubFile"),
        1000,
        "nothing written by the refused add"
    );
}
