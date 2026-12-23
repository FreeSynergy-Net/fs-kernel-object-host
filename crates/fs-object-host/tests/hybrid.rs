//! A hybrid module (hosted kinds plus words of its own) starts only when the handlers and the declaration say the same (fail closed),
//! and no native word takes a secret value. Pattern: Conformance kit - one row per way of not starting, and the rows that start.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_interfaces::module::{Applied, CommandFacts, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{
    CommandKey, Handler, Handlers, Keyed, KindName, Reply, Stamped,
};
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::{BasicType, FieldDescription, PartName, TypeDescription};
use fs_object_host::{
    DeclaredParam, HostUnit, Natives, SecretArgs, StartProblem, declaration_of, handlers_of,
    shipped_words, with_natives,
};
use fs_record_words::ResolvedKind;
use support::*;

/// A native word: answers a test refusal when it runs, so a run that reaches it is told from a run the floor stopped.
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

fn natives(keys: &[&'static str]) -> Natives {
    with_params(keys, vec![])
}

fn with_params(keys: &[&'static str], params: Vec<DeclaredParam>) -> Natives {
    Natives::of(
        keys.iter()
            .map(|k| Box::new(Native(k)) as Box<dyn Handler<HostUnit>>)
            .collect(),
        params,
    )
}

fn secret_note() -> ResolvedKind {
    let description = TypeDescription::new("Note", "notes", "as2:Note", "Note")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("token", BasicType::Secret));
    let mut kind = ResolvedKind::new(description)
        .naming(PartName::parse("title").unwrap())
        .expect("the field exists");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

/// The declaration of the hosted kind plus `extra` native keys.
fn declared(kind: &ResolvedKind, extra: &[&str]) -> Declaration {
    let mut facts = fs_object_host::facts_of(&hosted(kind.clone())).expect("facts");
    for key in extra {
        facts.push(CommandFacts::new(
            CommandKey::parse(key).unwrap(),
            KindName::parse(TYPE).unwrap(),
            "Update",
        ));
    }
    Declaration::of(facts).expect("a declaration")
}

fn shared(kind: &ResolvedKind) -> Handlers<HostUnit> {
    handlers_of(
        &[hosted(kind.clone())],
        &shipped_words(),
        &rights(&person_of(fs_objects::ObjectId::new())),
    )
    .expect("starts")
}

fn start(
    kind: &ResolvedKind,
    natives: Natives,
    extra: &[&str],
) -> Result<Handlers<HostUnit>, StartProblem> {
    let floor = SecretArgs::from_kinds(&[hosted(kind.clone())]);
    with_natives(shared(kind), natives, &declared(kind, extra), &floor)
}

fn says(result: Result<Handlers<HostUnit>, StartProblem>) -> String {
    match result {
        Err(problem) => format!("{} {}", problem.says, problem.part),
        Ok(_) => "started".into(),
    }
}

#[test]
fn a_sheet_only_module_with_no_natives_starts() {
    let all = declaration_of(&[hosted(note())]).unwrap();
    let floor = SecretArgs::from_kinds(&[hosted(note())]);
    assert_eq!(
        says(with_natives(shared(&note()), Natives::none(), &all, &floor)),
        "started"
    );
}

#[test]
fn a_native_word_the_sheet_declares_starts() {
    assert_eq!(
        says(start(&note(), natives(&["note.lookup"]), &["note.lookup"])),
        "started"
    );
}

#[test]
fn a_native_word_the_sheet_does_not_declare_does_not_start() {
    assert_eq!(
        says(start(&note(), natives(&["note.lookup"]), &[])),
        "host.start.native-undeclared note.lookup"
    );
}

#[test]
fn a_declared_word_with_no_handler_does_not_start() {
    assert_eq!(
        says(start(&note(), Natives::none(), &["note.lookup"])),
        "host.start.declared-without-handler note.lookup"
    );
}

#[test]
fn a_native_word_cannot_take_a_shared_key() {
    assert_eq!(
        says(start(&note(), natives(&["note.create"]), &[])),
        "host.start.key-taken note.create"
    );
}

fn param(key: &str, path: &str) -> DeclaredParam {
    DeclaredParam {
        key: key.into(),
        path: path.into(),
    }
}

#[test]
fn a_native_word_whose_declared_parameter_names_a_secret_field_does_not_start() {
    for path in ["token", "token.x", "token[0]", "owned.token"] {
        let natives = with_params(&["note.lookup"], vec![param("note.lookup", path)]);
        assert_eq!(
            says(start(&secret_note(), natives, &["note.lookup"])),
            format!("host.start.native-secret-param {path}"),
            "{path}"
        );
    }
}

#[test]
fn a_parameter_of_another_word_or_a_plain_field_does_not_stop_a_native() {
    let natives = with_params(
        &["note.lookup"],
        vec![param("note.lookup", "title"), param("note.other", "token")],
    );
    assert_eq!(
        says(start(&secret_note(), natives, &["note.lookup"])),
        "started"
    );
}

fn run(handlers: &Handlers<HostUnit>, asked: &Ask<'_>) -> String {
    let host = host(secret_note());
    let handler = handlers.get(&format!("{KEY}.lookup")).expect("registered");
    let refused = runtime()
        .block_on(handler.run(&host.unit, &asked.stamped()))
        .expect_err("the test word always refuses");
    format!("{refused:?}")
}

#[test]
fn a_native_word_that_is_sent_a_secret_value_is_refused_before_it_runs() {
    let handlers = start(&secret_note(), natives(&["note.lookup"]), &["note.lookup"]).unwrap();
    for path in ["token", "token.x", "token[0]", "owned.token"] {
        let said = run(&handlers, &ask("lookup").arg(path, "s3cret"));
        assert!(said.contains("secret-through-host"), "{path}: {said}");
        assert!(!said.contains("reached-the-native"), "{path}");
    }
}

#[test]
fn a_native_word_without_a_secret_argument_runs() {
    let handlers = start(&secret_note(), natives(&["note.lookup"]), &["note.lookup"]).unwrap();
    let said = run(&handlers, &ask("lookup").arg("title", "Key"));
    assert!(said.contains("reached-the-native"), "{said}");
}

#[test]
fn the_sheet_hands_the_declared_parameters_of_every_command() {
    let json = r#"{"catalog_version":"1.0.0","module":"notes","contract":"notes","contract_version":"0.1.0","commands":[{"capability":"note.lookup","object":"notes","activity":"Read","params":[{"path":"title"},{"path":"token"}]},{"capability":"note.other","object":"notes","activity":"Read"}]}"#;
    let params = fs_object_host::JsonSheet::parse("notes", json, "")
        .unwrap()
        .declared_params();
    assert_eq!(
        params,
        vec![param("note.lookup", "title"), param("note.lookup", "token")]
    );
    // text that is no catalog is no sheet at all (the typed reader refuses it at the edge)
    assert!(fs_object_host::JsonSheet::parse("notes", "not json", "").is_err());
}

#[test]
fn a_shared_word_is_refused_a_secret_of_an_owned_part_kind_through_its_parent() {
    let part = TypeDescription::new("Part", "parts", "as2:Note", "Part")
        .field(FieldDescription::new("label", BasicType::Text))
        .field(FieldDescription::new("pin", BasicType::Secret));
    let mut part = ResolvedKind::new(part);
    for word in ["create", "update"] {
        part = part.joining(word);
    }
    let kinds = [
        hosted(note()),
        fs_object_host::HostedKind {
            key: "part".into(),
            kind: std::sync::Arc::new(part),
            forms: vec![],
        },
    ];
    let handlers = handlers_of(
        &kinds,
        &shipped_words(),
        &rights(&person_of(fs_objects::ObjectId::new())),
    )
    .expect("starts");
    let host = host(note());
    let handler = handlers.get(&format!("{KEY}.update")).expect("registered");
    for path in ["parts[0].pin", "pin", "parts.x.pin"] {
        let refused = runtime()
            .block_on(handler.run(&host.unit, &ask("update").arg(path, "1234").stamped()))
            .expect_err("a secret never goes through the host");
        assert!(
            format!("{refused:?}").contains("secret-through-host"),
            "{path}"
        );
    }
}
