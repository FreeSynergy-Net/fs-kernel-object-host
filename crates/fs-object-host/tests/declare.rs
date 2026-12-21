//! The declaration the host derives for a hosted kind: every generated shared word is for a person only (fail closed), the
//! declaration is whole, and a hand-declared native keeps its own audience. Pattern: Conformance kit - asked as the wrapper reads it.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_interfaces::module::{Audience, CommandFacts, HasAudience as _};
use fs_kernel_interfaces::object::{CheckedName as _, CommandKey, KindName};
use fs_object_host::{declaration_of, facts_of};
use support::*;

#[test]
fn every_generated_word_is_for_a_person_in_person_only() {
    let facts = facts_of(&hosted(note())).expect("the facts");
    assert_eq!(facts.len(), 5);
    for f in &facts {
        assert_eq!(
            f.audience(),
            Audience::people_in_person(),
            "{} must not be open to a bot, a run or an AI",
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
