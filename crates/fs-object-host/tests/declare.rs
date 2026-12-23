//! The declaration the host derives for a hosted kind: every generated shared word bars an AI seat, the
//! declaration is whole, and a hand-declared native keeps its own audience. Pattern: Conformance kit - asked as the wrapper reads it.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_interfaces::decision::Decide as _;
use fs_kernel_interfaces::module::{Actor, Audience, CommandFacts, HasAudience as _};
use fs_kernel_interfaces::object::{CheckedName as _, CommandKey, KindName};
use fs_object_host::{declaration_of, facts_of};
use support::*;

#[test]
fn every_generated_word_is_open_to_everyone_but_an_ai_seat() {
    let facts = facts_of(&hosted(note())).expect("the facts");
    assert_eq!(facts.len(), 5);
    for f in &facts {
        // A shared `purge` is for a person IN PERSON only (no bot, no run, no AI); every other word bars only an AI seat.
        if f.key.as_str().rsplit('.').next() == Some("purge") {
            assert_eq!(
                f.audience(),
                Audience::people_in_person(),
                "{} is for a person only",
                f.key
            );
            continue;
        }
        assert_eq!(
            f.audience(),
            Audience::not_ai(),
            "{} must bar an AI seat",
            f.key
        );
        assert!(
            Audience::not_ai()
                .decide(&who(Actor::Person))
                .granted()
                .is_some(),
            "a person passes {}",
            f.key
        );
        assert!(
            Audience::not_ai()
                .decide(&who(Actor::Person).as_ai())
                .granted()
                .is_none(),
            "an AI seat is refused {}",
            f.key
        );
    }
}

#[test]
fn the_keys_are_the_kind_key_and_the_joined_word() {
    let facts = facts_of(&hosted(note())).expect("the facts");
    for word in ["create", "update", "delete", "restore", "purge"] {
        assert!(
            facts
                .iter()
                .any(|f| f.key.to_string() == format!("{KEY}.{word}")),
            "no command for {word}"
        );
    }
}

#[test]
fn the_declaration_is_whole() {
    assert!(declaration_of(&[hosted(note())]).is_ok());
}

#[test]
fn a_hand_declared_native_keeps_its_own_audience() {
    let native = CommandFacts::new(
        CommandKey::parse("note.ping").unwrap(),
        KindName::parse(TYPE).unwrap(),
        "Update",
    );
    assert_eq!(native.audience(), Audience::anyone());
}
