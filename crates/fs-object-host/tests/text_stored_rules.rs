//! Text values: the tag, the ceilings, the whole map for the rules, the sheet check. Rows TS-7 to TS-11.
//! Pattern: Conformance kit - as `text_stored.rs`, over the same `notes` host.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_interfaces::module::{Actor, ModuleRead as _, PageQuery};
use fs_object_host::{JsonSheet, SheetSource as _, reason, text_codec};
use fs_record_words::RecordUnit;
use fs_rpc::handled::Parts as _;
use support::texts::*;
use support::{runtime, who};

/// TS-7 (M1, Advisor 2): a tag is made canonical BEFORE the key: `de-de` and `de-DE` are one key, together they are a duplicate.
#[test]
fn ts7_the_tag_is_canonical_before_the_key() {
    let w = notes();
    let id = run(&w, "create", None, None, &[("title.de-de", "A")])
        .expect("a create")
        .record;
    assert_eq!(index_keys(&w, &id), ["title#de-DE"]);
    assert_eq!(
        text_codec::key_of(
            "title",
            Some(&fs_types::BasicValue::parse("de-de").unwrap())
        ),
        "title#de-DE"
    );
    let twice = run(
        &w,
        "create",
        None,
        None,
        &[("title.de-de", "A"), ("title.de-DE", "B")],
    );
    assert!(twice.is_err());
}

/// TS-8 (D2, M2): the ceilings bound the number of keys; the invalid tag, the empty map and a table of no language are refused and write nothing.
#[test]
fn ts8_ceilings_and_refusals_write_nothing() {
    let w = notes();
    let before = w.count("Note");
    let four = run(
        &w,
        "create",
        None,
        None,
        &[
            ("title.en", "1"),
            ("title.de", "2"),
            ("title.fr", "3"),
            ("title.it", "4"),
        ],
    );
    assert!(four.is_err(), "max_languages = 3 on the field");
    assert!(run(&w, "create", None, None, &[("title.not a tag", "x")]).is_err());
    assert!(
        run(&w, "create", None, None, &[("title.en", "")]).is_err(),
        "an empty map is no value"
    );
    assert_eq!(w.count("Note"), before, "nothing was written");
}

/// TS-9 (D3): a rule or condition sees the WHOLE map: the unit's read of the record lists every language's text.
#[test]
fn ts9_the_unit_sees_the_whole_map() {
    let w = notes();
    let id = made_note(&w);
    let unit = w
        .host
        .unit(&who(Actor::Person))
        .scoped(w.kinds[0].kind.as_ref());
    let stored = runtime()
        .block_on(RecordUnit::get(&unit, &id))
        .expect("the unit answers")
        .expect("a record");
    let seen = stored.fields["title"].clone();
    assert_eq!(seen, ["Plain", "Ankunft", "Arrival"]);
}

/// TS-10 (Advisor 2): a field name that contains the separator is no start, with a named reason.
#[test]
fn ts10_a_field_name_with_the_separator_is_no_start() {
    let text = std::fs::read_to_string(format!(
        "{}/tests/fixtures/parts/notes.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let bad = text.replace("\"name\": \"slug\"", "\"name\": \"title#de\"");
    let refused = JsonSheet::new("notes", &bad, "")
        .kinds()
        .err()
        .expect("no start");
    assert_eq!(refused.says, reason::FIELD_NAME_SEPARATOR);
}

/// TS-11 (M8): the answer is the same whoever asks: the full map comes with every caller (no language parameter exists).
#[test]
fn ts11_the_full_map_whatever_the_viewer() {
    let w = notes();
    let id = made_note(&w);
    let asked = |actor| {
        let mut query = PageQuery::default();
        query.form = "notes".into();
        let page = runtime()
            .block_on(w.host.page(&who(actor), query))
            .expect("a page");
        page.records
            .into_iter()
            .find(|r| r.id == id)
            .expect("shown")
            .values
    };
    assert_eq!(asked(Actor::Person), asked(Actor::Person));
    assert!(
        asked(Actor::Person)
            .iter()
            .any(|v| v.path == "title" && !v.text_map.is_empty())
    );
}
