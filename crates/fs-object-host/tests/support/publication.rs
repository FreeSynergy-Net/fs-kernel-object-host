//! Pattern: Object Mother (the publication fixture of route B: native words that call the helpers of the unit, and the shortcuts the rows use).
#![allow(clippy::result_large_err, dead_code)]

use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_object_host::{HostUnit, HostedKind, Natives};
use fs_record_words::{Fields, ResolvedKind};

use super::parts::*;

pub const OPEN: &str = "publications.open";
pub const ADD: &str = "publications.add-file";
pub const SET: &str = "publications.set-file";

#[derive(Clone, Copy)]
pub enum Op {
    Open,
    Add,
    Set,
}

/// A native word: reads its arguments plainly (`title`, `path`, `stamp`, `part`) and hands the parts to the helpers of the unit.
pub struct Native {
    key: &'static str,
    op: Op,
    kind: Arc<ResolvedKind>,
}

impl Keyed for Native {
    fn key(&self) -> &str {
        self.key
    }
}

pub fn arg(sent: &Stamped, name: &str) -> Vec<String> {
    sent.command()
        .what
        .args
        .iter()
        .filter(|a| a.path == name)
        .map(|a| a.text.clone())
        .collect()
}

pub fn file(path: &str, stamp: Option<&str>) -> Fields {
    let mut f = Fields::new();
    f.insert("path".into(), vec![path.into()]);
    if let Some(stamp) = stamp {
        f.insert("stamp".into(), vec![stamp.into()]);
    }
    f
}

impl Handler<HostUnit> for Native {
    fn run<'a>(&'a self, state: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let unit = state.scoped(&self.kind);
            let record = sent.command().what.record.clone().unwrap_or_default();
            let stamp = arg(sent, "stamp").pop();
            let mut done = Applied::default();
            match self.op {
                Op::Open => {
                    let mut fields = Fields::new();
                    fields.insert("title".into(), arg(sent, "title"));
                    // `made-id` lets a row hand the part a value for the field the store makes
                    let made = arg(sent, "made-id").pop();
                    let parts = arg(sent, "path")
                        .iter()
                        .map(|p| {
                            let mut part = file(p, stamp.as_deref());
                            if let Some(id) = &made {
                                part.insert("id".into(), vec![id.clone()]);
                            }
                            ("files".to_owned(), part)
                        })
                        .collect();
                    let added = unit.create_with_parts(fields, parts).await?;
                    done.record = added.id;
                    done.change = Some(added.change);
                }
                Op::Add => {
                    let path = arg(sent, "path").pop().unwrap_or_default();
                    // `field` names the owned field (default `files`)
                    let field = arg(sent, "field").pop().unwrap_or_else(|| "files".into());
                    let added = unit
                        .add_part(&record, &field, file(&path, stamp.as_deref()))
                        .await?;
                    done.record = added.id;
                    done.change = Some(added.change);
                }
                Op::Set => {
                    let part = arg(sent, "part").pop().unwrap_or_default();
                    let mut values = Fields::new();
                    if let Some(path) = arg(sent, "path").pop() {
                        values.insert("path".into(), vec![path]);
                    }
                    if let Some(stamp) = stamp {
                        values.insert("stamp".into(), vec![stamp]);
                    }
                    if let Some(id) = arg(sent, "made-id").pop() {
                        values.insert("id".into(), vec![id]);
                    }
                    done.change = Some(unit.set_part(&record, &part, values).await?);
                    done.record = record;
                }
            }
            Ok(done)
        })
    }
}

pub fn natives(kinds: &[HostedKind]) -> (Natives, Vec<(&'static str, &'static str)>) {
    let kind = kinds
        .iter()
        .find(|k| k.key == "publications")
        .map(|k| Arc::clone(&k.kind))
        .expect("the kind");
    let words = [(OPEN, Op::Open), (ADD, Op::Add), (SET, Op::Set)];
    let handlers = words
        .iter()
        .map(|(key, op)| {
            Box::new(Native {
                key,
                op: *op,
                kind: Arc::clone(&kind),
            }) as Box<dyn Handler<HostUnit>>
        })
        .collect();
    let keys = words.iter().map(|(k, _)| (*k, "Publication")).collect();
    (Natives::of(handlers, Vec::new()), keys)
}

pub fn publication_world() -> World {
    world_of("publication", "Publication", natives)
}

/// The publication with TWO owned fields (`files`, `attachments`), each bound by 1000 of its own; the record by 1000 as well.
pub fn publication_two_world() -> World {
    world_of("publication_two", "Publication", natives)
}

pub fn a(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect()
}

pub fn run(
    w: &World,
    key: &str,
    record: Option<&str>,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal> {
    w.run(key, "Publication", record, None, &a(args))
}

pub const PUB: Spec = Spec {
    name: "publication",
    parent_key: "publications",
    parent_type: "Publication",
    field: "files",
    part_key: "publication-files",
    part_type: "PubFile",
    base: &[("title", "T")],
    good: |_| Vec::new(),
    missing: &[],
    bad_choice: &[],
    edit: ("path", "x"),
};
