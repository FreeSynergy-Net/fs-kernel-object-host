//! A native that REPLACES a generic word is as strict as that word (Advisor1 + Advisor3 must): declared wider than the generic audience
//! under the kind's ceiling it does not start (`host.start.native-weaker`); declared as strict it starts and runs under the same
//! `ai_access` check as the generic word before it runs. Pattern: Conformance rows through `ObjectHost::start_with` and the handler by key.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, Applied, CommandFacts, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Handler, Keyed, KindName, Reply, Stamped,
};
use fs_kernel_types::Utc;
use fs_object_host::{HostUnit, Natives, ObjectHost, facts_of, shipped_words};
use fs_objects::{By, ObjectId, TursoStore};
use support::*;

struct Native(&'static str);

impl Keyed for Native {
    fn key(&self) -> &str {
        self.0
    }
}

impl Handler<HostUnit> for Native {
    fn run<'a>(&'a self, _: &'a HostUnit, _: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "reached-the-native")) })
    }
}

/// The kind with every shared word but `delete` (the native replaces it).
fn kind_without_delete() -> fs_record_words::ResolvedKind {
    let mut kind = fs_record_words::ResolvedKind::new(description())
        .naming(fs_kernel_types::PartName::parse("title").unwrap())
        .expect("the field exists");
    for word in ["create", "update", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

fn started(declare: impl FnOnce(CommandFacts) -> CommandFacts) -> Result<ObjectHost, String> {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let mut object = fs_objects::StoredObject::new(
        fs_objects::Envelope::new(TYPE, "me"),
        TYPE,
        serde_json::json!({}),
    );
    object.envelope.id = me;
    rt.block_on(fs_objects::Store::birth(
        store.as_ref(),
        &By::new("test", owner.clone()),
        object,
    ))
    .unwrap();
    let kind = hosted(kind_without_delete());
    let mut facts = facts_of(&kind).expect("facts");
    facts.push(declare(CommandFacts::new(
        CommandKey::parse("note.delete").unwrap(),
        KindName::parse(TYPE).unwrap(),
        "Delete",
    )));
    ObjectHost::start_with(
        KEY,
        store,
        owner.clone(),
        rights(&owner),
        Declaration::of(facts).expect("a declaration"),
        vec![kind],
        &shipped_words(),
        Natives::of(vec![Box::new(Native("note.delete"))], vec![]),
    )
    .map_err(|p| format!("{} {}", p.says, p.part))
}

fn detail(host: &ObjectHost, ai: bool) -> String {
    let cx = if ai {
        who(Actor::Person).as_ai()
    } else {
        who(Actor::Person)
    };
    let handler = fs_rpc::handled::Parts::handlers(host)
        .get("note.delete")
        .expect("the native is registered");
    let command = Command::new(
        KindName::parse(TYPE).unwrap(),
        "Delete",
        &CommandKey::parse("note.delete").unwrap(),
    );
    let sent = command.stamped_by_connection(cx.clone(), Utc::from_millis(0));
    let unit = fs_rpc::handled::Parts::unit(host, &cx);
    runtime()
        .block_on(handler.run(&unit, &sent))
        .err()
        .map(|r| r.detail().to_owned())
        .unwrap_or_default()
}

/// A native declared WIDER than the generic word (open to an AI where the kind's ceiling bars it) does not start.
#[test]
fn a_replacing_native_declared_wider_than_the_generic_word_does_not_start() {
    let said = started(|facts| facts).err().expect("refused");
    assert_eq!(said, "host.start.native-weaker note.delete");
}

/// Declared as strict (no AI) it starts, and an AI that gets past the door is stopped by the host before the native runs; a person
/// reaches the native.
#[test]
fn a_replacing_native_as_strict_runs_under_the_ai_check() {
    let host = started(CommandFacts::not_for_ai).expect("starts");
    assert_eq!(
        detail(&host, true),
        "ai-not-allowed",
        "an AI is stopped by the host"
    );
    assert_eq!(
        detail(&host, false),
        "reached-the-native",
        "a person reaches it"
    );
}

/// Declared human-only (narrower than no-AI) it starts too.
#[test]
fn a_replacing_native_for_people_only_starts() {
    started(CommandFacts::for_people_only).expect("starts");
}
