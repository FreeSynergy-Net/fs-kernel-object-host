//! The host does not start when it cannot serve what a sheet says (fail closed, M11).
//! Pattern: Conformance kit - one row per way of not starting.

mod support;

use std::sync::Arc;

use fs_object_host::{HostedKind, handlers_of, shipped_words};
use fs_record_words::ResolvedKind;
use support::*;

#[test]
fn every_joined_word_has_a_handler_under_its_key() {
    let handlers = handlers_of(
        &[hosted(note())],
        &shipped_words(),
        &rights(&person_of(fs_objects::ObjectId::new())),
    )
    .expect("starts");
    for word in ["create", "update", "delete", "restore", "purge"] {
        assert!(handlers.get(&format!("{KEY}.{word}")).is_some(), "{word}");
    }
}

#[test]
fn a_joined_word_without_a_word_object_does_not_start() {
    let kind = ResolvedKind::new(description()).joining("versions");
    let refused = refused(&[hosted(kind)]);
    assert_eq!(refused.says, "host.start.no-word");
    assert_eq!(refused.part, "versions");
}

#[test]
fn a_rule_with_an_unknown_maker_does_not_start() {
    let kind = note().ruling("delete", spec("no.such.leaf", &[], vec![]), "note.rule.x");
    let refused = refused(&[hosted(kind)]);
    assert_eq!(refused.says, "host.start.unknown-maker");
    assert_eq!(refused.part, "no.such.leaf");
}

#[test]
fn two_kinds_under_one_key_do_not_start() {
    let again = HostedKind {
        kind: Arc::new(note()),
        ..hosted(note())
    };
    let refused = refused(&[hosted(note()), again]);
    assert_eq!(refused.says, "host.start.key-taken");
}

fn refused(kinds: &[HostedKind]) -> fs_object_host::StartProblem {
    match handlers_of(
        kinds,
        &shipped_words(),
        &rights(&person_of(fs_objects::ObjectId::new())),
    ) {
        Err(problem) => problem,
        Ok(_) => panic!("the host started"),
    }
}

#[test]
fn a_rights_name_the_catalog_does_not_know_does_not_start() {
    use fs_kernel_rights::RightsCatalog;
    let owner = person_of(fs_objects::ObjectId::new());
    for name in ["", "everyone"] {
        let refused = fs_object_host::HostRights::named(name, &RightsCatalog::standard(), &owner)
            .err()
            .map(|p| p.says);
        assert_eq!(refused, Some("host.start.unknown-rights"), "{name:?}");
    }
}
