//! The rows the kit derives from a sheet: what its `sees`, `ai_access`, read-only fields and declared words imply.
//!
//! Pattern: Conformance kit rows (one function per row family, one `Line` per kind and path) over the in-memory world. Each row says what
//! it proves in its name; the hand-written rows of the sources (windows, cycles, ceilings per seat) live in `tests/`.

use fs_kernel_interfaces::module::{
    Actor, AiAccess as DoorAi, ChangesQuery, Initiator, ModuleRead as _, kinds,
};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName};
use fs_record_words::RecordUnit as _;
use fs_rpc::handled::Parts as _;
use fs_types::{BasicType, BasicValue as _, Utc};

use super::witness::{self, plain_fields};
use super::world::World;
use super::Line;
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
            out.push(line("part.alone", &hosted.key, "list", world.page(&world.person_cx(&world.me), &form).is_err()));
            continue;
        }
        reads(world, hosted, &mut out);
        words(world, hosted, &mut out);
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
    let Some(entry) = world.entry(key) else { return };
    let (me, alice, bob) = (
        world.person_cx(&world.me),
        world.person_cx(&world.alice),
        world.person_cx(&world.bob),
    );
    let before = world.ids(&bob, form).map(|(_, total)| total);
    let own = world.record(&ty, &plain_fields(entry));
    let own_id = record_id(own.envelope.id);
    world.put(own);
    out.push(line("sees.owner", key, "list", world.ids(&me, form).is_ok_and(|(ids, _)| ids.contains(&own_id))));
    out.push(line("sees.owner", key, "feed", changes_of(world, &me).contains(&own_id)));
    // a stranger: not there on any read path, and nothing counted
    let after = world.ids(&bob, form);
    let hidden = after.as_ref().is_ok_and(|(ids, _)| !ids.contains(&own_id));
    out.push(line("sees.stranger", key, "list", hidden));
    out.push(line("sees.stranger", key, "count", before.is_ok() && after.map(|(_, t)| t) == before));
    out.push(line("sees.stranger", key, "feed", !changes_of(world, &bob).contains(&own_id)));
    let unit = world.host.unit(&bob).scoped(&hosted.kind);
    let got = futures_executor::block_on(unit.get(&own_id));
    out.push(line("sees.stranger", key, "get", matches!(got, Ok(None))));
    let there = futures_executor::block_on(world.host.blob(&bob, &own_id, "x")).err();
    let gone = futures_executor::block_on(world.host.blob(&bob, &record_id(fs_objects::ObjectId::new()), "x")).err();
    out.push(line("sees.stranger", key, "blob", there.is_some() && there.map(|r| format!("{r:?}")) == gone.map(|r| format!("{r:?}"))));
    // the sources: the first one the sheet names that can be built
    if let Some(w) = witness::of(world, key, &world.alice.id.canonical(), 3) {
        let id = w.id.clone();
        for object in w.objects {
            world.put(object);
        }
        out.push(line("sees.source", key, "list", world.ids(&alice, form).is_ok_and(|(ids, _)| ids.contains(&id))));
        out.push(line("sees.source", key, "feed", changes_of(world, &alice).contains(&id)));
        let seen = futures_executor::block_on(world.host.unit(&alice).scoped(&hosted.kind).get(&id));
        out.push(line("sees.source", key, "get", matches!(seen, Ok(Some(_)))));
    }
    ai_reads(world, hosted, form, &own_id, out);
}

