//! Owned parts written and read through their parent (R-O1 .. R-O4): two fixture sheets, a Movie-credit-like and a ShownText-language-like.
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

#[test]
fn r_o1_a_create_gives_every_part_its_own_id_in_order() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let (_, seen) = made(&world, spec, 3);
        let ids = seen.ids(spec.field);
        assert_eq!(ids.len(), 3, "{}", spec.name);
        let mut distinct = ids.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 3, "{}: three distinct ids", spec.name);
        let order = spec.edit.0;
        let shown: Vec<String> = seen
            .parts(spec.field)
            .iter()
            .map(|p| p[order][0].clone())
            .collect();
        let sent: Vec<String> = (0..3)
            .map(|i| {
                (spec.good)(i)
                    .into_iter()
                    .find(|(k, _)| k == order)
                    .unwrap()
                    .1
            })
            .collect();
        assert_eq!(shown, sent, "{}: the order of the list is kept", spec.name);
    }
}

#[test]
fn r_o2_the_parent_shows_its_parts_and_not_the_ids_as_a_value() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let (_, seen) = made(&world, spec, 2);
        assert_eq!(seen.parts(spec.field).len(), 2, "{}", spec.name);
        assert!(
            seen.plain(spec.field).is_empty(),
            "{}: no flat list of ids",
            spec.name
        );
    }
}

#[test]
fn r_o3_a_part_is_not_readable_alone() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let (parent, seen) = made(&world, spec, 2);
        let part = seen.ids(spec.field)[0].clone();
        // the page of the part kind: answered as a form nobody has
        let nothing = world.page("no-such-form").expect_err("unknown form");
        let alone = world.page(spec.part_key).expect_err("a part has no page");
        assert_eq!(
            format!("{nothing:?}"),
            format!("{alone:?}"),
            "{}",
            spec.name
        );
        // a word of the parent kind on the id of a part: the answer of an id that is not there
        let ghost = "urn:uuid:01900000-0000-7000-8000-0000000000ff";
        for word in ["update", "delete", "restore", "purge"] {
            let on_part = world.word(
                spec,
                word,
                Some(&part),
                Some("1"),
                &args(spec.base, spec.field, &[]),
            );
            let on_ghost = world.word(
                spec,
                word,
                Some(ghost),
                Some("1"),
                &args(spec.base, spec.field, &[]),
            );
            assert_eq!(
                format!("{:?}", on_part.expect_err("refused")),
                format!("{:?}", on_ghost.expect_err("refused")),
                "{}: {word}",
                spec.name
            );
        }
        let _ = parent;
    }
}

#[test]
fn r_o4_an_update_keeps_changed_adds_and_drops_by_the_list() {
    for spec in [&MOVIE, &SHOWN] {
        let world = world(spec);
        let (parent, seen) = made(&world, spec, 3);
        let ids = seen.ids(spec.field);
        let list = [
            kept(&ids[0], vec![]),
            kept(
                &ids[1],
                vec![(spec.edit.0.to_owned(), spec.edit.1.to_owned())],
            ),
            fresh((spec.good)(3)),
        ];
        world
            .word(
                spec,
                "update",
                Some(&parent),
                Some(&seen.revision),
                &args(&[], spec.field, &list),
            )
            .expect("an update of the list");
        let after = world.record(spec.parent_key, &parent);
        let now = after.ids(spec.field);
        assert_eq!(now.len(), 3, "{}", spec.name);
        assert_eq!(&now[..2], &ids[..2], "{}: unchanged ids stay", spec.name);
        assert_ne!(now[2], ids[2], "{}: the new one has a new id", spec.name);
        assert_eq!(
            after.parts(spec.field)[1][spec.edit.0],
            [spec.edit.1],
            "{}",
            spec.name
        );
        assert!(
            world.object(&ids[2]).is_none(),
            "{}: the dropped part is gone",
            spec.name
        );
        assert_eq!(world.count(spec.part_type), 3, "{}", spec.name);
    }
}
