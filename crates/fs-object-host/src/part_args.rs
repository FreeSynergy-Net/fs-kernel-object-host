//! The part list a create or update carries, read from its arguments.
//!
//! Pattern: Parse, don't validate - the arguments of a composed field are `field[N].part-field` (one value per argument, repeat for
//! several), `field[N].id` (the id of a part that is there already) and `field[]` (the list is empty). Anything that is not one of these,
//! or that names the field itself (a part by id), or any argument of a field only the module's native words write, is refused here.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{Refusal, Value, kinds};

use crate::part_plan::Entry;
use crate::parts::PartKinds;

/// The id of a part inside a part list: the one reserved name, a fact of the object standard.
const ID: &str = "id";

/// The arguments of a command, taken apart: what the shared word reads, and the part lists by composed field.
pub(crate) struct Split {
    pub rest: Vec<Value>,
    pub lists: BTreeMap<String, Vec<Entry>>,
}

fn bad(says: &'static str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, says)
}

/// `[N].name` or `[]`: the index and the part field of what follows a composed field's name; `None` for `[]`.
fn position(rest: &str) -> Result<Option<(u32, &str)>, Refusal> {
    let inner = rest.strip_prefix('[').ok_or_else(|| bad("bad-part-path"))?;
    if inner == "]" {
        return Ok(None);
    }
    let (index, name) = inner.split_once("].").ok_or_else(|| bad("bad-part-path"))?;
    let index = index.parse().map_err(|_| bad("bad-part-path"))?;
    if name.is_empty() {
        return Err(bad("bad-part-path"));
    }
    Ok(Some((index, name)))
}

impl Split {
    /// The arguments of a command for a kind of type `kind`, taken apart.
    ///
    /// # Errors
    /// `bad-arguments`: a malformed part path, the composed field named flat (`owned-part-by-id`), a field only natives write
    /// (`read-only-field`), a part's `id` given twice.
    pub(crate) fn of(kinds: &PartKinds, kind: &str, args: &[Value]) -> Result<Self, Refusal> {
        let composed = kinds.of_parent(kind);
        let mut rest = Vec::new();
        let mut indexed: BTreeMap<String, BTreeMap<u32, Vec<(String, String)>>> = BTreeMap::new();
        for arg in args {
            let Some(field) = composed
                .iter()
                .find(|c| arg.path == c.field || arg.path.starts_with(&format!("{}[", c.field)))
            else {
                rest.push(arg.clone());
                continue;
            };
            if field.read_only {
                return Err(bad("read-only-field"));
            }
            if arg.path == field.field {
                return Err(bad("owned-part-by-id"));
            }
            let list = indexed.entry(field.field.clone()).or_default();
            if let Some((index, name)) = position(&arg.path[field.field.len()..])? {
                list.entry(index)
                    .or_default()
                    .push((name.to_owned(), arg.text.clone()));
            }
        }
        let mut lists = BTreeMap::new();
        for (field, parts) in indexed {
            let mut entries = Vec::new();
            for (_, pairs) in parts {
                entries.push(entry_of(pairs)?);
            }
            lists.insert(field, entries);
        }
        Ok(Self { rest, lists })
    }
}

fn entry_of(pairs: Vec<(String, String)>) -> Result<Entry, Refusal> {
    let mut id = None;
    let mut values = BTreeMap::new();
    for (name, text) in pairs {
        if name == ID {
            if id.replace(text).is_some() {
                return Err(bad("two ids for one part"));
            }
        } else {
            values.entry(name).or_insert_with(Vec::new).push(text);
        }
    }
    Ok(Entry { id, values })
}
