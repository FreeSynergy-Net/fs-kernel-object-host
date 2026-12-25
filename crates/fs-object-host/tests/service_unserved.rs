//! A word the sheet declares and no native serves is no silent no-op: a sheet-only module starts and the word answers a coded refusal;
//! a module WITH natives that leaves one unserved does not start. Pattern: Conformance kit through `HostService`.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::ModuleRead as _;
use fs_kernel_service_shell::ServiceStart as _;
use fs_object_host::{HostService, HostedKind, NativeParts, NativeSource, reason};
use support::{copy_of_module, trusting};

/// A module with natives that serves nothing of its sheet.
struct Nothing;

impl NativeSource for Nothing {
    fn parts(&self, _: &[HostedKind]) -> NativeParts {
        NativeParts::none()
    }
}

/// A sheet-only module (no `NativeSource`): the word its sheet declares and nobody serves is DECLARED and answers a coded refusal at
/// call time, never a silent no-op; the module starts.
#[test]
fn a_sheet_only_module_declares_the_unserved_word_and_it_answers_a_coded_refusal() {
    use fs_kernel_interfaces::module::{Actor, Caller, Context};
    use fs_kernel_interfaces::object::{Command, CommandKey, KindName};
    use fs_kernel_types::{CheckedName as _, Utc};

    let root = copy_of_module("recipe", "unserved-sheet-only");
    let service =
        HostService::with_places("recipe", root.clone(), trusting(&root)).expect("a name");
    let (parts, me) = service.sample().expect("a sheet-only module starts");
    let declared = parts.declared();
    assert!(
        declared.get("recipe.scale").is_some(),
        "the unserved word is declared"
    );
    let cx = Context::from_connection(
        Caller::Connection(fs_kernel_way::Caller::made_up("1000", None)),
        Actor::Person,
        me,
    );
    let handler = fs_rpc::handled::Parts::handlers(&parts)
        .get("recipe.scale")
        .expect("a handler answers it");
    let unit = fs_rpc::handled::Parts::unit(&parts, &cx);
    let key = CommandKey::parse("recipe.scale").unwrap();
    let sent = Command::new(KindName::parse("Recipe").unwrap(), "Read", &key)
        .stamped_by_connection(cx.clone(), Utc::from_millis(0));
    let refused = support::runtime()
        .block_on(handler.run(&unit, &sent))
        .expect_err("a refusal, never an answer");
    assert_eq!(refused.detail(), reason::WORD_UNSERVED);
    // the door's admit runs before the handler: an AI seat is refused the word by the declaration, so "unserved" is told to nobody
    // who may not call it at all
    assert!(declared.admit("recipe.scale", &cx.clone().as_ai()).is_err());
    assert!(declared.admit("recipe.scale", &cx).is_ok());
}

/// A module WITH natives that leaves a word of its sheet unserved is no start: a half-served module is wrong.
#[test]
fn a_module_with_natives_that_leaves_a_sheet_word_unserved_does_not_start() {
    let root = copy_of_module("recipe", "unserved-with-natives");
    let service = HostService::with_places("recipe", root.clone(), trusting(&root))
        .expect("a name")
        .with_natives(Arc::new(Nothing));
    let said = service.sample().err().expect("no start").to_string();
    assert!(said.contains(reason::SHEET_WORD_UNSERVED));
}
