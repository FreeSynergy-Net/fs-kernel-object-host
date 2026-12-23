//! A PROJECTION: the fixed fields of the records of a kind, read with the host's own authority for a native that computes something
//! from them (a person from its profiles).
//!
//! Pattern: Facade over the store with a declared shape (the sheet's `projections`: name -> kind key -> field list, all data) + start
//! check (fail closed). The shape is the whole audience control of the read: a field not in the list never leaves, a `secret` field cannot
//! be listed, and a name or a kind the sheet does not declare is refused. Who may reach the native that asks is the audience of ITS
//! command (the door enforces it); the projection adds no audience of its own and is not bound to the asker's `sees`. Deviation: none.

use std::collections::{BTreeMap, BTreeSet};

use fs_kernel_types::{BasicType, CheckedName as _};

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

/// One projection: the native words that may read it and its shapes by kind key.
#[derive(Clone, Debug)]
struct Entry {
    words: Vec<String>,
    kinds: BTreeMap<String, Shape>,
}

/// The projections a sheet declares: name -> words and kind key -> shape. Empty by default (no projection).
#[derive(Clone, Debug, Default)]
pub struct Projections {
    by_name: BTreeMap<String, Entry>,
}

impl Projections {
    /// The shape of `kind` under the projection `name`, only for the native word `word` that the sheet lists for it (the unit of
    /// anything else, a computed page included, has no running word and gets none).
    pub(crate) fn shape(&self, name: &str, kind: &str, word: Option<&str>) -> Option<&Shape> {
        let entry = self.by_name.get(name)?;
        let word = word?;
        entry
            .words
            .iter()
            .any(|w| w == word)
            .then(|| entry.kinds.get(kind))?
    }

    /// The first listed word that is not a key in `keys` (a declared native word of the module).
    pub(crate) fn unknown_word<'a>(&'a self, keys: &[&str]) -> Option<&'a str> {
        self.by_name
            .values()
            .flat_map(|e| e.words.iter())
            .map(String::as_str)
            .find(|w| !keys.contains(w))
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
        let Some(declared) = &self.catalog.projections else {
            return Ok(Projections::default());
        };
        let mut by_name = BTreeMap::new();
        for (name, spec) in &declared.0 {
            let name = name.to_string();
            if spec.kinds.is_empty() {
                return Err(bad(&name, "a projection lists `kinds`"));
            }
            if spec.words.is_empty() {
                return Err(bad(
                    &name,
                    "a projection lists the native `words` that read it",
                ));
            }
            let words: Vec<String> = spec.words.iter().map(ToString::to_string).collect();
            let mut shapes = BTreeMap::new();
            for entry in &spec.kinds {
                let key = entry.kind.to_string();
                let kind = hosted
                    .iter()
                    .find(|h| h.key == key)
                    .ok_or_else(|| bad(&name, &format!("no kind {key}")))?;
                if entry.fields.is_empty() {
                    return Err(bad(&name, &format!("{key}: the entry lists `fields`")));
                }
                let mut fields: Vec<String> = Vec::new();
                for field in &entry.fields {
                    let word = field.to_string();
                    let described = kind
                        .kind
                        .description()
                        .find_field(&word)
                        .ok_or_else(|| bad(&name, &format!("{key}: no field {word}")))?;
                    if described.basic == BasicType::Secret {
                        return Err(bad(&name, &format!("{key}.{word}: a secret never leaves")));
                    }
                    if fields.iter().any(|f| *f == word) {
                        return Err(bad(&name, &format!("{key}.{word}: listed twice")));
                    }
                    fields.push(word);
                }
                let naming = kind.kind.names().map(|n| n.as_str().to_owned());
                // a find by text searches the naming field: it must be one of the fields that may leave (else it is an oracle on it)
                if let Some(field) = naming.as_ref().filter(|n| !fields.contains(n)) {
                    return Err(bad(
                        &name,
                        &format!("{key}: the naming field {field} must be listed"),
                    ));
                }
                let shape = Shape {
                    type_name: kind.kind.description().name.clone(),
                    naming,
                    fields,
                };
                if shapes.insert(key.clone(), shape).is_some() {
                    return Err(bad(&name, &format!("{key}: listed twice")));
                }
            }
            by_name.insert(
                name,
                Entry {
                    words,
                    kinds: shapes,
                },
            );
        }
        Ok(Projections { by_name })
    }
}

/// What the sheet says that a unit needs at run time: its projections and the kinds that are history entries (by object name).
#[derive(Clone, Debug, Default)]
pub(crate) struct SheetFacts {
    pub(crate) projections: Projections,
    pub(crate) history: BTreeSet<String>,
}
