//! The `sees` rules of a sheet, read from the kind entries of `commands.json` and checked at start.
//!
//! Pattern: Factory Method (a JSON source word -> its [`SeesSource`] object) + start check (fail closed). The words are the closed grammar of
//! the sheet (a standard, one place); every field a rule names must exist with a fitting type, a time of a window must be a HOST-STAMPED
//! (`read_only`) timestamp (T-1), a `through` chain must have no cycle in the kinds (S3). Any fault is no start `host.sheet.sees`.
//! Deviation: none.

use std::collections::{BTreeMap, BTreeSet};

use fs_kernel_types::{BasicType, FieldDescription};
use serde_json::{Map, Value};

use super::source::SeesSource;
use super::sources::{Published, SelfOnly, Shipped};
use super::stay::{Stay, Window};
use super::{People, Through};
use crate::limits::reason;
use crate::start::problem;
use crate::{HostedKind, PartKinds, StartProblem};

/// What one source spec made: the source (the owner makes none) and the kind type a `through` leads to.
type Made = (Option<Box<dyn SeesSource>>, Option<String>);

/// The rules by type name.
pub(crate) type Rules = BTreeMap<String, Vec<Box<dyn SeesSource>>>;

struct Ctx<'a> {
    own: &'a HostedKind,
    kinds: &'a [HostedKind],
    parts: &'a PartKinds,
}

fn bad(kind: &HostedKind, detail: &str) -> StartProblem {
    problem(reason::SHEET_SEES, &kind.key, detail)
}

impl Ctx<'_> {
    fn fault(&self, detail: &str) -> StartProblem {
        bad(self.own, detail)
    }

    /// The field `name` of `kind`, of the basic type `basic`; `host_stamped` also needs it read-only.
    fn typed<'k>(
        &self,
        kind: &'k HostedKind,
        name: &str,
        basic: BasicType,
        host_stamped: bool,
    ) -> Result<&'k FieldDescription, StartProblem> {
        let field = kind
            .kind
            .description()
            .find_field(name)
            .ok_or_else(|| self.fault(&format!("{}: no field {name}", kind.key)))?;
        if field.basic != basic {
            return Err(self.fault(&format!("{}.{name}: wrong type", kind.key)));
        }
        if host_stamped && !field.read_only {
            return Err(self.fault(&format!(
                "{}.{name}: not host-stamped (read_only)",
                kind.key
            )));
        }
        Ok(field)
    }

    fn reference(&self, name: &str) -> Result<&FieldDescription, StartProblem> {
        self.typed(self.own, name, BasicType::Reference, false)
    }

    fn kind_named(&self, key: &str) -> Result<&HostedKind, StartProblem> {
        self.kinds
            .iter()
            .find(|k| k.key == key)
            .ok_or_else(|| self.fault(&format!("no kind {key}")))
    }

    /// `via` / `group`: a reference field, or `<owned field>.<part field>` (one hop into an owned part, W-1).
    fn people(&self, path: &str, direct: bool) -> Result<Box<dyn SeesSource>, StartProblem> {
        match path.split_once('.') {
            None => self.reference(path).map(|_| ()),
            Some((owned, inner)) if !inner.contains('.') => {
                let name = &self.own.kind.description().name;
                let composed = self
                    .parts
                    .of_parent(name)
                    .iter()
                    .find(|c| c.field == owned)
                    .ok_or_else(|| self.fault(&format!("{owned}: not an owned part field")))?;
                composed
                    .part
                    .description()
                    .find_field(inner)
                    .filter(|f| f.basic == BasicType::Reference)
                    .map(|_| ())
                    .ok_or_else(|| self.fault(&format!("{path}: part field is no reference")))
            }
            Some(_) => Err(self.fault(&format!("{path}: only one level into a part"))),
        }?;
        Ok(Box::new(if direct {
            People::via(path)
        } else {
            People::group(path)
        }))
    }

    fn stay(
        &self,
        join: &str,
        spec: &Map<String, Value>,
    ) -> Result<Box<dyn SeesSource>, StartProblem> {
        let joined = self.kind_named(join)?;
        let word = |key: &str| spec.get(key).and_then(Value::as_str).map(str::to_owned);
        let need = |key: &str| word(key).ok_or_else(|| self.fault(&format!("stay needs `{key}`")));
        let (of, who) = (need("of")?, need("who")?);
        self.typed(joined, &of, BasicType::Reference, false)?;
        self.typed(joined, &who, BasicType::Reference, false)?;
        let on = word("on");
        if let Some(on) = &on {
            self.reference(on)?;
        }
        let window = match word("at") {
            Some(at) => {
                self.typed(self.own, &at, BasicType::DateTime, true)?;
                let from = need("from")?;
                self.typed(joined, &from, BasicType::DateTime, true)?;
                let until = word("until");
                if let Some(until) = &until {
                    self.typed(joined, until, BasicType::DateTime, true)?;
                }
                let unless = word("unless");
                if let Some(unless) = &unless {
                    self.typed(joined, unless, BasicType::Flag, false)?;
                }
                Some(Window {
                    at,
                    from,
                    until,
                    unless,
                })
            }
            None if ["from", "until", "unless"]
                .iter()
                .any(|k| spec.contains_key(*k)) =>
            {
                return Err(self.fault("a window needs `at`"));
            }
            None => None,
        };
        Ok(Box::new(Stay {
            join: joined.kind.description().name.clone(),
            of,
            who,
            on,
            window,
        }))
    }

    /// The source a spec names, with the kind type a `through` field leads to (for the cycle check).
    fn source(&self, spec: &Value) -> Result<Made, StartProblem> {
        let map = spec
            .as_object()
            .ok_or_else(|| self.fault("a source is an object"))?;
        let only = |keys: &[&str]| -> Result<(), StartProblem> {
            match map.keys().find(|k| !keys.contains(&k.as_str())) {
                Some(extra) => Err(self.fault(&format!("unknown key {extra}"))),
                None => Ok(()),
            }
        };
        let text = |key: &str| map.get(key).and_then(Value::as_str);
        let flag = |key: &str| map.get(key) == Some(&Value::Bool(true));
        let named = [
            "owner",
            "via",
            "through",
            "group",
            "by",
            "shipped",
            "published",
        ]
        .into_iter()
        .filter(|k| map.contains_key(*k))
        .collect::<Vec<_>>();
        let [word] = named.as_slice() else {
            return Err(self.fault(
                "a source names exactly one of owner, via, through, group, by, shipped, published",
            ));
        };
        match *word {
            "owner" if flag("owner") => only(&["owner"]).map(|()| (None, None)),
            "shipped" if flag("shipped") => {
                only(&["shipped"]).map(|()| (Some(Box::new(Shipped) as Box<dyn SeesSource>), None))
            }
            "published" if flag("published") => only(&["published"])
                .map(|()| (Some(Box::new(Published) as Box<dyn SeesSource>), None)),
            "via" | "group" => {
                only(&[word])?;
                let path = text(word).ok_or_else(|| self.fault("a field name"))?;
                self.people(path, *word == "via").map(|s| (Some(s), None))
            }
            "through" => {
                only(&["through"])?;
                let field = text("through").ok_or_else(|| self.fault("a field name"))?;
                let target = self.reference(field)?.target.clone();
                if !self
                    .kinds
                    .iter()
                    .any(|k| k.kind.description().name == target)
                {
                    return Err(self.fault(&format!("{field}: the target names no hosted kind")));
                }
                Ok((Some(Box::new(Through::of(field))), Some(target)))
            }
            "by" => match text("by") {
                Some("self") => {
                    only(&["by", "who"])?;
                    let who = text("who").ok_or_else(|| self.fault("self needs `who`"))?;
                    self.reference(who)?;
                    Ok((Some(Box::new(SelfOnly::of(who))), None))
                }
                Some(join) => {
                    only(&["by", "of", "who", "on", "at", "from", "until", "unless"])?;
                    self.stay(join, map).map(|s| (Some(s), None))
                }
                None => Err(self.fault("`by` names a kind")),
            },
            other => Err(self.fault(&format!("{other}: not a valid source"))),
        }
    }
}

