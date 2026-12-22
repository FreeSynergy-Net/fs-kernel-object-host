//! The generated sheet kit over the fixture modules: derived rows hold on a sound sheet, and the exits are 0/1/2/3.
//! Pattern: Conformance kit, asked as the binary asks (`run_kit_with` over a closed copy of the module).
#![allow(
    clippy::map_unwrap_or,
    clippy::doc_markdown,
    clippy::semicolon_if_nothing_returned,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    clippy::similar_names,
    clippy::many_single_char_names
)]

mod support;

use fs_object_host::{HostService, KitOutcome, run_kit_with};
use support::samples::{module_root, service_of};

fn outcome(module: &str, test: &str) -> KitOutcome {
    let root = module_root(module, test, None);
    run_kit_with(&service_of(module, &root))
}

fn lines(outcome: &KitOutcome) -> Vec<String> {
    match outcome {
        KitOutcome::Ran(lines) => lines.iter().map(ToString::to_string).collect(),
        other => panic!("the kit did not run: {other:?}"),
    }
}

#[test]
fn every_derived_row_holds_on_the_fixture_modules() {
    for module in ["messaging", "tasks", "games", "memo", "film", "recipe"] {
        let out = outcome(module, "all-ok");
        let all = lines(&out);
        assert!(all.len() > 8, "{module}: {all:?}");
        let failed: Vec<_> = all.iter().filter(|l| l.starts_with("FAIL")).collect();
        assert!(failed.is_empty(), "{module}: {failed:?}\n{all:#?}");
        assert_eq!(out.code(), 0, "{module}");
    }
}

#[test]
fn a_through_cycle_is_no_start_exit_3() {
    let out = outcome("cycle", "cycle");
    assert_eq!(out.code(), 3, "{out:?}");
    assert!(out.text().contains("host.sheet.sees"), "{}", out.text());
}

#[test]
fn a_window_time_that_is_not_host_stamped_is_no_start_exit_3() {
    let out = outcome("badwindow", "badwindow");
    assert_eq!(out.code(), 3, "{out:?}");
    assert!(out.text().contains("host-stamped"), "{}", out.text());
}

#[test]
fn a_sheet_that_cannot_be_read_is_exit_2() {
    let root = module_root("messaging", "gone", None);
    std::fs::remove_file(root.join("messaging/catalog/commands.json")).unwrap();
    let out = run_kit_with(&service_of("messaging", &root));
    assert_eq!(out.code(), 2, "{out:?}");
    let missing = HostService::with_places("nothing", root.clone(), support::trusting(&root));
    assert!(missing.is_ok());
}

/// M4 in the generated kit: an AI that writes a grant field is refused, as a row per grant field.
#[test]
fn the_kit_has_an_ai_grant_row_per_grant_field() {
    let out = outcome("tasks", "ai-grant");
    let all = lines(&out);
    assert!(
        all.iter().any(|l| l == "ok ai.grant tasks.assignee"),
        "{all:?}"
    );
    assert!(all.iter().any(|l| l == "ok ai.grant tasks.team"), "{all:?}");
}

/// M2b in the generated kit: a record that names someone but the owner is not seen by the owner's AI; invited, it is.
#[test]
fn the_kit_has_ai_shared_and_ai_invited_rows() {
    let all = lines(&outcome("messaging", "ai-shared"));
    for want in [
        "ok ai.shared conversations.list",
        "ok ai.invited conversations.list",
    ] {
        assert!(all.iter().any(|l| l == want), "{want}: {all:?}");
    }
}

/// The owned-part rows are generated for a composed field (C16 route b): the film fixture has `movies.credits`.
#[test]
fn the_kit_generates_the_owned_part_rows_for_a_composed_field() {
    let out = outcome("film", "part-rows");
    let all = lines(&out);
    for row in [
        "part.update-adds-removes",
        "part.stale-expect-writes-nothing",
    ] {
        assert!(
            all.iter().any(|l| l == &format!("ok {row} movies.credits")),
            "{row}: {all:#?}"
        );
    }
}
