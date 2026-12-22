//! The form entries of a sheet module that ships no `forms.json`, derived from the kind sheet.
//!
//! Pattern: Adapter - the sheet (`kinds` with their `forms` key and fields) is read as the entries a `forms.json` would hold, so
//! the starter needs no second table. Deviation: none. A kind lists a form by `name@version`; the entry is a list of its records
//! (`items` = the type word, `label` = the field that names a record, `columns` = the other fields in sheet order).

use serde_json::{Map, Value, json};

/// The entries of every form the kinds of `commands` (the text of `commands.json`) list in their `forms` key.
/// Text that is not the emitted JSON gives none: the kinds of the sheet refuse it first.
#[must_use]
pub fn derived_forms(commands: &str) -> Vec<Value> {
    let Ok(root) = serde_json::from_str::<Value>(commands) else {
        return Vec::new();
    };
    root.get("kinds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(entries_of)
        .collect()
}

fn entries_of(kind: &Value) -> Vec<Value> {
    let text = |key: &str| kind.get(key).and_then(Value::as_str);
    let Some(object) = text("object") else {
        return Vec::new();
    };
    let fields: Vec<(&str, &str)> = kind
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f.get("name")?.as_str()?, f.get("basic")?.as_str()?)))
        // Floor: a secret field is never listed in a form (it is shown only to a person at their own connection).
        .filter(|(_, basic)| *basic != "secret")
        .collect();
    let label = text("names")
        .or_else(|| fields.first().map(|(name, _)| *name))
        .unwrap_or_default();
    let columns: Vec<&str> = fields
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| *name != label)
        .collect();
    let all: Map<String, Value> = fields
        .iter()
        .map(|(name, basic)| ((*name).to_owned(), json!(basic)))
        .collect();
    kind.get("forms")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|form| form.split_once('@'))
        .map(|(name, version)| {
            json!({
                "name": name,
                "version": version,
                "type": object,
                "map": { "items": object, "label": label, "columns": columns },
                "fields": all,
            })
        })
        .collect()
}