/// A `through` chain of kinds that leads back to itself (S3): the first type on a cycle.
fn cyclic(edges: &BTreeMap<String, BTreeSet<String>>) -> Option<String> {
    fn walks(
        at: &str,
        edges: &BTreeMap<String, BTreeSet<String>>,
        path: &mut Vec<String>,
    ) -> Option<String> {
        if path.iter().any(|p| p == at) {
            return Some(at.to_owned());
        }
        path.push(at.to_owned());
        let found = edges
            .get(at)
            .into_iter()
            .flatten()
            .find_map(|next| walks(next, edges, path));
        path.pop();
        found
    }
    edges.keys().find_map(|k| walks(k, edges, &mut Vec::new()))
}

/// The rules of every hosted kind. A kind with no `sees` key gets the empty rule: OWNER ONLY.
///
/// # Errors
/// [`StartProblem`] `host.sheet.sees`: an unknown source word or key, a field that does not exist or has the wrong type, a window time
/// that is not a host-stamped timestamp, a kind that does not exist, or a `through` cycle.
pub(crate) fn rules_of(
    root: &Value,
    kinds: &[HostedKind],
    parts: &PartKinds,
) -> Result<Rules, StartProblem> {
    let entries = root.get("kinds").and_then(Value::as_array);
    let mut rules = Rules::new();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for hosted in kinds {
        let name = hosted.kind.description().name.clone();
        let entry = entries
            .into_iter()
            .flatten()
            .find(|e| e.get("kind").and_then(Value::as_str) == Some(hosted.key.as_str()));
        let specs: Vec<&Value> = match entry.and_then(|e| e.get("sees")) {
            None => Vec::new(),
            Some(Value::Array(all)) => all.iter().collect(),
            Some(one @ Value::Object(_)) => vec![one],
            Some(_) => return Err(bad(hosted, "`sees` is a source or a list of sources")),
        };
        let ctx = Ctx {
            own: hosted,
            kinds,
            parts,
        };
        let mut sources = Vec::new();
        for spec in specs {
            let (source, leads_to) = ctx.source(spec)?;
            sources.extend(source);
            if let Some(target) = leads_to {
                edges.entry(name.clone()).or_default().insert(target);
            }
        }
        rules.insert(name, sources);
    }
    match cyclic(&edges) {
        Some(on) => Err(problem(reason::SHEET_SEES, &on, "a through cycle")),
        None => Ok(rules),
    }
}
