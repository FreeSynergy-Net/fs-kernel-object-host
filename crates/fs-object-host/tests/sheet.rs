//! The host reads the sheet a module ships: the emitted `commands.json` and `forms.json` of the recipe module (a sheet-only module,
//! no Rust of its own). Pattern: Conformance kit - what the loader hands the host must start the host.
#![allow(clippy::result_large_err)]

mod support;

use fs_object_host::{JsonSheet, SheetSource, handlers_of, shipped_words};
use support::*;

const COMMANDS: &str = include_str!("fixtures/modules/recipe/catalog/commands.json");
const FORMS: &str = include_str!("fixtures/modules/recipe/catalog/forms.json");

fn sheet() -> JsonSheet {
    JsonSheet::parse("recipe", COMMANDS, FORMS).unwrap()
}

#[test]
fn the_sheet_names_its_kind_its_words_and_its_forms() {
    let kinds = sheet().kinds().expect("the sheet reads");
    assert_eq!(kinds.len(), 1);
    let recipe = &kinds[0];
    assert_eq!(recipe.key, "recipes");
    assert!(recipe.forms.iter().any(|f| f.starts_with("rows@")));
    let words: Vec<&str> = recipe.kind.words().collect();
    for word in ["create", "update", "delete", "restore", "purge"] {
        assert!(words.contains(&word), "{word} is not joined");
    }
    assert!(
        recipe
            .kind
            .description()
            .find_field("recipeYield")
            .is_some()
    );
}

#[test]
fn the_sheet_names_a_rights_rule() {
    assert!(sheet().rights_name().expect("reads").is_some());
}

#[test]
fn what_the_sheet_gives_starts_the_host() {
    let kinds = sheet().kinds().expect("the sheet reads");
    let owner = person_of(fs_objects::ObjectId::new());
    let handlers = handlers_of(&kinds, &shipped_words(), &rights(&owner)).expect("the host starts");
    assert!(handlers.keys().any(|k| k == "recipes.create"));
}

#[test]
fn a_sheet_that_is_no_json_does_not_start() {
    assert!(JsonSheet::parse("recipe", "not json", "[]").is_err());
}

#[test]
fn a_forms_text_that_does_not_parse_says_why() {
    let why = JsonSheet::parse("recipe", COMMANDS, "{ not json")
        .unwrap()
        .kinds()
        .err()
        .expect("no start");
    assert_eq!(why.says, fs_object_host::reason::FORMS_UNREADABLE);
}

#[test]
fn no_forms_text_is_a_sheet_without_forms() {
    let kinds = JsonSheet::parse("recipe", COMMANDS, "")
        .unwrap()
        .kinds()
        .expect("reads");
    assert_eq!(kinds[0].forms.len(), 0);
}

#[test]
fn a_kind_lists_its_own_forms_when_the_module_ships_no_forms_file() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1.0.0", "cards@2.0.0"]);
    let kinds = JsonSheet::parse("recipe", &root.to_string(), "")
        .unwrap()
        .kinds()
        .expect("the sheet reads");
    assert_eq!(kinds[0].forms, ["rows@1.0.0", "cards@2.0.0"]);
}

#[test]
fn a_form_named_twice_is_listed_once() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    let listed = sheet().kinds().expect("reads")[0].forms[0].clone();
    root["kinds"][0]["forms"] = serde_json::json!([listed]);
    let kinds = JsonSheet::parse("recipe", &root.to_string(), FORMS)
        .unwrap()
        .kinds()
        .expect("reads");
    assert_eq!(kinds[0].forms.iter().filter(|f| **f == listed).count(), 1);
}

#[test]
fn a_kind_without_forms_key_derives_no_entry_and_a_listed_one_derives_its_entry() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    assert_eq!(fs_object_host::derived_forms(&root.to_string()).len(), 0);
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1.0.0"]);
    let entries = fs_object_host::derived_forms(&root.to_string());
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["name"], "rows");
    assert_eq!(entries[0]["version"], "1.0.0");
    assert_eq!(entries[0]["type"], "Recipe");
    assert!(entries[0]["fields"]["recipeYield"].is_string());
}

fn with_fields(extra: serde_json::Value) -> String {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1.0.0"]);
    let fields = root["kinds"][0]["fields"].as_array_mut().expect("fields");
    let mut extra = extra;
    // a field of the typed catalog always has its label (a text name)
    extra["label"] = serde_json::json!("recipe.field.extra");
    fields.push(extra);
    root.to_string()
}

#[test]
fn a_secret_field_by_either_mark_is_in_no_column_and_no_field_of_a_derived_form() {
    for field in [
        serde_json::json!({"name": "pin", "basic": "secret"}),
        serde_json::json!({"name": "pin", "basic": "text", "secret": true}),
    ] {
        let entries = fs_object_host::derived_forms(&with_fields(field));
        assert_eq!(entries.len(), 1);
        assert!(entries[0]["fields"].get("pin").is_none());
        assert!(!entries[0].to_string().contains("pin"));
    }
}

#[test]
fn a_secret_naming_field_never_becomes_the_label() {
    let mut root: serde_json::Value = serde_json::from_str(&with_fields(
        serde_json::json!({"name": "pin", "basic": "secret"}),
    ))
    .expect("parses");
    root["kinds"][0]["names"] = serde_json::json!("pin");
    let entries = fs_object_host::derived_forms(&root.to_string());
    assert_ne!(entries[0]["map"]["label"], "pin");
    assert!(
        entries[0]["fields"]
            .get(entries[0]["map"]["label"].as_str().unwrap())
            .is_some()
    );
}

#[test]
fn a_form_without_an_at_is_no_form() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["plain"]);
    // the typed reader refuses a form that is not `name@x.y.z` at the edge: the sheet does not start
    let refused = JsonSheet::parse("recipe", &root.to_string(), "")
        .err()
        .expect("no start");
    assert!(
        refused.part.contains("catalog-bad-forms-ref"),
        "{refused:?}"
    );
}

#[test]
fn a_derived_form_speaks_the_forms_words_and_leaves_out_what_has_none() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1.0.0"]);
    let fields = root["kinds"][0]["fields"].as_array_mut().expect("fields");
    fields
        .push(serde_json::json!({"name": "due", "basic": "dateTime", "label": "recipe.field.due"}));
    let entries = fs_object_host::derived_forms(&root.to_string());
    assert_eq!(entries[0]["fields"]["due"], "date-time");
}

#[test]
fn the_listed_forms_are_typed_entries_of_the_carrier() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1.0.0"]);
    let entries = JsonSheet::parse("recipe", &root.to_string(), "")
        .unwrap()
        .form_entries()
        .expect("the carrier takes the derived entries");
    assert_eq!(entries.len(), 1);
}

#[test]
fn a_form_version_the_carrier_refuses_is_no_start() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1.0"]);
    let said = JsonSheet::parse("recipe", &root.to_string(), "")
        .err()
        .expect("a two-part version does not start");
    assert!(said.part.contains("catalog-bad-forms-ref"), "{said:?}");
}

#[test]
fn a_sheet_without_a_forms_key_hands_no_entries() {
    let entries = sheet().form_entries().expect("reads");
    assert_eq!(entries.len(), 0);
}