fn ai_reads(world: &World, hosted: &HostedKind, form: &str, own_id: &str, out: &mut Vec<Line>) {
    let key = hosted.key.as_str();
    let ty = hosted.kind.description().name.as_str();
    let Some(ceilings) = world.host.ceilings() else {
        return;
    };
    let ai = world.person_cx(&world.me).as_ai();
    let reads = ceilings.effective(ty).reads();
    let listed = world.ids(&ai, form);
    let ok = if reads {
        listed.as_ref().is_ok_and(|(ids, _)| ids.contains(&own_id.to_owned()))
    } else {
        listed.as_ref().is_err_and(|r| r.kind() == kinds::UNKNOWN_FORM)
    };
    out.push(line("ai.read", key, "list", ok));
    out.push(line("ai.read", key, "feed", changes_of(world, &ai).iter().any(|c| c == own_id) == reads));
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
            world
                .page(&ai, form)
                .is_ok_and(|p| p.records.iter().all(|r| r.values.iter().all(|v| !secret.contains(&v.path))))
        });
        out.push(line("secret.ai", key, "list", shown));
    }
}

fn stamped(key: &str, ty: &str, cx: fs_kernel_interfaces::module::Context, args: &[(String, String)]) -> Option<fs_kernel_interfaces::object::Stamped> {
    let mut command = Command::new(KindName::parse(ty).ok()?, "Update", &CommandKey::parse(key).ok()?);
    for (path, text) in args {
        command = command.arg(path, text);
    }
    Some(command.stamped_by_connection(cx, Utc::from_millis(0)))
}

fn refused_with(world: &World, key: &str, ty: &str, cx: fs_kernel_interfaces::module::Context, args: &[(String, String)]) -> Option<String> {
    let handler = world.host.handlers().get(key)?;
    let sent = stamped(key, ty, cx.clone(), args)?;
    let unit = world.host.unit(&cx);
    futures_executor::block_on(handler.run(&unit, &sent))
        .err()
        .map(|r| r.detail().to_owned())
}

fn words(world: &World, hosted: &HostedKind, out: &mut Vec<Line>) {
    let ty = hosted.kind.description().name.clone();
    let Some(ceilings) = world.host.ceilings() else {
        return;
    };
    let Some(entry) = world.entry(&hosted.key) else {
        return;
    };
    let unplaced = world.cx(&world.me, Actor::Bot);
    let module = world.person_cx(&world.me).started_by(Initiator::Module);
    let ai = world.person_cx(&world.me).as_ai();
    for word in hosted.kind.words() {
        let key = format!("{}.{word}", hosted.key);
        let opens = ceilings.opens_word(&ty, word);
        let ai_said = refused_with(world, &key, &ty, ai.clone(), &[]);
        out.push(line("ai.write", &hosted.key, word, (ai_said.as_deref() == Some("ai-not-allowed")) != opens));
        for cx in [&unplaced, &module] {
            let said = refused_with(world, &key, &ty, cx.clone(), &[]);
            out.push(line("ai.unplaced", &hosted.key, word, said.as_deref() == Some("ai-not-allowed")));
        }
        let declared = world.host.declared().get(&key).map(|f| f.ai == DoorAi::Open);
        out.push(line("audience.ai", &hosted.key, word, declared == Some(opens)));
    }
    if hosted.kind.words().any(|w| w == "create") {
        let ok_args: Vec<(String, String)> = plain_fields(entry)
            .into_iter()
            .filter(|(name, _)| !read_only(hosted, name) && !secret(hosted, name))
            .map(|(n, v)| (n, v.concat()))
            .collect();
        for field in hosted.kind.description().fields.iter().filter(|f| f.read_only) {
            let mut args = ok_args.clone();
            args.push((field.name.clone(), "x".into()));
            let said = refused_with(world, &format!("{}.create", hosted.key), &ty, world.person_cx(&world.me), &args);
            out.push(line("readonly.generic", &hosted.key, &field.name, said.is_some_and(|d| d.contains("read-only"))));
        }
    }
}

fn read_only(hosted: &HostedKind, name: &str) -> bool {
    hosted.kind.description().find_field(name).is_some_and(|f| f.read_only)
}

fn secret(hosted: &HostedKind, name: &str) -> bool {
    hosted
        .kind
        .description()
        .find_field(name)
        .is_some_and(|f| f.basic == BasicType::Secret)
}
