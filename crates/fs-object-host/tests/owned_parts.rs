//! Owned parts written through their parent (R-O1 .. R-O7, R-O9): kit rows over two fixture sheets, a Movie-credit-like and a ShownText-language-like.
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

fn made(world: &World, spec: &Spec, n: usize) -> (String, Seen) {
    let sent: Vec<Sent> = (0..n).map(|i| fresh((spec.good)(i))).collect();
    let id = world
        .word(
            spec,
            "create",
            None,
            None,
            &args(spec.base, spec.field, &sent),
        )
        .expect("a create with parts")
        .record;
    let seen = world.record(spec.parent_key, &id);
    (id, seen)
}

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

#[test]
fn r_o10_a_part_id_is_valid_only_together_with_its_parent() {
    let spec = &MOVIE;
    let world = world(spec);
    let (_, one) = made(&world, spec, 1);
    let (other, two) = made(&world, spec, 1);
    let foreign = one.ids(spec.field)[0].clone();
    let list = [kept(&foreign, vec![])];
    let refused = world
        .word(
            spec,
            "update",
            Some(&other),
            Some(&two.revision),
            &args(&[], spec.field, &list),
        )
        .expect_err("not a part of this parent");
    assert_eq!(refused.status().code(), 404);
    let none = [kept(
        "urn:uuid:01900000-0000-7000-8000-0000000000ff",
        vec![],
    )];
    assert_eq!(
        world
            .word(
                spec,
                "create",
                None,
                None,
                &args(spec.base, spec.field, &none)
            )
            .expect_err("a new record's part has no id yet")
            .status()
            .code(),
        404
    );
    assert_eq!(world.count(spec.part_type), 2);
}

#[test]
fn r_o11_the_most_parts_are_data_with_a_floor() {
    let spec = &MOVIE;
    let world = world(spec);
    let four: Vec<Sent> = (0..4).map(|i| fresh((spec.good)(i))).collect();
    let refused = world
        .word(
            spec,
            "create",
            None,
            None,
            &args(spec.base, spec.field, &four),
        )
        .expect_err("the sheet says max_parts 3");
    assert_eq!(refused.status().code(), 400);
    assert_eq!(world.count(spec.part_type), 0);
    // the sheet asks for 100000: the floor holds it at the hard cap, and a sheet that names none gets the default
    let limits = fs_object_host::PartLimits::default().limiting("Movie", "credits", 100_000);
    assert_eq!(
        limits.max("Movie", "credits"),
        fs_object_host::PARTS_HARD_MAX
    );
    assert_eq!(
        limits.max("Movie", "other"),
        fs_object_host::PARTS_DEFAULT_MAX
    );
}

#[test]
fn r_o9_the_secret_floor_holds_through_the_parent() {
    let world = world_of("help", "Ticket", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    });
    let sent = [
        ("subject", "Broken"),
        ("context[0].page", "home"),
        ("context[0].pin", "1234"),
    ];
    let args: Vec<(String, String)> = sent
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    let refused = world
        .run("tickets.create", "Ticket", None, None, &args)
        .expect_err("a secret never goes through the host");
    assert_eq!(refused.status().code(), 400);
    assert_eq!(world.count("HelpContext"), 0);
    assert_eq!(world.count("Ticket"), 1, "only the anchor");
    // the same command without the secret goes through: the refusal is the floor's, not another one
    let plain: Vec<(String, String)> = sent[..2]
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    world
        .run("tickets.create", "Ticket", None, None, &plain)
        .expect("without the secret it is written");
}

#[test]
fn r_o12_a_one_value_field_takes_one_part() {
    let world = world_of("help", "Ticket", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    });
    let one = |n: &str| {
        vec![
            ("subject".to_owned(), "Broken".to_owned()),
            (format!("context[{n}].page"), "home".to_owned()),
        ]
    };
    let mut two = one("0");
    two.extend(one("1").into_iter().skip(1));
    assert_eq!(
        world
            .run("tickets.create", "Ticket", None, None, &two)
            .expect_err("two")
            .status()
            .code(),
        400
    );
    let made = world
        .run("tickets.create", "Ticket", None, None, &one("0"))
        .expect("one part");
    let seen = world.record("tickets", &made.record);
    assert_eq!(seen.parts("context").len(), 1);
    let kept_id = seen.ids("context")[0].clone();
    let update = vec![
        ("context[0].id".to_owned(), kept_id.clone()),
        ("context[0].note".to_owned(), "later".to_owned()),
    ];
    world
        .run(
            "tickets.update",
            "Ticket",
            Some(&made.record),
            Some(&seen.revision),
            &update,
        )
        .expect("an update of the one part");
    let after = world.record("tickets", &made.record);
    assert_eq!(after.ids("context"), [kept_id]);
    assert_eq!(after.parts("context")[0]["note"], ["later"]);
    assert_eq!(after.parts("context")[0]["page"], ["home"]);
}
