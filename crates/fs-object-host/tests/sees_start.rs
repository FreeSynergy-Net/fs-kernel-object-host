//! The start check of `sees` and `ai_access`: a rule that names what is not there, or a ceiling that is no word, is no start.
//! Pattern: Conformance rows over edited sheets (each one fault), the reason words `host.sheet.sees` and `host.sheet.ai-access`.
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

use serde_json::{Value, json};
use support::sees::world_edited;

fn refused(module: &str, test: &str, edit: impl FnOnce(&mut Value)) -> String {
    world_edited(module, test, edit).err().expect("no start")
}

fn kind<'a>(sheet: &'a mut Value, key: &str) -> &'a mut Value {
    sheet["kinds"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|k| k["kind"] == key)
        .unwrap()
}

#[test]
fn a_rule_that_names_what_is_not_there_is_no_start() {
    let cases = [
        ("unknown field", json!([{"via": "nope"}])),
        ("not a reference", json!([{"via": "title"}])),
        ("unknown source word", json!([{"viaa": "assignee"}])),
        ("unknown key", json!([{"via": "assignee", "extra": "x"}])),
        ("two words", json!([{"via": "assignee", "group": "team"}])),
        ("not a part", json!([{"via": "title.player"}])),
        ("two levels", json!([{"via": "assignee.a.b"}])),
        ("through to nothing", json!([{"through": "assignee"}])),
        ("self without who", json!([{"by": "self"}])),
        (
            "unknown join kind",
            json!([{"by": "nothing", "of": "a", "who": "b"}]),
        ),
        (
            "a window without at",
            json!([{"by": "comments", "of": "task", "who": "task", "from": "x"}]),
        ),
        ("a bool is no list", json!(true)),
    ];
    for (name, rule) in cases {
        let why = refused("tasks", name, |s| kind(s, "tasks")["sees"] = rule.clone());
        // some faults the typed catalog refuses at the edge (`host.sheet.json`, its code and path), the rest the host refuses against the kinds
        assert!(
            why.contains("host.sheet.sees") || why.contains("host.sheet.json"),
            "{name}: {why}"
        );
    }
}

#[test]
fn an_ai_access_that_is_no_word_is_no_start() {
    for (name, value) in [
        ("bool", json!(true)),
        ("case", json!("Read")),
        ("word", json!("maybe")),
        ("null", Value::Null),
    ] {
        let why = refused("tasks", name, |s| {
            kind(s, "tasks")["ai_access"] = value.clone()
        });
        // an unknown word is refused by the typed catalog at the edge: the catalog's code, at the field `ai_access`
        assert!(
            why.contains("host.sheet.json") && why.contains("ai_access"),
            "{name}: {why}"
        );
    }
    // a kind that says nothing is `no` (the default of the type): it starts, and an AI sees none of it (see the next row)
}

/// A sheet without `ai_access` anywhere reads as `no` and still starts (fail closed; the default of the type, one place).
#[test]
fn an_old_format_sheet_reads_as_no_and_starts() {
    let w = world_edited("tasks", "old", |s| {
        for k in s["kinds"].as_array_mut().unwrap() {
            k.as_object_mut().unwrap().remove("ai_access");
        }
    })
    .expect("starts");
    let t = w.put(&support::sees::rec("Task", &w.alice, &[("title", &["t"])]));
    assert!(!w.ids(&support::sees::ai(&w.alice), "tasks").contains(&t));
    assert!(
        w.page(&support::sees::ai(&w.alice), "tasks").is_err(),
        "no is no"
    );
}

#[test]
fn a_chain_of_rules_may_not_circle_and_a_part_field_must_be_a_reference() {
    let why = refused("games", "partfield", |s| {
        kind(s, "matches")["sees"] = json!([{"via": "seats.title"}])
    });
    assert!(why.contains("host.sheet.sees"), "{why}");
    let why = refused("games", "partkind", |s| {
        kind(s, "matches")["sees"] = json!([{"via": "title.player"}])
    });
    assert!(why.contains("host.sheet.sees"), "{why}");
}
