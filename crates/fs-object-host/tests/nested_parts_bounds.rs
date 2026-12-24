//! Nested owned parts through the door, part 2: the tree bound, hostile depth, dropping, foreign ids, no start with a nested secret, trash and restore.
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

#[test]
fn n7_more_parts_in_the_whole_tree_than_the_bound_is_refused_with_nothing_written() {
    let world = drawing();
    // max_parts 6 on the root field: a group with six children is seven parts in the tree
    let six = ["a", "b", "c", "d", "e", "f"];
    assert!(create(&world, &group_args("D", &six)).is_err());
    assert_eq!(world.count("Shape"), 0);
    // five children is six parts: at the bound
    assert!(create(&world, &group_args("D", &six[..5])).is_ok());
}

#[test]
fn n8_a_part_input_nested_ten_thousand_deep_is_refused_without_a_stack_overflow() {
    let world = drawing();
    let mut path = String::from("shapes[0]");
    for _ in 0..10_000 {
        path.push_str(".children[0]");
    }
    let args = vec![pair("title", "D"), pair(&format!("{path}.name"), "x")];
    assert!(create(&world, &args).is_err());
    assert_eq!(world.count("Shape"), 0);
}

#[test]
fn n9_dropping_a_group_drops_its_children_from_the_store() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    let seen = world.record("drawings", &id);
    world
        .run(
            "drawings.update",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &[pair("shapes[]", "")],
        )
        .unwrap();
    let after = world.record("drawings", &id);
    assert!(after.values.iter().all(|(p, _)| !p.starts_with("shapes[")));
    // the group and both children are gone from the store (their images stay in the log for the parent's purge)
    assert_eq!(world.count("Shape"), 0);
}

#[test]
fn n10_a_child_id_named_under_another_group_or_a_foreign_id_is_refused() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a"])).unwrap();
    let seen = world.record("drawings", &id);
    let group = seen
        .values
        .iter()
        .find(|(p, _)| p == "shapes[0].id")
        .unwrap()
        .1
        .clone();
    let args = vec![
        pair("shapes[0].id", &group),
        pair(
            "shapes[0].children[0].id",
            "urn:uuid:01900000-0000-7000-8000-0000000000ff",
        ),
    ];
    assert!(
        world
            .run(
                "drawings.update",
                "Drawing",
                Some(&id),
                Some(&seen.revision),
                &args
            )
            .is_err()
    );
}

#[test]
fn n11_a_nested_secret_field_is_no_start_and_the_refusal_names_the_path() {
    let (kinds, limits) = load("drawing_secret");
    let _ = (&kinds, &limits);
    let problem = start_error("drawing_secret");
    assert_eq!(problem.says, "host.start.nested-secret");
    assert_eq!(problem.part, "Shape.children.pin");
}

#[test]
fn n12_trash_and_restore_of_the_drawing_keep_the_whole_tree() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    let seen = world.record("drawings", &id);
    world
        .run(
            "drawings.delete",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &[],
        )
        .expect("a trash");
    assert_eq!(
        world.count("Shape"),
        3,
        "the tree stays in the store while trashed"
    );
    // the trashed record has a new revision: read it from the store, as the restore word needs the current one
    let trashed = world
        .object(&id)
        .expect("the trashed record is still stored");
    let revision = trashed.rev.to_string();
    world
        .run(
            "drawings.restore",
            "Drawing",
            Some(&id),
            Some(&revision),
            &[],
        )
        .expect("a restore");
    let back = world.record("drawings", &id);
    assert_eq!(names(&back, "shapes[0].children"), ["a", "b"]);
}
