//! Nested owned parts through the door, part 3: purge of the whole tree, and undo of a write that dropped a group.
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use fs_objects::{ActivityId, By, Outcome, Store as _};
use support::parts::*;
use support::runtime;

#[test]
fn n14_a_purge_of_the_drawing_takes_the_whole_tree_from_the_store() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    assert_eq!(world.count("Shape"), 3);
    let seen = world.record("drawings", &id);
    let group = seen.ids("shapes")[0].clone();
    world
        .run(
            "drawings.delete",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &[],
        )
        .expect("a trash");
    let revision = world.object(&id).expect("trashed").rev.to_string();
    world
        .run("drawings.purge", "Drawing", Some(&id), Some(&revision), &[])
        .expect("a purge");
    assert!(world.object(&id).is_none(), "the record is gone");
    assert!(world.object(&group).is_none(), "the top group is gone");
    assert_eq!(
        world.count("Shape"),
        0,
        "the group and both children went with it"
    );
}

#[test]
fn n15_undoing_the_write_that_dropped_a_group_brings_the_whole_group_back() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    let seen = world.record("drawings", &id);
    let dropped = world
        .run(
            "drawings.update",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &[pair("shapes[]", "")],
        )
        .expect("the group is dropped with its children");
    assert_eq!(world.count("Shape"), 0);
    let change = dropped.change.expect("a change");
    let activity: ActivityId = change.activity.parse().expect("an activity id");
    let by = By::new("test", world.owner.clone());
    let outcome = runtime()
        .block_on(world.store.revert_by(activity, &by))
        .expect("a revert");
    assert!(matches!(outcome, Outcome::Done(_)));
    assert_eq!(
        world.count("Shape"),
        3,
        "the group and both children are back"
    );
    let back = world.record("drawings", &id);
    assert_eq!(names(&back, "shapes[0].children"), ["a", "b"]);
}

#[test]
fn n16_undoing_the_trash_of_the_drawing_brings_the_whole_tree_back_into_view() {
    let world = drawing();
    let id = create(&world, &group_args("D", &["a", "b"])).unwrap();
    let seen = world.record("drawings", &id);
    let trashed = world
        .run(
            "drawings.delete",
            "Drawing",
            Some(&id),
            Some(&seen.revision),
            &[],
        )
        .expect("a trash");
    let change = trashed.change.expect("a change");
    let activity: ActivityId = change.activity.parse().expect("an activity id");
    let by = By::new("test", world.owner.clone());
    let outcome = runtime()
        .block_on(world.store.revert_by(activity, &by))
        .expect("a revert");
    assert!(matches!(outcome, Outcome::Done(_)));
    assert_eq!(world.count("Shape"), 3, "the tree stayed");
    let back = world.record("drawings", &id);
    assert_eq!(names(&back, "shapes[0].children"), ["a", "b"]);
}
