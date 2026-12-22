//! A PROJECTION: the fixed fields of the records of a kind, read with the host's own authority for a native that computes something
//! from them (a person from its profiles).
//!
//! Pattern: Facade over the store with a declared shape (the sheet's `projections`: name -> kind key -> field list, all data) + start
//! check (fail closed). The shape is the whole audience control of the read: a field not in the list never leaves, a `secret` field cannot
//! be listed, and a name or a kind the sheet does not declare is refused. Who may reach the native that asks is the audience of ITS
//! command (the door enforces it); the projection adds no audience of its own and is not bound to the asker's `sees`. Deviation: none.

use std::collections::BTreeMap;

use fs_types::{BasicType, CheckedName as _};
use serde_json::Value;

use crate::limits::reason;
use crate::start::problem;
use crate::{HostedKind, JsonSheet, StartProblem};

/// One declared shape: the kind (by its key and type name), its naming field and the fields that may leave.
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    pub(crate) type_name: String,
    pub(crate) naming: Option<String>,
    pub(crate) fields: Vec<String>,
}

/// The projections a sheet declares: name -> kind key -> shape. Empty by default (no projection).
#[derive(Clone, Debug, Default)]
pub struct Projections {
    by_name: BTreeMap<String, BTreeMap<String, Shape>>,
}

impl Projections {
    pub(crate) fn shape(&self, name: &str, kind: &str) -> Option<&Shape> {
        self.by_name.get(name)?.get(kind)
    }
}

/// One record as projected: its id and ONLY the declared fields that it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedRow {
    /// The id of the record.
    pub id: String,
    /// The declared fields it holds, with their values.
    pub fields: BTreeMap<String, Vec<String>>,
}

/// One page of a `project_find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedPage {
    /// The rows of this page, in id order.
    pub rows: Vec<ProjectedRow>,
    /// The cursor of the next page (the id of the last row); `None` at the end.
    pub next: Option<String>,
}

/// What a `project_find` matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Match {
    /// The text is part of the NAMING field of the kind (case-insensitive).
    Text(String),
    /// The declared `field` holds `value`.
    Field(String, String),
}

fn bad(name: &str, detail: &str) -> StartProblem {
    problem(reason::SHEET_PROJECTION, name, detail)
}

impl JsonSheet {
    /// The projections of the sheet (`projections` at the top: `{ "<name>": { "kinds": [ { "kind": "<key>", "fields": [..] } ] } }`).
    /// A sheet with none gives none.
    ///
    /// # Errors
    /// `host.sheet.projection`: a shape that is not that, a kind the host does not host, a field the kind does not have, a `secret`
    /// field, a field listed twice.
    pub fn projections(&self, hosted: &[HostedKind]) -> Result<Projections, StartProblem> {
        let root: Value = serde_json::from_str(&self.commands)
            .map_err(|e| problem("host.sheet.json", "", &e.to_string()))?;
        let Some(declared) = root.get("projections") else {
            return Ok(Projections::default());
        };
        let declared = declared
            .as_object()
            .ok_or_else(|| bad("", "`projections` is an object of names"))?;
        let mut by_name = BTreeMap::new();
        for (name, spec) in declared {
            let entries = spec
                .get("kinds")
                .and_then(Value::as_array)
                .filter(|k| !k.is_empty())
                .ok_or_else(|| bad(name, "a projection lists `kinds`"))?;
            let mut shapes = BTreeMap::new();
            for entry in entries {
                let key = entry
                    .get("kind")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad(name, "an entry names a `kind`"))?;
                let kind = hosted
                    .iter()
                    .find(|h| h.key == key)
                    .ok_or_else(|| bad(name, &format!("no kind {key}")))?;
                let listed = entry
                    .get("fields")
                    .and_then(Value::as_array)
                    .filter(|f| !f.is_empty())
                    .ok_or_else(|| bad(name, &format!("{key}: the entry lists `fields`")))?;
                let mut fields: Vec<String> = Vec::new();
                for field in listed {
                    let word = field
                        .as_str()
                        .ok_or_else(|| bad(name, &format!("{key}: a field is a name")))?;
                    let described = kind
                        .kind
                        .description()
                        .find_field(word)
                        .ok_or_else(|| bad(name, &format!("{key}: no field {word}")))?;
                    if described.basic == BasicType::Secret {
                        return Err(bad(name, &format!("{key}.{word}: a secret never leaves")));
                    }
                    if fields.iter().any(|f| f == word) {
                        return Err(bad(name, &format!("{key}.{word}: listed twice")));
                    }
                    fields.push(word.to_owned());
                }
                let shape = Shape {
                    type_name: kind.kind.description().name.clone(),
                    naming: kind.kind.names().map(|n| n.as_str().to_owned()),
                    fields,
                };
                if shapes.insert(key.to_owned(), shape).is_some() {
                    return Err(bad(name, &format!("{key}: listed twice")));
                }
            }
            by_name.insert(name.clone(), shapes);
        }
        Ok(Projections { by_name })
    }
}
