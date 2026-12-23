//! The rows the kit derives from a sheet: what its `sees`, `ai_access`, read-only fields and declared words imply.
//!
//! Pattern: Conformance kit rows (one function per row family, one `Line` per kind and path) over the in-memory world. Each row says what
//! it proves in its name; the hand-written rows of the sources (windows, cycles, ceilings per seat) live in `tests/`.

use fs_kernel_interfaces::module::{ChangesQuery, ModuleRead as _, kinds};
use fs_kernel_types::{BasicType, BasicValue as _};
use fs_record_words::RecordUnit as _;
use fs_rpc::handled::Parts as _;

use super::Line;
use super::part_rows;
use super::witness::{self, plain_fields};
use super::word_rows;
use super::world::World;
use crate::map::record_id;
use crate::{HostedKind, PartKinds};

fn line(row: &'static str, key: &str, word: &str, ok: bool) -> Line {
    Line {
        ok,
        row,
        about: format!("{key}.{word}"),
    }
}

/// Every row of the sheet.
pub(crate) fn all(world: &World) -> Vec<Line> {
    let mut out = Vec::new();
    let parts = PartKinds::of(world.kinds(), &crate::PartLimits::default());
    for hosted in world.kinds() {
        let ty = hosted.kind.description().name.clone();
        if parts.is_part_type(&ty) {
            let form = format!("{}@1.0.0", hosted.key);
            out.push(line(
                "part.alone",
                &hosted.key,
                "list",
                world.page(&World::person_cx(&world.me), &form).is_err(),
            ));
            continue;
        }
        reads(world, hosted, &mut out);
        word_rows::words(world, hosted, &mut out);
        part_rows::rows(world, hosted, parts.of_parent(&ty), &mut out);
    }
    out
}

fn changes_of(world: &World, cx: &fs_kernel_interfaces::module::Context) -> Vec<String> {
    let page = futures_executor::block_on(world.host.changes(cx, ChangesQuery::default()));
    page.map(|p| p.changes.into_iter().map(|c| c.object).collect())
        .unwrap_or_default()
}

fn reads(world: &World, hosted: &HostedKind, out: &mut Vec<Line>) {
    let Some(form) = hosted.forms.first() else {
        return;
    };
    let (key, ty) = (hosted.key.as_str(), hosted.kind.description().name.clone());
    let Some(entry) = world.entry(key) else {
        return;
    };
    let (me, alice, bob) = (
        World::person_cx(&world.me),
        World::person_cx(&world.alice),
        World::person_cx(&world.bob),
    );
    let before = world.ids(&bob, form).map(|(_, total)| total);
    let own = world.record(&ty, &sole_fields(entry));
    let own_id = record_id(own.envelope.id);
    world.put(own);
    out.push(line(
        "sees.owner",
        key,
        "list",
        world
            .ids(&me, form)
            .is_ok_and(|(ids, _)| ids.contains(&own_id)),
    ));
    out.push(line(
        "sees.owner",
        key,
        "feed",
        changes_of(world, &me).contains(&own_id),
    ));
    // a stranger: not there on any read path, and nothing counted
    let after = world.ids(&bob, form);
    let hidden = after.as_ref().is_ok_and(|(ids, _)| !ids.contains(&own_id));
    out.push(line("sees.stranger", key, "list", hidden));
    out.push(line(
        "sees.stranger",
        key,
        "count",
        before.is_ok() && after.map(|(_, t)| t) == before,
    ));
    out.push(line(
        "sees.stranger",
        key,
        "feed",
        !changes_of(world, &bob).contains(&own_id),
    ));
    let unit = world.host.unit(&bob).scoped(&hosted.kind);
    let got = futures_executor::block_on(unit.get(&own_id));
    out.push(line("sees.stranger", key, "get", matches!(got, Ok(None))));
    let there = futures_executor::block_on(world.host.blob(&bob, &own_id, "x")).err();
    let gone = futures_executor::block_on(world.host.blob(
        &bob,
        &record_id(fs_objects::ObjectId::new()),
        "x",
    ))
    .err();
    out.push(line(
        "sees.stranger",
        key,
        "blob",
        there.is_some() && there.map(|r| format!("{r:?}")) == gone.map(|r| format!("{r:?}")),
    ));
    // the sources: the first one the sheet names that can be built
    if let Some(w) = witness::of(world, key, &world.alice.id.canonical(), 3) {
        let id = w.id.clone();
        for object in w.objects {
            world.put(object);
        }
        out.push(line(
            "sees.source",
            key,
            "list",
            world
                .ids(&alice, form)
                .is_ok_and(|(ids, _)| ids.contains(&id)),
        ));
        out.push(line(
            "sees.source",
            key,
            "feed",
            changes_of(world, &alice).contains(&id),
        ));
        let seen =
            futures_executor::block_on(world.host.unit(&alice).scoped(&hosted.kind).get(&id));
        out.push(line("sees.source", key, "get", matches!(seen, Ok(Some(_)))));
        ai_shared(world, hosted, form, (&id, w.names), out);
    }
    ai_reads(world, hosted, form, &own_id, out);
}

