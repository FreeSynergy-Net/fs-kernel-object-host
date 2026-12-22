//! The owned-part rows of the kit, generated from the sheet for every composed field (a field whose parts are written through the parent):
//! an update keeps, adds and drops parts by the list, and a stale `expect` writes nothing.
//!
//! Pattern: Conformance kit rows (one function per row family) over the in-memory world; the words run as the door runs them.
//! Deviation: none. Not generated here: one part per key (needs the `unique` key of a part kind, a card of the host).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, Refusal, RevisionToken};
use fs_rpc::handled::Parts as _;

use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName};
use fs_kernel_types::Utc;

use super::Line;
use super::word_rows::required_args;
use super::world::World;
use crate::{Composed, HostedKind};

fn out_line(row: &'static str, key: &str, word: &str, ok: bool) -> Line {
    Line {
        ok,
        row,
        about: format!("{key}.{word}"),
    }
}

/// The record as the page shows it: its revision and, in order, the ids of the parts of `field`.
struct Shown {
    revision: String,
    ids: Vec<String>,
}

fn shown(world: &World, form: &str, record: &str, field: &str) -> Option<Shown> {
    let page = world.page(&World::person_cx(&world.me), form).ok()?;
    let view = page.records.into_iter().find(|r| r.id == record)?;
    let revision = view
        .revision
        .as_ref()
        .map(|r| RevisionToken::wire(r).to_owned())
        .unwrap_or_default();
    let prefix = format!("{field}[");
    let ids = view
        .values
        .iter()
        .filter_map(|v| {
            let rest = v.path.strip_prefix(&prefix)?;
            let (_, name) = rest.split_once("].")?;
            (name == "id").then(|| v.text.clone())
        })
        .collect();
    Some(Shown { revision, ids })
}

fn part_args(
    field: &str,
    at: usize,
    id: Option<&str>,
    values: &[(String, String)],
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(id) = id {
        out.push((format!("{field}[{at}].id"), id.to_owned()));
    }
    out.extend(
        values
            .iter()
            .map(|(k, v)| (format!("{field}[{at}].{k}"), v.clone())),
    );
    out
}

fn run(
    world: &World,
    key: &str,
    ty: &str,
    record: Option<&str>,
    expect: Option<&str>,
    args: &[(String, String)],
) -> Result<Applied, Refusal> {
    let cx = World::person_cx(&world.me);
    let unknown = || {
        Refusal::saying(
            &fs_kernel_interfaces::module::kinds::UNKNOWN_COMMAND,
            "no handler",
        )
    };
    let handler = world.host.handlers().get(key).ok_or_else(unknown)?;
    let mut command = Command::new(
        KindName::parse(ty).map_err(|_| unknown())?,
        "Update",
        &CommandKey::parse(key).map_err(|_| unknown())?,
    );
    for (path, text) in args {
        command = command.arg(path, text);
    }
    if let Some(id) = record {
        command = command.on(id);
    }
    command.what.expect = expect.and_then(RevisionToken::from_wire_text);
    let sent = command.stamped_by_connection(cx.clone(), Utc::from_millis(0));
    let unit = world.host.unit(&cx);
    futures_executor::block_on(handler.run(&unit, &sent))
}

/// The rows of one hosted kind: for each composed field the shared words write.
pub(super) fn rows(world: &World, hosted: &HostedKind, composed: &[Composed], out: &mut Vec<Line>) {
    for field in composed.iter().filter(|c| !c.read_only) {
        field_rows(world, hosted, field, out);
    }
}

/// The two rows of one composed field `field` of `hosted` (none when the sheet gives no sample for the part kind).
fn field_rows(world: &World, hosted: &HostedKind, field: &Composed, out: &mut Vec<Line>) {
    let (Some(form), Some(entry)) = (hosted.forms.first(), world.entry(&hosted.key)) else {
        return;
    };
    let ty = hosted.kind.description().name.clone();
    let part_ty = field.part.description().name.clone();
    let Some(part_hosted) = world
        .kinds()
        .iter()
        .find(|k| k.kind.description().name == part_ty)
    else {
        return;
    };
    let Some(part_entry) = world.entry(&part_hosted.key) else {
        return;
    };
    let values = required_args(part_hosted, part_entry);
    let base: Vec<(String, String)> = required_args(hosted, entry)
        .into_iter()
        .filter(|(n, _)| n != &field.field)
        .collect();
    let row = |name: &'static str, ok: bool| out_line(name, &hosted.key, &field.field, ok);
    let mut made = base.clone();
    made.extend(part_args(&field.field, 0, None, &values));
    made.extend(part_args(&field.field, 1, None, &values));
    let key = |word: &str| format!("{}.{word}", hosted.key);
    let Ok(created) = run(world, &key("create"), &ty, None, None, &made) else {
        out.push(row("part.update-adds-removes", false));
        return;
    };
    let record = created.record;
    let Some(before) = shown(world, form, &record, &field.field).filter(|b| b.ids.len() == 2)
    else {
        out.push(row("part.update-adds-removes", false));
        return;
    };
    // keep the first part, drop the second, add a new one
    let mut edit = base.clone();
    edit.extend(part_args(&field.field, 0, Some(&before.ids[0]), &[]));
    edit.extend(part_args(&field.field, 1, None, &values));
    let updated = run(
        world,
        &key("update"),
        &ty,
        Some(&record),
        Some(&before.revision),
        &edit,
    );
    let after = shown(world, form, &record, &field.field);
    let changed = updated.is_ok()
        && after.as_ref().is_some_and(|a| {
            a.ids.len() == 2 && a.ids.contains(&before.ids[0]) && !a.ids.contains(&before.ids[1])
        });
    out.push(row("part.update-adds-removes", changed));
    // the revision from before the update is stale now: the update under it writes nothing
    let mut stale = base;
    stale.extend(part_args(&field.field, 0, Some(&before.ids[0]), &[]));
    let refused = run(
        world,
        &key("update"),
        &ty,
        Some(&record),
        Some(&before.revision),
        &stale,
    );
    let again = shown(world, form, &record, &field.field);
    let same = match (&after, &again) {
        (Some(a), Some(b)) => a.ids == b.ids,
        _ => false,
    };
    out.push(row(
        "part.stale-expect-writes-nothing",
        refused.is_err() && same,
    ));
}
