//! The projection reads of a native: the declared fields only, with the host's own authority, for the listed native words only; one
//! refusal for everything that is not there; no secret, no unlisted naming field, no sample or shipped row.
//! Pattern: Conformance rows through `ObjectHost::start_with` and the handler by key (the world is in `support/projection_world.rs`).
#![allow(clippy::too_many_lines)]

mod support;

use fs_kernel_interfaces::module::{Actor, PageQuery};
use fs_object_host::Match;
use serde_json::{Value, json};
use support::projection_world::*;
use support::{runtime, who};

/// Only the declared fields leave.
#[test]
fn only_the_declared_fields_leave() {
    let w = world(&projection(&["title"], &["note.names"]), &["note.names"]).expect("starts");
    let id = w.put(&json!({ "title": ["hello"], "servings": ["4"] }), &[]);
    let said = w.says("note.names", get("names", &id));
    assert!(said.contains("title") && said.contains("hello"), "{said}");
    assert!(!said.contains("servings"), "{said}");
}

/// Unknown projection, unknown record, a bad id, a trashed record and one with no name: ONE refusal.
#[test]
fn everything_that_is_not_there_is_one_refusal() {
    let w = world(&projection(&["title"], &["note.names"]), &["note.names"]).expect("starts");
    let nameless = w.put(&json!({ "servings": ["2"] }), &[]);
    let there = w.put(&titled("t"), &[]);
    for (label, ask) in [
        ("unknown projection", get("other", &there)),
        (
            "unknown record",
            get("names", "urn:uuid:00000000-0000-0000-0000-000000000000"),
        ),
        ("bad id", get("names", "garbage")),
        ("no name", get("names", &nameless)),
    ] {
        assert_eq!(w.says("note.names", ask), "unknown-record", "{label}");
    }
    assert!(w.says("note.names", get("names", &there)).contains('t'));
}

/// Find by text and by a declared field; paging by the last id; a field not declared is refused.
#[test]
fn find_matches_pages_and_refuses_an_undeclared_field() {
    let w = world(
        &projection(&["title", "steps"], &["note.names"]),
        &["note.names"],
    )
    .expect("starts");
    let mut ids: Vec<String> = ["Alpha one", "alpha two", "Beta"]
        .iter()
        .map(|t| w.put(&json!({ "title": [t], "steps": ["s1"] }), &[]))
        .collect();
    ids.sort();
    let first = w.says("note.names", Ask::Find(text("ALPHA"), None, 1));
    let (row, next) = first.split_once('|').expect("a page");
    assert!(ids.contains(&row.to_owned()) && !next.is_empty(), "{first}");
    let rest = w.says(
        "note.names",
        Ask::Find(text("alpha"), Some(next.to_owned()), 10),
    );
    assert!(rest.ends_with('|') && !rest.starts_with('|'), "{rest}");
    let by = w.says(
        "note.names",
        Ask::Find(Match::Field("steps".into(), "s1".into()), None, 10),
    );
    assert_eq!(by.split('|').next().unwrap().split(',').count(), 3, "{by}");
    let refused = w.says(
        "note.names",
        Ask::Find(Match::Field("servings".into(), "1".into()), None, 10),
    );
    assert_eq!(refused, "unknown-record");
}

/// A native word the sheet does not list for the projection is refused (P1), and so is a computed page's unit.
#[test]
fn only_the_listed_words_read_and_a_page_source_does_not() {
    let w = world(
        &projection(&["title"], &["note.names"]),
        &["note.names", "note.other"],
    )
    .expect("starts");
    let id = w.put(&titled("t"), &[]);
    assert!(w.says("note.names", get("names", &id)).contains('t'));
    assert_eq!(w.says("note.other", get("names", &id)), "unknown-record");
    let said = runtime()
        .block_on(fs_kernel_interfaces::module::ModuleRead::page(
            &w.host,
            &who(Actor::Person),
            {
                let mut q = PageQuery::default();
                q.form = "computed".into();
                q
            },
        ))
        .err()
        .map(|r| r.detail().to_owned());
    assert_eq!(
        said.as_deref(),
        Some("unknown-record"),
        "a page source has no projection"
    );
}

/// A sample or shipped row is nobody's person: it never shows.
#[test]
fn sample_and_shipped_rows_never_show() {
    let w = world(&projection(&["title"], &["note.names"]), &["note.names"]).expect("starts");
    let sample = w.put(&titled("Alpha sample"), &[("shelf.layer", "sample")]);
    let shipped = w.put(&titled("Alpha shipped"), &[("shelf.layer", "shipped")]);
    let own = w.put(&titled("Alpha own"), &[]);
    assert_eq!(
        w.says("note.names", get("names", &sample)),
        "unknown-record"
    );
    assert_eq!(
        w.says("note.names", get("names", &shipped)),
        "unknown-record"
    );
    let found = w.says("note.names", Ask::Find(text("alpha"), None, 10));
    assert_eq!(found, format!("{own}|"), "only the own record");
}

/// A bad shape is no start: an unknown field, kind or word, no words, and a naming field that is not listed (a find by text would be an
/// oracle on it).
#[test]
fn a_bad_shape_is_no_start() {
    let bad = |label: &str, sheet: Value, words: &[&'static str]| {
        let said = world(&sheet, words).err().expect(label);
        assert!(said.contains("host.sheet.projection"), "{label}: {said}");
    };
    bad(
        "field",
        projection(&["nope"], &["note.names"]),
        &["note.names"],
    );
    bad(
        "twice",
        projection(&["title", "title"], &["note.names"]),
        &["note.names"],
    );
    bad("no words", projection(&["title"], &[]), &["note.names"]);
    bad(
        "unknown word",
        projection(&["title"], &["note.ghost"]),
        &["note.names"],
    );
    bad(
        "naming not listed",
        projection(&["servings"], &["note.names"]),
        &["note.names"],
    );
    bad(
        "kind",
        json!({ "projections": { "names": { "words": ["note.names"], "kinds": [{ "kind": "nothing", "fields": ["title"] }] } } }),
        &["note.names"],
    );
}

/// A kind over the scan ceiling is refused even when a trashed row sits among the first rows (the raw count decides; never a short answer).
#[test]
fn a_find_over_the_ceiling_is_refused_even_with_a_trashed_row() {
    let w = world(&projection(&["title"], &["note.names"]), &["note.names"]).expect("starts");
    // the anchor of the world is one more record of the kind: ceiling 5000 = 4999 + the anchor
    w.put_many(&titled("a"), 4999, 1);
    let said = w.says("note.names", Ask::Find(text("a"), None, 10));
    assert_eq!(said, "scan-ceiling");
}

/// With exactly the ceiling (and no more) the find answers.
#[test]
fn a_find_at_the_ceiling_answers() {
    let w = world(&projection(&["title"], &["note.names"]), &["note.names"]).expect("starts");
    w.put_many(&titled("a"), 4998, 0);
    let said = w.says("note.names", Ask::Find(text("a"), None, 1));
    assert!(said.contains("urn:uuid:"), "{said}");
}
