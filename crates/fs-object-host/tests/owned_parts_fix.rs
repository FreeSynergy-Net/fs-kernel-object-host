//! Fix round 1 rows: a purge of the parent purges every part an update dropped before (undo of a drop works until then); a list
//! that names a foreign object never deletes it; the re-stamp of a composed write keeps the sender and the time.
//! Pattern: Conformance kit - asked through the handlers by key, read back through the store.
#![allow(
    clippy::result_large_err,
    clippy::field_reassign_with_default,
    clippy::type_complexity,
    clippy::arc_with_non_send_sync
)]

mod support;

use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{Actor, Applied, Refusal};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Keyed, KindName, Reply, Stamped,
};
use fs_object_host::{HostUnit, PartLimits, handlers_with_parts, shipped_words};
use fs_objects::{ActivityFilter, ActivityId, By, Outcome, Store as _, Write};
use fs_record_words::{RecordWord, ResolvedKind};
use fs_types::Utc;
use support::parts::*;
use support::{rights, runtime, who};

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

/// A word that records the sender and the time it was run with, then does what the shared word does.
struct Spy {
    inner: Arc<dyn RecordWord<HostUnit>>,
    seen: Arc<Mutex<Vec<(String, Vec<(String, String)>)>>>,
}

impl Keyed for Spy {
    fn key(&self) -> &str {
        self.inner.key()
    }
}

impl RecordWord<HostUnit> for Spy {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a HostUnit,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        let at = format!("{:?}", sent.at());
        let args = sent
            .command()
            .what
            .args
            .iter()
            .map(|a| (a.path.clone(), a.text.clone()))
            .collect();
        self.seen
            .lock()
            .unwrap()
            .push((format!("{:?}|{at}", sent.who()), args));
        self.inner.run(kind, unit, sent)
    }
}

#[test]
fn the_restamp_keeps_who_and_at_and_changes_only_the_arguments() {
    let spec = &MOVIE;
    let w = world(spec);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let words: Vec<Arc<dyn RecordWord<HostUnit>>> = shipped_words()
        .into_iter()
        .map(|inner| {
            Arc::new(Spy {
                inner,
                seen: Arc::clone(&seen),
            }) as Arc<dyn RecordWord<HostUnit>>
        })
        .collect();
    let (kinds, _) = load(spec.name);
    let handlers =
        handlers_with_parts(&kinds, &words, &rights(&w.owner), &PartLimits::default()).unwrap();
    let unit = HostUnit::new(w.store.clone(), By::new("test", w.owner.clone()));
    let at = Utc::from_millis(1_234_567);
    let stamp = |key: &str, record: Option<&str>, expect: Option<&str>, a: &[(String, String)]| {
        let mut command = Command::new(
            KindName::parse(spec.parent_type).unwrap(),
            "Update",
            &CommandKey::parse(key).unwrap(),
        );
        for (p, t) in a {
            command = command.arg(p, t);
        }
        if let Some(r) = record {
            command = command.on(r);
        }
        command.what.expect =
            expect.and_then(fs_kernel_interfaces::module::RevisionToken::from_wire_text);
        command.stamped_by_connection(who(Actor::Person), at)
    };
    let run = |sent: Stamped| -> Result<Applied, Refusal> {
        let handler = handlers.get(&sent.command().what.command).unwrap();
        runtime().block_on(handler.run(&unit, &sent))
    };
    let parts: Vec<Sent> = (0..2).map(|i| fresh((spec.good)(i))).collect();
    let create = stamp(
        "movies.create",
        None,
        None,
        &args(spec.base, spec.field, &parts),
    );
    let sent_who = format!("{:?}|{:?}", create.who(), create.at());
    let made = run(create).expect("a create").record;
    let revision = w.record(spec.parent_key, &made).revision;
    let ids = w.record(spec.parent_key, &made).ids(spec.field);
    let list = [kept(&ids[0], vec![])];
    let update = stamp(
        "movies.update",
        Some(&made),
        Some(&revision),
        &args(&[], spec.field, &list),
    );
    let update_who = format!("{:?}|{:?}", update.who(), update.at());
    run(update).expect("an update");
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.len(),
        2,
        "both shared words of the composed parent ran"
    );
    assert_eq!(seen[0].0, sent_who, "create: same who, same at");
    assert_eq!(seen[1].0, update_who, "update: same who, same at");
    // only the arguments differ: the part values are gone, the plain ones and the ids are there
    let paths = |i: usize| {
        seen[i]
            .1
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(0), ["title", "credits", "credits"]);
    assert_eq!(seen[1].1, [("credits".to_owned(), ids[0].clone())]);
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