/// M2b: a record that names someone but the owner is not seen by the owner's AI; once the AI actor itself is named it is.
fn ai_shared(
    world: &World,
    hosted: &HostedKind,
    form: &str,
    (named_id, names): (&str, bool),
    out: &mut Vec<Line>,
) {
    let key = hosted.key.as_str();
    let ty = hosted.kind.description().name.as_str();
    let reads = world
        .host
        .ceilings()
        .is_some_and(|c| c.effective(ty).reads());
    if !reads {
        return;
    }
    let ai = World::person_cx(&world.me).as_ai();
    let actor = format!("{}{}", witness::AI_PREFIX, fs_kernel_way::IN_PROCESS);
    let sees = |id: &str| {
        world
            .ids(&ai, form)
            .is_ok_and(|(ids, _)| ids.iter().any(|i| i == id))
    };
    out.push(line("ai.shared", key, "list", sees(named_id) != names));
    if names && let Some(w) = witness::of(world, key, &actor, 3) {
        let id = w.id.clone();
        for object in w.objects {
            world.put(object);
        }
        out.push(line("ai.invited", key, "list", sees(&id)));
    }
}

/// The fields of the kind without its references: a record that names nobody (sole data).
pub(super) fn sole_fields(
    entry: &serde_json::Value,
) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut fields = plain_fields(entry);
    for field in entry
        .get("fields")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        if field.get("basic").and_then(serde_json::Value::as_str) == Some("reference")
            && let Some(name) = field.get("name").and_then(serde_json::Value::as_str)
        {
            fields.remove(name);
        }
    }
    fields
}

fn ai_reads(world: &World, hosted: &HostedKind, form: &str, own_id: &str, out: &mut Vec<Line>) {
    let key = hosted.key.as_str();
    let ty = hosted.kind.description().name.as_str();
    let Some(ceilings) = world.host.ceilings() else {
        return;
    };
    let ai = World::person_cx(&world.me).as_ai();
    let reads = ceilings.effective(ty).reads();
    let listed = world.ids(&ai, form);
    let ok = if reads {
        listed
            .as_ref()
            .is_ok_and(|(ids, _)| ids.contains(&own_id.to_owned()))
    } else {
        listed
            .as_ref()
            .is_err_and(|r| r.kind() == kinds::UNKNOWN_FORM)
    };
    out.push(line("ai.read", key, "list", ok));
    out.push(line(
        "ai.read",
        key,
        "feed",
        changes_of(world, &ai).iter().any(|c| c == own_id) == reads,
    ));
    let secret: Vec<_> = hosted
        .kind
        .description()
        .fields
        .iter()
        .filter(|f| f.basic == BasicType::Secret)
        .map(|f| f.name.clone())
        .collect();
    if reads && !secret.is_empty() {
        let shown = listed.is_ok_and(|(_, _)| {
            world.page(&ai, form).is_ok_and(|p| {
                p.records
                    .iter()
                    .all(|r| r.values.iter().all(|v| !secret.contains(&v.path)))
            })
        });
        out.push(line("secret.ai", key, "list", shown));
    }
}
