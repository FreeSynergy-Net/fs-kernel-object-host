//! Owned parts: what refuses a write and how the unit goes (R-O5 .. R-O7): a bad part, a stale revision, trash/restore/purge.
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

#[test]
fn r_o5_a_bad_part_refuses_the_whole_write() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let before = world.count(spec.part_type);
        for bad in [spec.missing, spec.bad_choice] {
            let values: Vec<(String, String)> = bad
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            let sent = [fresh((spec.good)(0)), fresh(values)];
            let refused = world
                .word(
                    spec,
                    "create",
                    None,
                    None,
                    &args(spec.base, spec.field, &sent),
                )
                .expect_err("refused");
            assert_eq!(refused.status().code(), 400, "{}", spec.name);
        }
        assert_eq!(
            world.count(spec.part_type),
            before,
            "{}: nothing stored",
            spec.name
        );
        // an update with one good new part and one bad one changes nothing
        let (parent, seen) = made(&world, spec, 1);
        let bad: Vec<(String, String)> = spec
            .bad_choice
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let list = [
            kept(&seen.ids(spec.field)[0], vec![]),
            fresh((spec.good)(1)),
            fresh(bad),
        ];
        world
            .word(
                spec,
                "update",
                Some(&parent),
                Some(&seen.revision),
                &args(&[], spec.field, &list),
            )
            .expect_err("refused");
        let after = world.record(spec.parent_key, &parent);
        assert_eq!(after.revision, seen.revision, "{}", spec.name);
        assert_eq!(after.ids(spec.field), seen.ids(spec.field), "{}", spec.name);
        assert_eq!(world.count(spec.part_type), 1, "{}", spec.name);
    }
}

#[test]
fn r_o6_a_stale_revision_of_the_parent_writes_nothing() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let (parent, seen) = made(&world, spec, 2);
        let list = [fresh((spec.good)(2))];
        let stale = world
            .word(
                spec,
                "update",
                Some(&parent),
                Some("999"),
                &args(&[], spec.field, &list),
            )
            .expect_err("stale");
        assert_eq!(stale.status().code(), 409, "{}", spec.name);
        let after = world.record(spec.parent_key, &parent);
        assert_eq!(after.ids(spec.field), seen.ids(spec.field), "{}", spec.name);
        assert_eq!(
            world.count(spec.part_type),
            2,
            "{}: no stray part",
            spec.name
        );
    }
}

#[test]
fn r_o7_trash_restore_and_purge_move_the_parent_and_its_parts_together() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let (parent, seen) = made(&world, spec, 2);
        let ids = seen.ids(spec.field);
        let trashed = |id: &str| {
            world
                .object(id)
                .is_some_and(|o| o.index.contains_key("trashed"))
        };
        world
            .word(spec, "delete", Some(&parent), None, &[])
            .expect("a delete");
        assert!(
            trashed(&parent) && ids.iter().all(|i| trashed(i)),
            "{}: all trashed",
            spec.name
        );
        world
            .word(spec, "restore", Some(&parent), None, &[])
            .expect("a restore");
        assert!(
            !trashed(&parent) && ids.iter().all(|i| !trashed(i)),
            "{}: all back",
            spec.name
        );
        world
            .word(spec, "delete", Some(&parent), None, &[])
            .unwrap();
        world
            .word(spec, "purge", Some(&parent), None, &[])
            .expect("a purge");
        assert!(world.object(&parent).is_none(), "{}", spec.name);
        assert!(
            ids.iter().all(|i| world.object(i).is_none()),
            "{}: the parts are gone",
            spec.name
        );
    }
}
