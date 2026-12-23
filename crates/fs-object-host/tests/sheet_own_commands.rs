//! A word the sheet declares as a command of its OWN (a hybrid module's native with the key of a generic word, e.g. `group.delete`)
//! replaces the generic function: the kind joins no generic word of that key, so a native of that key starts.
//! Pattern: Conformance row over a sheet read as the host reads it (`JsonSheet::kinds`).
#![allow(clippy::result_large_err)]

mod support;

use fs_object_host::{JsonSheet, SheetSource as _};
use serde_json::{Value, json};
use support::sees::world_edited;

fn words_of(sheet: &Value, key: &str) -> Vec<String> {
    JsonSheet::parse("messaging", &sheet.to_string(), "")
        .unwrap()
        .kinds()
        .expect("the sheet reads")
        .into_iter()
        .find(|h| h.key == key)
        .expect("the kind")
        .kind
        .words()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_declared_command_with_a_generic_key_drops_the_generic_word() {
    let mut before = Value::Null;
    let mut after = Value::Null;
    let _ = world_edited("messaging", "own-commands", |sheet| {
        before = sheet.clone();
        sheet["commands"].as_array_mut().expect("commands").push(
            json!({"capability": "conversations.delete", "access": "delete", "activity": "Delete",
                "object": "Conversation", "params": [], "label": "x.delete"}),
        );
        after = sheet.clone();
    });
    let generic = words_of(&before, "conversations");
    assert!(generic.contains(&"delete".to_owned()), "{generic:?}");
    let own = words_of(&after, "conversations");
    assert!(!own.contains(&"delete".to_owned()), "{own:?}");
    assert!(
        own.contains(&"update".to_owned()),
        "the other words stay: {own:?}"
    );
}
