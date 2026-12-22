//! The host reads the sheet a module ships: the emitted `commands.json` and `forms.json` of the recipe module (a sheet-only module,
//! no Rust of its own). Pattern: Conformance kit - what the loader hands the host must start the host.
#![allow(clippy::result_large_err)]

mod support;

use fs_object_host::{JsonSheet, SheetSource, handlers_of, shipped_words};
use support::*;

const COMMANDS: &str = include_str!("fixtures/modules/recipe/catalog/commands.json");
const FORMS: &str = include_str!("fixtures/modules/recipe/catalog/forms.json");

fn sheet() -> JsonSheet {
    JsonSheet::new("recipe", COMMANDS, FORMS)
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
    assert!(JsonSheet::new("recipe", "not json", "[]").kinds().is_err());
}

#[test]
fn a_forms_text_that_does_not_parse_says_why() {
    let why = JsonSheet::new("recipe", COMMANDS, "{ not json")
        .kinds()
        .err()
        .expect("no start");
    assert_eq!(why.says, fs_object_host::reason::FORMS_UNREADABLE);
}

#[test]
fn no_forms_text_is_a_sheet_without_forms() {
    let kinds = JsonSheet::new("recipe", COMMANDS, "")
        .kinds()
        .expect("reads");
    assert_eq!(kinds[0].forms.len(), 0);
}

#[test]
fn a_kind_lists_its_own_forms_when_the_module_ships_no_forms_file() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    root["kinds"][0]["forms"] = serde_json::json!(["rows@1", "cards@2"]);
    let kinds = JsonSheet::new("recipe", &root.to_string(), "")
        .kinds()
        .expect("the sheet reads");
    assert_eq!(kinds[0].forms, ["rows@1", "cards@2"]);
}

#[test]
fn a_form_named_twice_is_listed_once() {
    let mut root: serde_json::Value = serde_json::from_str(COMMANDS).expect("fixture parses");
    let listed = sheet().kinds().expect("reads")[0].forms[0].clone();
    root["kinds"][0]["forms"] = serde_json::json!([listed]);
    let kinds = JsonSheet::new("recipe", &root.to_string(), FORMS)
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
