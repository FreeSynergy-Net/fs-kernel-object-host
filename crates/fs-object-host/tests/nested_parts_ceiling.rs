//! The code ceiling of the nesting depth is 8 (the data default is 4): depth 8 passes, 9 refuses, the count bound still refuses.
//! Pattern: Conformance kit - every row asks the handler by key as the door does.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

fn chain(levels: usize) -> Args {
    let mut args = vec![pair("title", "D")];
    let mut path = String::from("shapes[0]");
    for _ in 0..levels {
        args.push(pair(&format!("{path}.name"), "x"));
        path.push_str(".children[0]");
    }
    args
}

#[test]
fn a_depth_of_eight_passes_under_a_sheet_that_asks_for_eight() {
    let world = drawing_deep(8);
    create(&world, &chain(8)).expect("eight levels");
    assert_eq!(world.count("Shape"), 8);
}

#[test]
fn a_depth_of_nine_refuses_even_under_the_ceiling_and_writes_nothing() {
    let world = drawing_deep(8);
    assert!(create(&world, &chain(9)).is_err());
    assert_eq!(world.count("Shape"), 0);
}

#[test]
fn the_data_default_stays_four_for_a_kind_that_asks_for_nothing() {
    let world = drawing();
    assert!(create(&world, &chain(4)).is_ok());
    assert!(create(&world, &chain(5)).is_err());
}

#[test]
fn a_depth_above_the_code_ceiling_is_refused_where_it_is_asked_never_clamped() {
    assert!(fs_object_host::PartLimits::default().with_depth(9).is_err());
    assert!(fs_object_host::PartLimits::default().with_depth(0).is_err());
    assert!(fs_object_host::PartLimits::default().with_depth(8).is_ok());
}

#[test]
fn the_count_bound_still_refuses_in_a_shallow_deep_fixture() {
    let world = drawing_deep(8);
    // two groups with 15 and 10 children: 27 parts in the tree of one field, over the 20 of the sheet, each list under it
    let mut args = vec![pair("title", "D")];
    for (g, n) in [(0, 15), (1, 10)] {
        args.push(pair(&format!("shapes[{g}].name"), "g"));
        for c in 0..n {
            args.push(pair(&format!("shapes[{g}].children[{c}].name"), "c"));
        }
    }
    assert!(create(&world, &args).is_err());
    assert_eq!(world.count("Shape"), 0);
}
