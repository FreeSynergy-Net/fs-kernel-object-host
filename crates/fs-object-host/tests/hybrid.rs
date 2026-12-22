//! A hybrid module (hosted kinds plus words of its own) starts only when the handlers and the declaration say the same (fail closed).
//! Pattern: Conformance kit - one row per way of not starting, and the row that starts.

mod support;

use fs_kernel_interfaces::module::{Applied, CommandFacts, Declaration};
use fs_kernel_interfaces::object::{CommandKey, Handler, Keyed, KindName, Reply, Stamped};
use fs_object_host::{HostUnit, declaration_of, handlers_of, shipped_words, with_natives};
use fs_types::CheckedName as _;
use support::*;

/// A native word: answers nothing, only holds a key.
struct Native(&'static str);

impl Keyed for Native {
    fn key(&self) -> &str {
        self.0
    }
}

impl Handler<HostUnit> for Native {
    fn run<'a>(&'a self, _: &'a HostUnit, _: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async {
            Err(fs_kernel_interfaces::module::Refusal::saying(
                &fs_kernel_interfaces::module::kinds::UNSUPPORTED,
                "a test word",
            ))
        })
    }
}

fn natives(keys: &[&'static str]) -> Vec<Box<dyn Handler<HostUnit>>> {
    keys.iter()
        .map(|k| Box::new(Native(k)) as Box<dyn Handler<HostUnit>>)
        .collect()
}

/// The declaration of the hosted kind plus `extra` native keys.
fn declared(extra: &[&str]) -> Declaration {
    let kind = note();
    let mut facts = fs_object_host::facts_of(&hosted(kind)).expect("facts");
    for key in extra {
        facts.push(CommandFacts::new(
            CommandKey::parse(key).unwrap(),
            KindName::parse(TYPE).unwrap(),
            "Update",
        ));
    }
    Declaration::of(facts).expect("a declaration")
}

fn shared() -> fs_kernel_interfaces::object::Handlers<HostUnit> {
    handlers_of(
        &[hosted(note())],
        &shipped_words(),
        &rights(&person_of(fs_objects::ObjectId::new())),
    )
    .expect("starts")
}

fn says(
    result: Result<fs_kernel_interfaces::object::Handlers<HostUnit>, fs_object_host::StartProblem>,
) -> String {
    match result {
        Err(problem) => format!("{} {}", problem.says, problem.part),
        Ok(_) => "started".into(),
    }
}

#[test]
fn a_sheet_only_module_with_no_natives_starts() {
    let all = declaration_of(&[hosted(note())]).unwrap();
    assert_eq!(says(with_natives(shared(), vec![], &all)), "started");
}

#[test]
fn a_native_word_the_sheet_declares_starts() {
    let all = declared(&["note.lookup"]);
    assert_eq!(
        says(with_natives(shared(), natives(&["note.lookup"]), &all)),
        "started"
    );
}

#[test]
fn a_native_word_the_sheet_does_not_declare_does_not_start() {
    let all = declared(&[]);
    assert_eq!(
        says(with_natives(shared(), natives(&["note.lookup"]), &all)),
        "host.start.native-undeclared note.lookup"
    );
}

#[test]
fn a_declared_word_with_no_handler_does_not_start() {
    let all = declared(&["note.lookup"]);
    assert_eq!(
        says(with_natives(shared(), vec![], &all)),
        "host.start.declared-without-handler note.lookup"
    );
}

#[test]
fn a_native_word_cannot_take_a_shared_key() {
    let all = declared(&[]);
    assert_eq!(
        says(with_natives(shared(), natives(&["note.create"]), &all)),
        "host.start.key-taken note.create"
    );
}
