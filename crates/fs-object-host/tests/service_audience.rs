//! The audience of a native word: the shared-word audience (barred for an AI) unless the sheet line asks for a STRICTER one
//! (`human_only`, `seat_only`); never a looser one. Pattern: Conformance kit through `HostService` over a copy of the recipe sheet
//! whose `recipe.scale` line is changed by the test.
#![allow(clippy::result_large_err)]

mod support;

use std::path::Path;

use fs_kernel_interfaces::module::{Actor, Caller, Context, ModuleRead as _};
use fs_kernel_service_shell::ServiceStart as _;
use fs_object_host::HostService;
use support::{copy_of_module, trusting};

/// The recipe sheet with `recipe.scale` carrying `extra` (a JSON member such as `"human_only": true`).
fn sheet_with(test: &str, extra: &str) -> std::path::PathBuf {
    let root = copy_of_module("recipe", test);
    let file = root.join("recipe/catalog/commands.json");
    let original = std::fs::read_to_string(&file).expect("the sheet");
    let changed = original.replacen(
        "\"capability\": \"recipe.scale\"",
        &format!("\"capability\": \"recipe.scale\", {extra}"),
        1,
    );
    assert_ne!(original, changed, "the scale line was found");
    std::fs::write(&file, changed).expect("write the sheet");
    root
}

fn facts_of_scale(root: &Path) -> fs_kernel_interfaces::module::CommandFacts {
    let service =
        HostService::with_places("recipe", root.to_path_buf(), trusting(root)).expect("a name");
    let (parts, _) = service.sample().expect("a sheet-only module starts");
    parts
        .declared()
        .get("recipe.scale")
        .expect("the word is declared")
        .clone()
}

#[test]
fn a_human_only_sheet_line_makes_the_native_word_people_only() {
    let root = sheet_with("audience-human", "\"human_only\": true");
    let facts = facts_of_scale(&root);
    assert!(facts.human_only, "a person only");
    // the door's admit runs before any handler: a bot is refused the word (unserved here), a person is admitted
    let service =
        HostService::with_places("recipe", root.clone(), trusting(&root)).expect("a name");
    let (parts, me) = service.sample().expect("starts");
    let on = |actor| {
        Context::from_connection(
            Caller::Connection(fs_kernel_way::Caller::made_up("1000", None)),
            actor,
            me.clone(),
        )
    };
    assert!(
        parts
            .declared()
            .admit("recipe.scale", &on(Actor::Bot))
            .is_err()
    );
    assert!(
        parts
            .declared()
            .admit("recipe.scale", &on(Actor::Person))
            .is_ok()
    );
}

#[test]
fn a_seat_only_sheet_line_makes_the_native_word_module_seat_only() {
    let facts = facts_of_scale(&sheet_with("audience-seat", "\"seat_only\": true"));
    assert!(facts.seat_only, "the seat of a module only");
}

#[test]
fn a_sheet_line_with_no_limit_keeps_the_shared_word_audience() {
    let root = copy_of_module("recipe", "audience-none");
    let facts = facts_of_scale(&root);
    assert!(!facts.human_only && !facts.seat_only);
    assert!(
        !matches!(facts.ai, fs_kernel_interfaces::module::AiAccess::Open),
        "an AI stays barred"
    );
}
