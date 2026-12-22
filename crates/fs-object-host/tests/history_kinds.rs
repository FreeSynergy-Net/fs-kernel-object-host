//! The kinds that extend the base kind `history-entry` (cut `ideas/CUT-history-entry.md`, slice 1): append-only, no shared word, stamped
//! `at` and `by`; and the ONE secret guard that strips what may never enter an entry.
//! Pattern: Conformance rows over a sheet module in memory.
#![allow(clippy::doc_markdown, clippy::too_many_lines)]

mod support;

use fs_kernel_interfaces::object::{CheckedName as _, KindName};
use fs_object_host::SecretArgs;
use fs_record_words::Fields;
use serde_json::{Value, json};
use support::sees::*;

/// The kind `read-marks` made a history entry: no sets (no shared word), stamped `at` and `by` as the sheet says it.
fn entry(sheet: &mut Value, edit: impl FnOnce(&mut Value)) {
    let kinds = sheet["kinds"].as_array_mut().unwrap();
    let marks = kinds
        .iter_mut()
        .find(|k| k["kind"] == "read-marks")
        .unwrap();
    marks["extends"] = json!(["history-entry"]);
    marks["sets"] = json!([]);
    let fields = marks["fields"].as_array_mut().unwrap();
    fields.push(json!({ "basic": "dateTime", "label": "x.at", "name": "at", "read_only": true }));
    fields.push(json!({ "basic": "reference", "label": "x.by", "name": "by", "target": "Person", "read_only": true }));
    edit(marks);
}

fn started(test: &str, edit: impl FnOnce(&mut Value)) -> Result<W, String> {
    world_edited("messaging", test, |sheet| entry(sheet, edit))
}

/// A kind that extends it, joins no word and has its stamped fields starts.
#[test]
fn an_entry_kind_with_no_word_and_stamped_fields_starts() {
    started("hist-ok", |_| {}).expect("starts");
}

/// A kind that extends it and keeps a shared word is no start (the generic write words are closed).
#[test]
fn an_entry_kind_that_keeps_a_shared_word_is_no_start() {
    let said = started("hist-word", |marks| {
        marks["sets"] = json!([{ "set": "records", "version": 1 }]);
    })
    .err()
    .expect("no start");
    assert!(said.contains("host.sheet.history"), "{said}");
}

/// The stamped fields must exist and be `read_only`: a client value for them is not possible.
#[test]
fn the_stamped_fields_must_be_read_only() {
    for (label, name) in [("at", "at"), ("by", "by")] {
        let said = started(&format!("hist-stamp-{label}"), |marks| {
            for f in marks["fields"].as_array_mut().unwrap() {
                if f["name"] == name {
                    f["read_only"] = json!(false);
                }
            }
        })
        .err()
        .expect("no start");
        assert!(said.contains("host.sheet.history"), "{label}: {said}");
    }
}

/// An `extends` list that does not name `history-entry` is the kind hierarchy of the sheet: the kind stays as it was (it keeps its words).
#[test]
fn an_unrelated_extends_changes_nothing() {
    world_edited("messaging", "hist-other", |sheet| {
        sheet["kinds"][0]["extends"] = json!(["CreativeWork"]);
    })
    .expect("starts");
}

/// Both spellings of the base (its word and its object name) mark a history kind: neither escapes the rules.
#[test]
fn both_spellings_of_the_base_mark_a_history_kind() {
    for spelling in ["history-entry", "HistoryEntry"] {
        // started with no word and stamped fields: it starts
        started(&format!("hist-spell-ok-{spelling}"), |marks| {
            marks["extends"] = json!([spelling]);
        })
        .expect("starts");
        // the same spelling on a kind that keeps its words: no start
        let said = started(&format!("hist-spell-bad-{spelling}"), |marks| {
            marks["extends"] = json!([spelling]);
            marks["sets"] = json!([{ "set": "records", "version": 1 }]);
        })
        .err()
        .expect("no start");
        assert!(said.contains("host.sheet.history"), "{spelling}: {said}");
    }
}

/// An extension of an extension is a history kind too: the FIRST sheet starts, the SECOND (a kind that extends the first by its object name
/// and keeps its words) does not.
#[test]
fn an_extension_of_an_extension_obeys_the_same_rules() {
    let extension = |marks: &mut Value| marks["object"] = json!("LogEntry");
    started("hist-chain", extension).expect("the first extension starts");
    let said = world_edited("messaging", "hist-chain-2", |sheet| {
        entry(sheet, extension);
        // the kind `conversations` keeps its words and extends the extension by its object name
        sheet["kinds"][0]["extends"] = json!(["LogEntry"]);
    })
    .err()
    .expect("no start");
    assert!(said.contains("host.sheet.history"), "{said}");
}

/// The shared guard strips a secret field (and a nested path of one) from the values of an entry, whatever the kind says.
#[test]
fn the_one_guard_strips_secret_fields() {
    let w = world("messaging", "hist-guard");
    let guard = SecretArgs::from_kinds(w.parts.hosted());
    let kind = KindName::parse("Message").unwrap();
    let mut fields = Fields::new();
    fields.insert("body".into(), vec!["hello".into()]);
    fields.insert("secretNote".into(), vec!["s3cret".into()]);
    let kept = guard.stripped(&kind, &fields);
    assert_eq!(kept.keys().collect::<Vec<_>>(), vec!["body"]);
}

/// A history kind is READ by the ordinary read paths, under `sees` (the owner sees the entry, another person does not), and no write word
/// of it is offered.
#[test]
fn an_entry_kind_is_read_by_the_ordinary_paths_under_sees() {
    let w = started("hist-read", |marks| {
        marks["sees"] = json!([{ "owner": true }]);
    })
    .expect("starts");
    let id = w.put(&rec(
        "ReadMark",
        &w.alice,
        &[("reader", &[&id_of(&w.alice)])],
    ));
    assert!(
        w.sees(&cx(&w.alice), "read-marks", &id),
        "the owner reads it"
    );
    assert!(
        !w.sees(&cx(&w.bob), "read-marks", &id),
        "sees still decides"
    );
    let handlers = fs_rpc::handled::Parts::handlers(&w.parts);
    for word in ["create", "update", "delete", "restore", "purge"] {
        assert!(
            handlers.get(&format!("read-marks.{word}")).is_none(),
            "no write word {word} is offered"
        );
    }
}

/// A nested path of a secret is stripped, and so is a plain field that carries the secret name of ANOTHER hosted kind (fail closed).
#[test]
fn the_guard_strips_nested_paths_and_the_names_of_other_kinds() {
    let w = world("messaging", "hist-guard-2");
    let guard = SecretArgs::from_kinds(w.parts.hosted());
    let mut fields = Fields::new();
    fields.insert("title".into(), vec!["kept".into()]);
    fields.insert("parts[0].secretNote".into(), vec!["s3cret".into()]);
    fields.insert("secretNote".into(), vec!["also".into()]);
    // `secretNote` is a secret of the kind Message; on the kind Conversation it is stripped too
    let kept = guard.stripped(&KindName::parse("Conversation").unwrap(), &fields);
    assert_eq!(kept.keys().collect::<Vec<_>>(), vec!["title"]);
}
