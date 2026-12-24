//! The part list a create or update carries, read from its arguments.
//!
//! Pattern: Parse, don't validate - the arguments of a composed field are `field[N].part-field` (one value per argument, repeat for
//! several), `field[N].id` (the id of a part that is there already) and `field[]` (the list is empty). Anything that is not one of these,
//! or that names the field itself (a part by id), or any argument of a field only the module's native words write, is refused here.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{Refusal, Value, kinds};

use crate::part_plan::Entry;
use crate::parts::{Composed, PartKinds};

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
    /// (`read-only-field`), a part's `id` given twice, a part nested deeper than [`PartKinds::max_depth`] (`part-too-deep`; refused
    /// WHILE the path is read, so no deep input ever builds a deep value).
    pub(crate) fn of(kinds: &PartKinds, kind: &str, args: &[Value]) -> Result<Self, Refusal> {
        let composed = kinds.of_parent(kind);
        let mut rest = Vec::new();
        let mut pairs: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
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
            // `field[N].x` -> the pair (`[N].x`, text) kept under the field; read below, level by level
            pairs
                .entry(field.field.clone())
                .or_default()
                .push((arg.path[field.field.len()..].to_owned(), arg.text.clone()));
        }
        let mut lists = BTreeMap::new();
        for (field, rest_pairs) in pairs {
            let Some(c) = composed.iter().find(|c| c.field == field) else {
                continue;
            };
            lists.insert(field, entries_of(kinds, c, rest_pairs, 1)?);
        }
        Ok(Self { rest, lists })
    }
}

/// The entries of one part list from the `[N].name` paths of its arguments; `depth` is the depth of THESE parts (top level is 1).
fn entries_of(
    kinds: &PartKinds,
    composed: &Composed,
    pairs: Vec<(String, String)>,
    depth: usize,
) -> Result<Vec<Entry>, Refusal> {
    if depth > kinds.max_depth() {
        return Err(bad("part-too-deep"));
    }
    let mut indexed: BTreeMap<u32, Vec<(String, String)>> = BTreeMap::new();
    for (path, text) in pairs {
        if let Some((index, name)) = position(&path)? {
            indexed
                .entry(index)
                .or_default()
                .push((name.to_owned(), text));
        }
    }
    let mut entries = Vec::new();
    for (_, one) in indexed {
        entries.push(entry_of(kinds, composed, one, depth)?);
    }
    Ok(entries)
}

fn entry_of(
    kinds: &PartKinds,
    composed: &Composed,
    pairs: Vec<(String, String)>,
    depth: usize,
) -> Result<Entry, Refusal> {
    let nested = kinds.of_parent(&composed.part.description().name);
    let mut id = None;
    let mut values = BTreeMap::new();
    let mut below: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (name, text) in pairs {
        if name == ID {
            if id.replace(text).is_some() {
                return Err(bad("two ids for one part"));
            }
        } else if let Some(child) = nested
            .iter()
            .find(|c| name == c.field || name.starts_with(&format!("{}[", c.field)))
        {
            if child.read_only {
                return Err(bad("read-only-field"));
            }
            if name == child.field {
                return Err(bad("owned-part-by-id"));
            }
            below
                .entry(child.field.clone())
                .or_default()
                .push((name[child.field.len()..].to_owned(), text));
        } else {
            values.entry(name).or_insert_with(Vec::new).push(text);
        }
    }
    let mut children = BTreeMap::new();
    for (field, rest) in below {
        let Some(child) = nested.iter().find(|c| c.field == field) else {
            continue;
        };
        children.insert(field, entries_of(kinds, child, rest, depth + 1)?);
    }
    Ok(Entry {
        id,
        values,
        children,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fs_kernel_interfaces::module::Value;
    use fs_kernel_types::{BasicType, FieldDescription, TypeDescription};
    use fs_record_words::ResolvedKind;

    use super::Split;
    use crate::parts::{Composed, PartKinds};

    fn kinds(max_depth: usize) -> PartKinds {
        let shape = Arc::new(ResolvedKind::new(
            TypeDescription::new("Shape", "shapes", "as2:Object", "Shape")
                .field(FieldDescription::new("name", BasicType::Text).required()),
        ));
        let make = |field: &str| Composed {
            field: field.into(),
            part: Arc::clone(&shape),
            multiple: true,
            required: false,
            read_only: false,
            max: 100,
        };
        PartKinds::none()
            .with_parent("Drawing", make("shapes"))
            .with_parent("Shape", make("children"))
            .with_depth_for_tests(max_depth)
    }

    fn arg(path: &str, text: &str) -> Value {
        Value::new(path, text)
    }

    #[test]
    fn a_part_of_a_part_is_read_from_a_nested_path() {
        let split = Split::of(
            &kinds(3),
            "Drawing",
            &[
                arg("shapes[0].name", "group"),
                arg("shapes[0].children[0].name", "a"),
                arg("shapes[0].children[1].name", "b"),
            ],
        )
        .unwrap();
        let top = &split.lists["shapes"];
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].children["children"].len(), 2);
    }

    #[test]
    fn an_empty_nested_list_is_kept_as_an_empty_list() {
        let split = Split::of(
            &kinds(3),
            "Drawing",
            &[
                arg("shapes[0].name", "group"),
                arg("shapes[0].children[]", ""),
            ],
        )
        .unwrap();
        assert!(split.lists["shapes"][0].children["children"].is_empty());
    }

    #[test]
    fn a_path_nested_ten_thousand_deep_is_refused_without_a_deep_value() {
        let mut path = String::from("shapes[0]");
        for _ in 0..10_000 {
            path.push_str(".children[0]");
        }
        path.push_str(".name");
        let refused = Split::of(&kinds(4), "Drawing", &[arg(&path, "x")]);
        assert!(
            refused.is_err(),
            "depth bound applies while the path is read"
        );
    }

    #[test]
    fn the_nested_composed_field_named_flat_is_refused() {
        let refused = Split::of(
            &kinds(3),
            "Drawing",
            &[arg("shapes[0].name", "g"), arg("shapes[0].children", "id")],
        );
        assert!(refused.is_err());
    }
}
