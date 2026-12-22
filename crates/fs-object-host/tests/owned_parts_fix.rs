//! Fix round 1 rows: a purge of the parent purges every part an update dropped before (undo of a drop works until then); a list
//! that names a foreign object never deletes it; the re-stamp of a composed write has its own file (`owned_parts_restamp.rs`).
//! Pattern: Conformance kit - asked through the handlers by key, read back through the store.
#![allow(
    clippy::result_large_err,
    clippy::field_reassign_with_default,
    clippy::type_complexity,
    clippy::arc_with_non_send_sync
)]

mod support;

use fs_objects::{ActivityFilter, ActivityId, By, Outcome, Store as _, Write};
use support::parts::*;
use support::runtime;

fn activities(w: &World, id: &str) -> usize {
    let mut filter = ActivityFilter::default();
    filter.object = Some(id.parse().expect("an id"));
    runtime()
        .block_on(w.store.activities(&filter))
        .expect("the log")
        .len()
}

#[test]
fn m2_a_purge_of_the_parent_purges_the_parts_an_update_dropped_before() {
    let spec = &MOVIE;
    let w = world(spec);
    let sent: Vec<Sent> = (0..3).map(|i| fresh((spec.good)(i))).collect();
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
    let list = [kept(&ids[0], vec![]), kept(&ids[1], vec![])];
    let update = |revision: &str| {
        w.word(
            spec,
            "update",
            Some(&made.record),
            Some(revision),
            &args(&[], spec.field, &list),
        )
    };
    let dropped = update(&seen.revision).expect("drops the third");
    assert!(w.object(&ids[2]).is_none() && activities(&w, &ids[2]) > 0);
    // undo of the drop still works before the purge
    let by = By::new("test", w.owner.clone());
    let activity: ActivityId = dropped.change.expect("a change").activity.parse().unwrap();
    let back = runtime()
        .block_on(w.store.revert_by(activity, &by))
        .unwrap();
    assert!(matches!(back, Outcome::Done(_)));
    assert!(w.object(&ids[2]).is_some(), "back with its parent");
    // drop again, trash the parent, purge it
    let again = w.record(spec.parent_key, &made.record);
    update(&again.revision).expect("drops it again");
    w.word(spec, "delete", Some(&made.record), None, &[])
        .unwrap();
    w.word(spec, "purge", Some(&made.record), None, &[])
        .unwrap();
    assert_eq!(w.count(spec.part_type), 0, "no part of the parent remains");
    for id in &ids {
        assert!(w.object(id).is_none(), "{id}");
        assert_eq!(activities(&w, id), 0, "no old image of {id} remains");
    }
    assert_eq!(activities(&w, &made.record), 0);
}

#[test]
fn m3_a_list_with_a_foreign_id_deletes_nothing_foreign() {
    let spec = &MOVIE;
    let w = world(spec);
    let one = |title: &'static str| {
        let sent = [fresh((spec.good)(0))];
        w.word(
            spec,
            "create",
            None,
            None,
            &args(&[("title", title)], spec.field, &sent),
        )
        .unwrap()
        .record
    };
    let (a, b) = (one("A"), one("B"));
    let own = w.record(spec.parent_key, &a).ids(spec.field)[0].clone();
    let other_part = w.record(spec.parent_key, &b).ids(spec.field)[0].clone();
    for foreign in [other_part.clone(), b.clone()] {
        // corrupt the list of A on purpose: it names an own part and a foreign object
        let mut object = w.object(&a).unwrap();
        object.content["credits"] = serde_json::json!([own.clone(), foreign.clone()]);
        let by = By::new("test", w.owner.clone());
        runtime()
            .block_on(w.store.write_by(
                &by,
                vec![Write::Put {
                    object,
                    expect: None,
                }],
            ))
            .unwrap();
        let revision = w.record(spec.parent_key, &a).revision;
        let before = (w.object(&foreign).unwrap().rev, w.count(spec.part_type));
        let list = [kept(&own, vec![])];
        let refused = w
            .word(
                spec,
                "update",
                Some(&a),
                Some(&revision),
                &args(&[], spec.field, &list),
            )
            .expect_err("a foreign id is not a part");
        assert_eq!(refused.status().code(), 404);
        let after = w.object(&foreign).expect("the foreign object is untouched");
        assert_eq!((after.rev, w.count(spec.part_type)), before);
        assert!(!after.index.contains_key("trashed"));
        // trashing the parent must not touch it either through an add of a part
        assert!(w.object(&own).is_some());
    }
}

#[test]
fn a_purge_never_purges_an_id_of_the_dropped_list_that_was_not_a_part_of_this_parent() {
    let spec = &MOVIE;
    let w = world(spec);
    let one = |title: &'static str| {
        let sent = [fresh((spec.good)(0))];
        w.word(
            spec,
            "create",
            None,
            None,
            &args(&[("title", title)], spec.field, &sent),
        )
        .unwrap()
        .record
    };
    let (a, b) = (one("A"), one("B"));
    let foreign = w.record(spec.parent_key, &b).ids(spec.field)[0].clone();
    // forge the list of dropped parts of A: it names a part of B (and B itself)
    let mut object = w.object(&a).unwrap();
    object
        .index
        .insert("dropped_parts".into(), vec![foreign.clone(), b.clone()]);
    let by = By::new("test", w.owner.clone());
    runtime()
        .block_on(w.store.write_by(
            &by,
            vec![Write::Put {
                object,
                expect: None,
            }],
        ))
        .unwrap();
    let (log_part, log_parent) = (activities(&w, &foreign), activities(&w, &b));
    w.word(spec, "delete", Some(&a), None, &[]).unwrap();
    w.word(spec, "purge", Some(&a), None, &[]).unwrap();
    assert!(w.object(&foreign).is_some() && w.object(&b).is_some());
    assert_eq!(activities(&w, &foreign), log_part, "its old images stay");
    assert_eq!(activities(&w, &b), log_parent);
}
