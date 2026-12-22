//! Owned parts of a field only the module's native words write (`read_only`: route B), and the undo of a unit that wrote parts.
//! Pattern: Conformance kit - a hybrid host whose native words call the helpers of the unit (`create_with_parts`, `add_part`, `set_part`).
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_object_host::{HostUnit, HostedKind, Natives};
use fs_objects::{ActivityId, By, Outcome, Store as _};
use fs_record_words::{Fields, ResolvedKind};
use support::parts::*;
use support::runtime;

const OPEN: &str = "publications.open";
const ADD: &str = "publications.add-file";
const SET: &str = "publications.set-file";

#[derive(Clone, Copy)]
enum Op {
    Open,
    Add,
    Set,
}

/// A native word: reads its arguments plainly (`title`, `path`, `stamp`, `part`) and hands the parts to the helpers of the unit.
struct Native {
    key: &'static str,
    op: Op,
    kind: Arc<ResolvedKind>,
}

impl Keyed for Native {
    fn key(&self) -> &str {
        self.key
    }
}

fn arg(sent: &Stamped, name: &str) -> Vec<String> {
    sent.command()
        .what
        .args
        .iter()
        .filter(|a| a.path == name)
        .map(|a| a.text.clone())
        .collect()
}

fn file(path: &str, stamp: Option<&str>) -> Fields {
    let mut f = Fields::new();
    f.insert("path".into(), vec![path.into()]);
    if let Some(stamp) = stamp {
        f.insert("stamp".into(), vec![stamp.into()]);
    }
    f
}

impl Handler<HostUnit> for Native {
    fn run<'a>(&'a self, state: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let unit = state.scoped(&self.kind);
            let record = sent.command().what.record.clone().unwrap_or_default();
            let stamp = arg(sent, "stamp").pop();
            let mut done = Applied::default();
            match self.op {
                Op::Open => {
                    let mut fields = Fields::new();
                    fields.insert("title".into(), arg(sent, "title"));
                    let parts = arg(sent, "path")
                        .iter()
                        .map(|p| ("files".to_owned(), file(p, stamp.as_deref())))
                        .collect();
                    let added = unit.create_with_parts(fields, parts).await?;
                    done.record = added.id;
                    done.change = Some(added.change);
                }
                Op::Add => {
                    let path = arg(sent, "path").pop().unwrap_or_default();
                    let added = unit
                        .add_part(&record, "files", file(&path, stamp.as_deref()))
                        .await?;
                    done.record = added.id;
                    done.change = Some(added.change);
                }
                Op::Set => {
                    let part = arg(sent, "part").pop().unwrap_or_default();
                    let mut values = Fields::new();
                    if let Some(path) = arg(sent, "path").pop() {
                        values.insert("path".into(), vec![path]);
                    }
                    if let Some(stamp) = stamp {
                        values.insert("stamp".into(), vec![stamp]);
                    }
                    done.change = Some(unit.set_part(&record, &part, values).await?);
                    done.record = record;
                }
            }
            Ok(done)
        })
    }
}

fn natives(kinds: &[HostedKind]) -> (Natives, Vec<(&'static str, &'static str)>) {
    let kind = kinds
        .iter()
        .find(|k| k.key == "publications")
        .map(|k| Arc::clone(&k.kind))
        .expect("the kind");
    let words = [(OPEN, Op::Open), (ADD, Op::Add), (SET, Op::Set)];
    let handlers = words
        .iter()
        .map(|(key, op)| {
            Box::new(Native {
                key,
                op: *op,
                kind: Arc::clone(&kind),
            }) as Box<dyn Handler<HostUnit>>
        })
        .collect();
    let keys = words.iter().map(|(k, _)| (*k, "Publication")).collect();
    (Natives::of(handlers, Vec::new()), keys)
}

fn world() -> World {
    world_of("publication", "Publication", natives)
}

fn a(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect()
}

fn run(
    w: &World,
    key: &str,
    record: Option<&str>,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal> {
    w.run(key, "Publication", record, None, &a(args))
}

#[test]
fn a_plain_create_or_update_that_carries_the_read_only_field_is_refused_by_name() {
    let w = world();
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
    let w = world();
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
    let w = world();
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
    let w = world();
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
    let w = world();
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

const PUB: Spec = Spec {
    name: "publication",
    parent_key: "publications",
    parent_type: "Publication",
    field: "files",
    part_key: "publication-files",
    part_type: "PubFile",
    base: &[("title", "T")],
    good: |_| Vec::new(),
    missing: &[],
    bad_choice: &[],
    edit: ("path", "x"),
};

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
