//! `samples.toml` as a list of sample records.
//!
//! Pattern: Parse, don't validate - the TOML text becomes records whose values are texts by field name, or nothing. The shape (the
//! import format, TOML): optional `source = "<module>.sample"`, optional `people = ["ann"]` (the sample people; a kind cannot be called `people`), then one table array per kind, named by the KIND KEY of the sheet
//! (`[[recipe]]`); each record has an `id` (its stable name in the set, never a field) and fields. A value is a text, a number, a
//! boolean or a date (one text each), a list of them (several values), a list of tables (the parts of an owned field, each part
//! its fields) or `{ file = "<name>" }` (a file of `samples/`, the bytes of a blob field). Anything else is refused.
//! Deviation: none.

use fs_record_words::Fields;
use toml::{Table, Value};

use crate::StartProblem;
use crate::limits::reason;
use crate::start::problem;

/// One sample record: its kind key, its name in the set, its fields, the parts of its owned fields and the files it names.
pub(crate) struct SampleRecord {
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) fields: Fields,
    pub(crate) parts: Vec<(String, Fields)>,
    pub(crate) files: Vec<(String, String)>,
    /// A table `{ en = "..", de = ".." }` on a field: only a text field (`line` / `prose`) takes one; the start decides which.
    pub(crate) tables: Vec<(String, Table)>,
}

/// The records of one `samples.toml`, in file order per kind.
pub(crate) struct SampleSet {
    pub(crate) source: Option<String>,
    /// The sample people of the set (`people = ["ann"]`): the only persons a sample record may name.
    pub(crate) people: Vec<String>,
    pub(crate) records: Vec<SampleRecord>,
}

fn shape(kind: &str, detail: &str) -> StartProblem {
    problem(reason::SAMPLE_SHAPE, kind, detail)
}

fn value_shape(kind: &str, name: &str, field: &str) -> StartProblem {
    problem(reason::SAMPLE_VALUE, kind, &format!("{name}.{field}"))
}

/// One scalar as the text a field takes; `None`: it is not a scalar.
fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Integer(n) => Some(n.to_string()),
        Value::Float(n) => Some(n.to_string()),
        Value::Boolean(b) => Some(b.to_string()),
        Value::Datetime(d) => Some(d.to_string()),
        Value::Array(_) | Value::Table(_) => None,
    }
}

/// The texts of a field of a part (a scalar or a list of scalars).
fn texts_of(value: &Value) -> Option<Vec<String>> {
    match value {
        Value::Array(all) => all.iter().map(text_of).collect(),
        one => text_of(one).map(|text| vec![text]),
    }
}

impl SampleSet {
    /// The set of the text of a `samples.toml`.
    ///
    /// # Errors
    /// [`StartProblem`]: not TOML, a table that is no list of records, a record with no `id` or a name used twice, a value of no shape.
    pub(crate) fn parse(text: &str) -> Result<Self, StartProblem> {
        let root: Table = text
            .parse()
            .map_err(|e: toml::de::Error| shape("", e.message()))?;
        let mut set = Self {
            source: None,
            people: Vec::new(),
            records: Vec::new(),
        };
        for (key, value) in root {
            if key == "source" {
                let Value::String(source) = value else {
                    return Err(shape("", "source"));
                };
                set.source = Some(source);
                continue;
            }
            if key == "people" {
                let Some(names) = texts_of(&value) else {
                    return Err(shape("", "people"));
                };
                set.people = names;
                continue;
            }
            let Value::Array(entries) = value else {
                return Err(shape(&key, "not a list of records"));
            };
            for entry in entries {
                let Value::Table(table) = entry else {
                    return Err(shape(&key, "not a record"));
                };
                let record = Self::record(&key, table)?;
                if set
                    .records
                    .iter()
                    .any(|r| r.kind == key && r.name == record.name)
                {
                    return Err(problem(reason::SAMPLE_NAME, &key, &record.name));
                }
                set.records.push(record);
            }
        }
        Ok(set)
    }

    fn record(kind: &str, table: Table) -> Result<SampleRecord, StartProblem> {
        let name = match table.get("id") {
            Some(Value::String(name)) if !name.is_empty() => name.clone(),
            _ => return Err(problem(reason::SAMPLE_NAME, kind, "no id")),
        };
        let mut record = SampleRecord {
            kind: kind.into(),
            name: name.clone(),
            fields: Fields::new(),
            parts: Vec::new(),
            files: Vec::new(),
            tables: Vec::new(),
        };
        for (field, value) in table {
            if field == "id" {
                continue;
            }
            let bad = || value_shape(kind, &name, &field);
            match &value {
                Value::Table(one) => match (one.len(), one.get("file")) {
                    (1, Some(Value::String(file))) => {
                        record.files.push((field.clone(), file.clone()));
                    }
                    _ if !one.is_empty() => record.tables.push((field.clone(), one.clone())),
                    _ => return Err(bad()),
                },
                Value::Array(all) if !all.is_empty() && all.iter().all(Value::is_table) => {
                    for part in all {
                        record.parts.push((field.clone(), Self::part(part, &bad)?));
                    }
                }
                other => {
                    record
                        .fields
                        .insert(field.clone(), texts_of(other).ok_or_else(bad)?);
                }
            }
        }
        Ok(record)
    }

    fn part(value: &Value, bad: &dyn Fn() -> StartProblem) -> Result<Fields, StartProblem> {
        let Value::Table(table) = value else {
            return Err(bad());
        };
        table
            .iter()
            .map(|(name, value)| Ok((name.clone(), texts_of(value).ok_or_else(bad)?)))
            .collect()
    }
}
