//! The form entries of a sheet module that ships no `forms.json`, derived from the kind sheet.
//!
//! Pattern: Adapter - the sheet (`kinds` with their `forms` key and fields) is read as the entries a `forms.json` would hold, so
//! the starter needs no second table. Deviation: none. A kind lists a form by `name@version`; the entry is a list of its records
//! (`items` = the type word, `label` = the field that names a record, `columns` = the other fields in sheet order).

use fs_kernel_interfaces::module::{FormEntry, RawField, RawFormEntry, RawFormMap};
use fs_kernel_module::{CatalogKind, ModuleCatalog};
use serde_json::{Map, Value, json};

use crate::text::floor::is_secret_field;

/// The entries of every form the kinds of `commands` (the text of `commands.json`) list in their `forms` key.
/// Text that is not the emitted JSON gives none: the kinds of the sheet refuse it first.
#[must_use]
pub fn derived_forms(commands: &str) -> Vec<Value> {
    let Ok(catalog) = ModuleCatalog::parse(commands) else {
        return Vec::new();
    };
    derived_of(&catalog)
}

/// The entries of every form the kinds of the typed catalog list in their `forms` key.
fn derived_of(catalog: &ModuleCatalog) -> Vec<Value> {
    catalog.kinds.iter().flat_map(entries_of).collect()
}

/// The ONE mapping of a sheet basic word to the word of the forms (`fs-forms-bind`); a basic with no forms word has none, so the field
/// is left out of the entry (fields and columns), never guessed.
fn forms_word(basic: &str) -> Option<&'static str> {
    Some(match basic {
        "text" | "line" | "prose" | "multilineText" | "language" | "mediaType" | "key" => "text",
        "email" => "email",
        "phone" => "phone",
        "number" | "integer" | "duration" => "number",
        // a measure keeps its own word: only a `measure` may declare its dimension (the unit's family)
        "measure" => "measure",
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

fn entries_of(kind: &CatalogKind) -> Vec<Value> {
    let Some(object) = kind.object.as_ref().map(ToString::to_string) else {
        return Vec::new();
    };
    let fields: Vec<(String, &'static str)> = kind
        .fields
        .iter()
        // Floor: a secret field (either mark) is never listed in a form (it is shown only to a person at their own connection).
        .filter(|f| !is_secret_field(f))
        .filter_map(|f| Some((f.name.to_string(), forms_word(f.basic.word())?)))
        .collect();
    // The label is a LISTED field: `names` only when it is one (a secret or unknown naming field falls back to the first listed one).
    let label = kind
        .names
        .as_ref()
        .map(ToString::to_string)
        .filter(|n| fields.iter().any(|(name, _)| name == n))
        .or_else(|| fields.first().map(|(name, _)| name.clone()))
        .unwrap_or_default();
    let columns: Vec<&str> = fields
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| *name != label)
        .collect();
    let all: Map<String, Value> = fields
        .iter()
        .map(|(name, word)| (name.clone(), json!(word)))
        .collect();
    // the dimension of a measure field (data of the sheet), by field name
    let dimensions: Map<String, Value> = kind
        .fields
        .iter()
        .filter(|f| !is_secret_field(f))
        .filter_map(|f| Some((f.name.to_string(), json!(f.dimension.as_ref()?.to_string()))))
        .collect();
    kind.forms
        .iter()
        .map(|form| {
            json!({
                "name": form.name.to_string(),
                "version": form.version.to_string(),
                "type": object,
                "map": { "items": object, "label": label, "columns": columns },
                "fields": all,
                "dimensions": dimensions,
            })
        })
        .collect()
}

/// The forms that list the type of `entry`: those of `forms.json` whose `type` is the type name, and the names the kind itself
/// lists in its `forms` key (a sheet module without a `forms.json`).
pub(crate) fn forms_of(forms: &Value, entry: &CatalogKind) -> Vec<String> {
    let object = entry
        .object
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    let own = entry
        .forms
        .iter()
        .map(|form| format!("{}@{}", form.name, form.version));
    let mut listed: Vec<String> = forms
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|f| f.get("type").and_then(Value::as_str) == Some(object.as_str()))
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
        derived_of(&self.catalog)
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
        .filter_map(|(name, word)| {
            let field = RawField::new(name, word.as_str()?);
            Some(
                match entry
                    .get("dimensions")
                    .and_then(|d| d.get(name))
                    .and_then(Value::as_str)
                {
                    Some(dimension) => field.with_dimension(dimension),
                    None => field,
                },
            )
        })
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
