//! Conformance rows R2, R3, R7, R8, R9, R10 of the shared object host that no other test file covers (see `ROWS.md`).
//! Pattern: Conformance kit - asked as the door and the wrapper ask: by command key, `Declaration::admit`, `admit_revert`.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, ModuleRead as _, PageQuery, admit_revert};
use fs_object_host::{ObjectHost, declaration_of, shipped_words};
use support::*;

fn ids_of(host: &Host) -> Vec<String> {
    let store: Arc<dyn fs_objects::Store> = host.store.clone();
    let parts = ObjectHost::start_open(
        KEY,
        store,
        host.owner.clone(),
        rights(&host.owner),
        declaration_of(&[hosted(note())]).unwrap(),
        vec![hosted(note())],
        &shipped_words(),
    )
    .expect("the host starts");
    let mut query = PageQuery::default();
    query.form = "notes".into();
    let page = runtime()
        .block_on(parts.page(&who(Actor::Person), query))
        .expect("a page");
    page.records.iter().map(|r| r.id.clone()).collect()
}

#[test]
fn r2_restore_brings_a_record_back_into_the_page_and_purge_removes_it_for_good() {
    let host = host(note());
    let id = host.created("Soup").record;
    host.run(&ask("delete").on(&id)).expect("a delete");
    assert!(!ids_of(&host).contains(&id), "trash is not in the page");
    host.run(&ask("restore").on(&id)).expect("a restore");
    assert!(ids_of(&host).contains(&id), "restored is back");
    host.run(&ask("delete").on(&id)).unwrap();
    host.run(&ask("purge").on(&id)).expect("a purge");
    assert!(!ids_of(&host).contains(&id));
    assert!(object_of(&host, &id).is_none(), "gone for good");
}

#[test]
fn r3_a_refused_word_names_its_reason_and_changes_nothing() {
    let kind = note().ruling(
        "delete",
        spec("not", &[], vec![spec("record.is-anchor", &[], vec![])]),
        "note.rule.me-stays",
    );
    let host = host(kind);
    let refused = host.run(&ask("delete").on(&host.me)).expect_err("refused");
    assert_eq!(refused.status().code(), 403);
    assert!(
        refused.detail().contains("note.rule.me-stays"),
        "the reason is named: {}",
        refused.detail()
    );
    assert!(object_of(&host, &host.me).is_some());
}

#[test]
fn r7_no_bot_is_admitted_on_any_generated_word() {
    let declared = declaration_of(&[hosted(note())]).expect("a declaration");
    for word in ["create", "update", "delete", "restore", "purge"] {
        let key = format!("{KEY}.{word}");
        let refused = declared
            .admit(&key, &who(Actor::Bot))
            .expect_err("a bot is refused");
        assert_eq!(refused.status().code(), 403, "{word}");
        assert!(declared.admit(&key, &who(Actor::Person)).is_ok(), "{word}");
    }
}

#[test]
fn r8_a_revert_of_an_unknown_change_is_refused_never_guessed() {
    let host = host(note());
    let made = host.created("Soup");
    let real = made.change.expect("a change").object;
    let parts = ObjectHost::start_open(
        KEY,
        host.store.clone(),
        host.owner.clone(),
        rights(&host.owner),
        declaration_of(&[hosted(note())]).unwrap(),
        vec![hosted(note())],
        &shipped_words(),
    )
    .expect("the host starts");
    let core = fs_rpc::handled::Handled::new(parts).expect("starts");
    let cx = who(Actor::Person);
    for change in [
        "",
        "nonsense",
        "urn:uuid:01900000-0000-7000-8000-0000000000aa",
        &real,
    ] {
        let refused = runtime()
            .block_on(admit_revert(&core, &cx, change))
            .expect_err("never guessed");
        assert_eq!(refused.status().code(), 404, "{change:?}");
    }
}

#[test]
fn r9_the_naming_field_names_the_object_and_trashed_is_an_index_field() {
    let host = host(note());
    let id = host.created("Soup").record;
    let object = object_of(&host, &id).unwrap();
    assert_eq!(object.envelope.name, "Soup");
    assert!(
        object
            .index
            .get("trashed")
            .is_none_or(|v| v.iter().all(|t| t != "true"))
    );
    host.run(&ask("delete").on(&id)).unwrap();
    let object = object_of(&host, &id).unwrap();
    assert!(
        object
            .index
            .get("trashed")
            .is_some_and(|v| v.iter().any(|t| t == "true"))
    );
    assert!(
        !object.content.to_string().contains("trashed"),
        "not a content field"
    );
    host.run(&ask("restore").on(&id)).unwrap();
    let object = object_of(&host, &id).unwrap();
    assert!(
        object
            .index
            .get("trashed")
            .is_none_or(|v| v.iter().all(|t| t != "true"))
    );
    // A rename follows the naming field.
    let rev = host.stored(&id).unwrap().revision;
    host.run(&ask("update").on(&id).arg("title", "Stew").expecting(&rev))
        .unwrap();
    assert_eq!(object_of(&host, &id).unwrap().envelope.name, "Stew");
}

#[test]
fn r10_an_old_key_is_not_served_today() {
    let host = host(note());
    let declared = declaration_of(&[hosted(note())]).unwrap();
    assert!(host.handlers.get("note.make").is_none(), "no silent alias");
    let refused = declared
        .admit("note.make", &who(Actor::Person))
        .expect_err("unknown");
    assert_eq!(refused.status().code(), 404);
}

#[test]
#[ignore = "CHECKLIST: Security must before any module ships old_keys (the host resolves an old key to its primary BEFORE the door check)"]
fn r10_an_old_key_resolves_to_its_primary_and_never_bypasses_a_right() {
    // Open card: the kind sheet has no `old_keys` in the host yet; `note.make` stands for an old key of `note.create`.
    let host = host(note());
    let declared = declaration_of(&[hosted(note())]).unwrap();
    assert!(
        host.handlers.get("note.make").is_some(),
        "one handler under both names"
    );
    let refused = declared
        .admit("note.make", &who(Actor::Bot))
        .expect_err("a bot");
    assert_eq!(
        refused.status().code(),
        403,
        "forbidden like the primary, not unknown"
    );
}
