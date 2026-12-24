//! Nested owned parts through the door, part 1 (CUT-host-nested-parts): create, read, keep ids, drop, depth.
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

#[test]
fn n1_a_create_writes_a_group_with_its_children_and_the_page_shows_the_tree() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).expect("a create with a nested tree");
    let seen = world.record("drawings", &id);
    assert_eq!(names(&seen, "shapes[0].children"), ["a", "b"]);
    assert_eq!(world.count("Shape"), 3, "the group and its two children");
    assert_eq!(seen.plain("shapes").len(), 0, "no flat list of ids");
}

#[test]
fn n2_the_page_leaves_the_ids_of_children_out_of_the_group_as_a_plain_value() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a"])).unwrap();
    let seen = world.record("drawings", &id);
    assert_eq!(seen.plain("shapes[0].children").len(), 0);
    assert!(
        seen.values
            .iter()
            .any(|(p, _)| p == "shapes[0].children[0].id")
    );
}

#[test]
fn n3_replacing_the_children_drops_the_others_and_keeps_the_ids_of_the_kept() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    let seen = world.record("drawings", &id);
    let group = seen
        .values
        .iter()
        .find(|(p, _)| p == "shapes[0].id")
        .unwrap()
        .1
        .clone();
    let keep = seen
        .values
        .iter()
        .find(|(p, _)| p == "shapes[0].children[0].id")
        .unwrap()
        .1
        .clone();
    let args = vec![
        pair("shapes[0].id", &group),
        pair("shapes[0].children[0].id", &keep),
    ];
    world
        .run(
            "drawings.update",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &args,
        )
        .expect("an update that keeps one child");
    let after = world.record("drawings", &id);
    assert_eq!(names(&after, "shapes[0].children"), ["a"]);
    assert_eq!(
        after.plain("shapes[0].children[0].id"),
        [keep],
        "the id is kept"
    );
}

#[test]
fn n4_a_removed_child_id_is_refused_for_update_and_never_handed_out_again() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    let seen = world.record("drawings", &id);
    let group = seen
        .values
        .iter()
        .find(|(p, _)| p == "shapes[0].id")
        .unwrap()
        .1
        .clone();
    let gone = seen
        .values
        .iter()
        .find(|(p, _)| p == "shapes[0].children[1].id")
        .unwrap()
        .1
        .clone();
    let keep = seen
        .values
        .iter()
        .find(|(p, _)| p == "shapes[0].children[0].id")
        .unwrap()
        .1
        .clone();
    world
        .run(
            "drawings.update",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &[
                pair("shapes[0].id", &group),
                pair("shapes[0].children[0].id", &keep),
            ],
        )
        .unwrap();
    let again = world.record("drawings", &id);
    let named_again = vec![
        pair("shapes[0].id", &group),
        pair("shapes[0].children[0].id", &keep),
        pair("shapes[0].children[1].id", &gone),
    ];
    assert!(
        world
            .run(
                "drawings.update",
                "Drawing",
                Some(&id),
                Some(&again.revision),
                &named_again
            )
            .is_err(),
        "a removed id is unknown to its owner"
    );
    // a new child gets a fresh id, never the removed one
    let more = vec![
        pair("shapes[0].id", &group),
        pair("shapes[0].children[0].id", &keep),
        pair("shapes[0].children[1].name", "c"),
    ];
    world
        .run(
            "drawings.update",
            "Drawing",
            Some(&id),
            Some(&again.revision),
            &more,
        )
        .unwrap();
    let last = world.record("drawings", &id);
    assert_ne!(last.plain("shapes[0].children[1].id"), [gone]);
}

#[test]
fn n5_a_depth_over_the_default_is_refused_and_nothing_is_written() {
    let world = drawing();
    // depth 1 shapes, 2 children, 3 children[children], 4 ... 5 is over the data default of 4
    let mut args = vec![pair("title", "D")];
    let mut path = String::from("shapes[0]");
    for _ in 0..5 {
        args.push(pair(&format!("{path}.name"), "x"));
        path.push_str(".children[0]");
    }
    assert!(create(&world, &args).is_err());
    assert_eq!(world.count("Drawing"), 1, "only the anchor");
    assert_eq!(world.count("Shape"), 0);
}

#[test]
fn n6_a_depth_at_the_ceiling_is_accepted() {
    let world = drawing();
    let mut args = vec![pair("title", "D")];
    let mut path = String::from("shapes[0]");
    for _ in 0..4 {
        args.push(pair(&format!("{path}.name"), "x"));
        path.push_str(".children[0]");
    }
    assert!(create(&world, &args).is_ok());
    assert_eq!(world.count("Shape"), 4);
}
