//! A witness: the records that make one person see one record of a kind, built from the `sees` words of the SHEET (not from the host's
//! rule objects), so a row checks the host's reading of the grammar against the grammar.
//!
//! Pattern: Builder - for a kind and a person, the first source that can be built gives the record and what it needs (a part, a join
//! record, the target of a `through`). Deviation: `owner` is no witness (the owner row is its own row).

use std::collections::BTreeMap;

use fs_objects::{ObjectId, StoredObject};
use serde_json::Value;

use super::world::World;
use crate::map::record_id;

/// The records of a witness and the id of the one the person sees.
pub(crate) struct Witness {
    /// Whether the record names someone but its owner (an AI then needs to be named itself).
    pub(crate) names: bool,
    pub(crate) objects: Vec<StoredObject>,
    pub(crate) id: String,
}

/// The start of an AI actor id (the stamp of `by_of`).
pub(crate) const AI_PREFIX: &str = "urn:freesynergy:ai:";
const START: &str = "2026-01-01T00:00:00Z";
const LATER: &str = "2026-01-02T00:00:00Z";

fn fresh() -> String {
    format!("urn:uuid:{}", ObjectId::new())
}

/// A value that fits the basic type word `basic` of a field.
fn value_of(field: &Value) -> String {
    match field.get("basic").and_then(Value::as_str).unwrap_or("text") {
        "integer" | "whole" => "1".into(),
        "dateTime" => START.into(),
        "date" => "2026-01-01".into(),
        "language" => "en".into(),
        "link" => "https://example.org/x".into(),
        "email" => "a@example.org".into(),
        "mediaType" => "text/plain".into(),
        "color" => "#336699".into(),
        "timeZone" => "Europe/Berlin".into(),
        "flag" => "false".into(),
        "reference" | "objectId" => fresh(),
        "choice" => field
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(Value::as_str)
            .unwrap_or("x")
            .into(),
        _ => "x".into(),
    }
}

/// Every field of the entry with a fitting value.
pub(crate) fn plain_fields(entry: &Value) -> BTreeMap<String, Vec<String>> {
    entry
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f.get("name")?.as_str()?.to_owned(), vec![value_of(f)])))
        .collect()
}

fn specs(entry: &Value) -> Vec<&Value> {
    match entry.get("sees") {
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one @ Value::Object(_)) => vec![one],
        _ => Vec::new(),
    }
}

fn key_of_object(world: &World, object: &str) -> Option<String> {
    world
        .kinds()
        .iter()
        .find(|k| k.kind.description().name == object)
        .map(|k| k.key.clone())
}

fn target_of(entry: &Value, field: &str) -> Option<String> {
    entry
        .get("fields")?
        .as_array()?
        .iter()
        .find(|f| f.get("name").and_then(Value::as_str) == Some(field))?
        .get("target")?
        .as_str()
        .map(str::to_owned)
}

/// The witness for `who` (a person's canonical id) on a record of the kind `key`; `None` when no source of the kind can be built.
pub(crate) fn of(world: &World, key: &str, who: &str, depth: u8) -> Option<Witness> {
    let entry = world.entry(key)?;
    let object = entry.get("object")?.as_str()?;
    specs(entry)
        .into_iter()
        .find_map(|spec| build(world, entry, object, spec, who, depth))
}

fn build(
    world: &World,
    entry: &Value,
    object: &str,
    spec: &Value,
    who: &str,
    depth: u8,
) -> Option<Witness> {
    let text = |k: &str| spec.get(k).and_then(Value::as_str);
    let mut fields = plain_fields(entry);
    let mut extra = Vec::new();
    let mut shipped = false;
    let mut shipped_through = false;
    let mut id_of_target = None;
    if let Some(path) = text("via") {
        match path.split_once('.') {
            None => {
                fields.insert(path.into(), vec![who.into()]);
            }
            Some((owned, inner)) => {
                let part_object = target_of(entry, owned)?;
                let part_entry = world.entry(&key_of_object(world, &part_object)?)?;
                let mut part = plain_fields(part_entry);
                part.insert(inner.into(), vec![who.into()]);
                let part = world.record(&part_object, &part);
                fields.insert(owned.into(), vec![record_id(part.envelope.id)]);
                extra.push(part);
            }
        }
    } else if let Some(field) = text("group") {
        // an AI is never a member of a group: no witness for it here
        if who.starts_with(AI_PREFIX) {
            return None;
        }
        fields.insert(field.into(), vec![world.group.clone()]);
    } else if let Some(field) = text("through") {
        let next = key_of_object(world, &target_of(entry, field)?)?;
        let sub = of(world, &next, who, depth.checked_sub(1)?)?;
        fields.insert(field.into(), vec![sub.id.clone()]);
        extra.extend(sub.objects);
        shipped_through = !sub.names;
    } else if text("by") == Some("self") {
        fields.insert(text("who")?.into(), vec![who.into()]);
    } else if let Some(join) = text("by") {
        let join_entry = world.entry(join)?;
        let join_object = join_entry.get("object")?.as_str()?;
        let target = match text("on") {
            Some(on) => {
                let id = fresh();
                fields.insert(on.into(), vec![id.clone()]);
                id
            }
            None => String::new(),
        };
        id_of_target = Some((join_object.to_owned(), join_entry, target));
        if let Some(at) = text("at") {
            fields.insert(at.into(), vec![LATER.into()]);
        }
    } else if spec.get("shipped").is_some() {
        shipped = true;
    } else {
        return None;
    }
    let mut record = world.record(object, &fields);
    if shipped {
        record
            .index
            .insert("shelf.layer".into(), vec!["sample".into()]);
    }
    let id = record_id(record.envelope.id);
    if let Some((join_object, join_entry, target)) = id_of_target {
        let target = if target.is_empty() {
            id.clone()
        } else {
            target
        };
        let mut join = plain_fields(join_entry);
        join.insert(text("of")?.into(), vec![target]);
        join.insert(text("who")?.into(), vec![who.into()]);
        if let Some(from) = text("from") {
            join.insert(from.into(), vec![START.into()]);
        }
        if let Some(until) = text("until") {
            join.remove(until);
        }
        extra.push(world.record(&join_object, &join));
    }
    extra.push(record);
    Some(Witness {
        names: !(shipped || shipped_through),
        objects: extra,
        id,
    })
}

/// A fitting sample of a `measure` field of `hosted`: `1` in the first unit of its dimension (a dimensionless field takes the plain
/// `1`); `None` for any other field. The plain sample of [`plain_fields`] cannot know the dimension registry of the kind.
pub(crate) fn measure_sample(hosted: &crate::HostedKind, field: &str) -> Option<String> {
    let described = hosted.kind.description().find_field(field)?;
    if described.basic != fs_kernel_types::BasicType::Measure {
        return None;
    }
    let unit = described
        .dimension
        .as_ref()
        .and_then(|name| {
            let all = fs_kernel_types::Dimensions::standard(&fs_kernel_types::UcumTable).ok()?;
            all.get(name)?
                .units()
                .next()
                .map(|(unit, _)| unit.to_string())
        })
        .unwrap_or_else(|| "ucum:1".to_owned());
    Some(format!("1 {unit}"))
}
