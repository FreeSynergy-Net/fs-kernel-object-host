//! A sample row is read-only: nobody writes it, and it never lands in a real store.
//! Pattern: Conformance kit - one row per word that must refuse a sample row, and one that shows the own layer is free.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_interfaces::object::Keyed as _;

use support::samples::*;

fn refused_with(
    result: Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal>,
) -> String {
    let why = result.expect_err("refused");
    format!("{} {}", why.kind().key(), why.detail())
}

/// S-7: update and delete of a sample row are refused `shipped-layer`; restore and purge (nothing is in the trash to bring back or to
/// forget) are refused too; a try on a sample part by its own id answers like an id that is not there.
#[test]
fn s7_a_sample_row_is_never_edited() {
    let parts = started(&film_root("s7", Some(&shipped_set())));
    let arrival = movie(&parts, "Arrival");
    let part_id = arrival.parts("credits")[0]["id"][0].clone();
    for (word, args) in [
        ("update", vec![("title", "Changed")]),
        ("delete", vec![]),
        ("restore", vec![]),
        ("purge", vec![]),
    ] {
        let said = refused_with(word_on(&parts, word, &arrival.id, &arrival.revision, &args));
        let layer = matches!(word, "update" | "delete");
        assert!(said.contains("shipped-layer") || !layer, "{word}: {said}");
    }
    // a part is reached only through its parent: its own id answers like an id that is not there
    let said = refused_with(word_on(
        &parts,
        "update",
        &part_id,
        &arrival.revision,
        &[("role", "writer")],
    ));
    assert!(said.contains("unknown-record"), "{said}");
    let again = movie(&parts, "Arrival");
    assert_eq!(again.plain("title"), ["Arrival"]);
    assert_eq!(again.parts("credits").len(), 2);
}

fn word_on(
    parts: &fs_object_host::ObjectHost,
    word_key: &str,
    id: &str,
    revision: &str,
    args: &[(&str, &str)],
) -> Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal> {
    word(parts, word_key, Some(id), Some(revision), args)
}

/// S-8: the own layer is free beside the sample rows: a person's own record is made, edited and deleted, the sample rows stay.
#[test]
fn s8_an_own_record_lives_beside_the_samples() {
    let parts = started(&film_root("s8", Some(&shipped_set())));
    let made = word(&parts, "create", None, None, &[("title", "Mine")]).expect("a create");
    assert_eq!(movies(&parts).len(), 4);
    let rev = movie(&parts, "Mine").revision;
    let edit = [("title", "Mine, edited")];
    word(&parts, "update", Some(&made.record), Some(&rev), &edit).expect("an update");
    let rev = movie(&parts, "Mine, edited").revision;
    word(&parts, "delete", Some(&made.record), Some(&rev), &[]).expect("a delete");
    assert_eq!(movies(&parts).len(), 3, "the three samples are still there");
}
