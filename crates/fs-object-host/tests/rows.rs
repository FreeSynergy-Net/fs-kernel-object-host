//! The 1a rows of the shared write words, run through the host: the handlers by key, a real store (in memory), no module code.
//! Pattern: Conformance kit - every row asks as the door would (a lookup by command key) and reads back through the unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;

use support::*;

use fs_record_words::ResolvedKind;

#[test]
fn a_sheet_only_kind_goes_through_the_whole_life() {
    let host = host(note());
    let id = host.created("Soup").record;
    assert_eq!(host.stored(&id).unwrap().fields["title"], ["Soup"]);

    let stale = host.run(&ask("update").on(&id).arg("title", "Stew").expecting("999"));
    assert_eq!(stale.expect_err("stale").status().code(), 409);
    assert_eq!(host.stored(&id).unwrap().fields["title"], ["Soup"]);

    let revision = host.stored(&id).unwrap().revision;
    host.run(
        &ask("update")
            .on(&id)
            .arg("title", "Stew")
            .expecting(&revision),
    )
    .expect("an update");
    assert_eq!(host.stored(&id).unwrap().fields["title"], ["Stew"]);

    assert_eq!(
        host.run(&ask("purge").on(&id))
            .expect_err("not in the trash")
            .status()
            .code(),
        404
    );
    host.run(&ask("delete").on(&id)).expect("a delete");
    assert!(host.stored(&id).unwrap().trashed);
    host.run(&ask("restore").on(&id)).expect("a restore");
    assert!(!host.stored(&id).unwrap().trashed);
    host.run(&ask("delete").on(&id)).expect("a delete");
    host.run(&ask("purge").on(&id)).expect("a purge");
    assert!(host.stored(&id).is_none());
}

#[test]
fn a_kind_without_restore_deletes_for_good() {
    let kind = ResolvedKind::new(description())
        .joining("create")
        .joining("delete");
    let host = host(kind);
    let id = host.created("Soup").record;
    host.run(&ask("delete").on(&id)).expect("a delete");
    assert!(host.stored(&id).is_none());
}

#[test]
fn owned_parts_go_with_their_owner_in_one_unit() {
    let host = host(note());
    let step = host.created("Step").record;
    let owner = host
        .run(&ask("create").arg("title", "Plan").arg("steps", &step))
        .unwrap()
        .record;
    host.run(&ask("delete").on(&owner)).expect("a delete");
    assert!(host.stored(&owner).unwrap().trashed && host.stored(&step).unwrap().trashed);
    host.run(&ask("restore").on(&owner)).expect("a restore");
    assert!(!host.stored(&step).unwrap().trashed);
    host.run(&ask("delete").on(&owner)).unwrap();
    host.run(&ask("purge").on(&owner)).expect("a purge");
    assert!(host.stored(&step).is_none(), "the part went with its owner");
}

#[test]
fn what_the_description_refuses_is_refused() {
    let host = host(note());
    for asked in [
        ask("create"),
        ask("create").arg("title", "a").arg("title", "b"),
        ask("create").arg("title", "a").arg("nothing", "x"),
        ask("create").arg("title", "a").arg("servings", "many"),
        ask("create")
            .on("urn:uuid:01900000-0000-7000-8000-0000000000aa")
            .arg("title", "a"),
    ] {
        assert_eq!(host.run(&asked).expect_err("refused").status().code(), 400);
    }
}

#[test]
fn a_rule_of_the_sheet_protects_the_anchor() {
    let kind = note().ruling(
        "delete",
        spec("not", &[], vec![spec("record.is-anchor", &[], vec![])]),
        "note.rule.me-stays",
    );
    let host = host(kind);
    let refused = host
        .run(&ask("delete").on(&host.me))
        .expect_err("me is never deleted");
    assert_eq!(refused.status().code(), 403);
    assert!(!host.stored(&host.me).unwrap().trashed);
    let other = host.created("Soup").record;
    host.run(&ask("delete").on(&other))
        .expect("another record may go");
}

#[test]
fn an_undo_unit_is_one_change() {
    let host = host(note());
    let made = host.created("Soup");
    let change = made.change.expect("a change");
    assert_eq!(change.object, made.record);
}

#[test]
fn a_record_of_another_kind_is_unknown_to_this_kind() {
    use fs_objects::{By, Envelope, ObjectId, Store as _, StoredObject, Write};
    let host = host(note());
    let other = ObjectId::new();
    let object = StoredObject::new(Envelope::new("Other", "x"), "Other", serde_json::json!({}));
    let mut object = object;
    object.envelope.id = other;
    let by = By::new("test", person_of(ObjectId::new()));
    runtime()
        .block_on(host.store.write_by(
            &by,
            vec![Write::Put {
                object,
                expect: None,
            }],
        ))
        .expect("a foreign record");
    let id = format!("urn:uuid:{other}");
    for word in ["update", "delete", "restore", "purge"] {
        let asked = ask(word).on(&id).arg("title", "x").expecting("1");
        assert_eq!(
            host.run(&asked).expect_err("unknown").status().code(),
            404,
            "{word}"
        );
    }
}

#[test]
fn a_unit_purges_only_what_it_just_removed() {
    use fs_record_words::RecordUnit as _;
    let host = host(note());
    let id = host.created("Soup").record;
    host.run(&ask("delete").on(&id)).expect("a delete");
    let unit = host.unit.scoped(&note());
    let refused = runtime()
        .block_on(unit.purge(&id))
        .expect_err("not removed here");
    assert_eq!(refused.status().code(), 400);
    assert!(host.stored(&id).is_some(), "the record and its images stay");
}
