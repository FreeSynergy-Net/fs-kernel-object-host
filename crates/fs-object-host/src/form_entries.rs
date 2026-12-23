//! The form entries of a sheet module that ships no `forms.json`, derived from the kind sheet.
//!
//! Pattern: Adapter - the sheet (`kinds` with their `forms` key and fields) is read as the entries a `forms.json` would hold, so
//! the starter needs no second table. Deviation: none. A kind lists a form by `name@version`; the entry is a list of its records
//! (`items` = the type word, `label` = the field that names a record, `columns` = the other fields in sheet order).

use fs_kernel_interfaces::module::{FormEntry, RawFormEntry, RawFormMap};
use serde_json::{Map, Value, json};

use crate::text::floor::is_secret_field;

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

/// The ONE mapping of a sheet basic word to the word of the forms (`fs-forms-bind`); a basic with no forms word has none, so the field
/// is left out of the entry (fields and columns), never guessed.
fn forms_word(basic: &str) -> Option<&'static str> {
    Some(match basic {
        "text" | "line" | "prose" | "multilineText" | "language" | "mediaType" | "key" => "text",
        "email" => "email",
        "phone" => "phone",
        "number" | "integer" | "measure" | "duration" => "number",
        "bool" => "bool",
        "date" => "date",
        "date-time" | "dateTime" => "date-time",
        "choice" => "choice",
        "reference" | "objectId" => "reference",
        "keywords" => "keywords",
        "link" => "link",
        "image" => "image",
        _ => return None,
    })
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
        // Floor: a secret field (either mark) is never listed in a form (it is shown only to a person at their own connection).
        .filter(|f| !is_secret_field(f))
        .filter_map(|f| {
            Some((
                f.get("name")?.as_str()?,
                forms_word(f.get("basic")?.as_str()?)?,
            ))
        })
        .collect();
    // The label is a LISTED field: `names` only when it is one (a secret or unknown naming field falls back to the first listed one).
    let label = text("names")
        .filter(|n| fields.iter().any(|(name, _)| name == n))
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

/// The forms that list the type of `entry`: those of `forms.json` whose `type` is the type name, and the names the kind itself
/// lists in its `forms` key (a sheet module without a `forms.json`).
pub(crate) fn forms_of(forms: &Value, entry: &Value) -> Vec<String> {
    let object = entry
        .get("object")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let own = entry
        .get("forms")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        // A form is `name@version`; a name without the `@` is no form (the derived entries skip it too).
        .filter(|n| n.contains('@'))
        .map(String::from);
    let mut listed: Vec<String> = forms
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|f| f.get("type").and_then(Value::as_str) == Some(object))
                .filter_map(|f| {
                    let name = f.get("name").and_then(Value::as_str)?;
                    let version = f.get("version").and_then(Value::as_str)?;
                    Some(format!("{name}@{version}"))
                })
                .collect()
        })
        .unwrap_or_default();
    for name in own {
        if !listed.contains(&name) {
            listed.push(name);
        }
    }
    listed
}

impl crate::JsonSheet {
    /// The typed entries of the forms the kinds list (what [`derived_forms`] gives, checked once at this edge).
    ///
    /// # Errors
    /// [`StartProblem`] `host.sheet.form-entry`: an entry the carrier refuses (a version that is not `x.y.z`, a bad name); the host does
    /// not start on it, so no window is drawn from a half-true entry.
    pub fn form_entries(&self) -> Result<Vec<FormEntry>, crate::StartProblem> {
        derived_forms(&self.commands)
            .iter()
            .map(|entry| {
                FormEntry::parse(&raw_of(entry)).map_err(|why| {
                    crate::start::problem("host.sheet.form-entry", why.code, &why.about)
                })
            })
            .collect()
    }
}

fn raw_of(entry: &Value) -> RawFormEntry {
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let fields = entry
        .get("fields")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, word)| Some((name.clone(), word.as_str()?.to_owned())))
        .collect();
    let map = entry.get("map").map(|map| RawFormMap {
        items: map
            .get("items")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        label: map
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        columns: map
            .get("columns")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect(),
    });
    RawFormEntry {
        name: text("name"),
        version: text("version"),
        type_word: text("type"),
        fields,
        map,
    }
}
