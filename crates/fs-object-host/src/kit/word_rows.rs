//! The word rows of the kit: what the ceiling, the audience and the read-only fields imply for the shared words of a kind.
//!
//! Pattern: Conformance kit rows (one function per row family) over the in-memory world; the words are run as the door would run them.

use fs_kernel_interfaces::module::{
    Actor, AiAccess as DoorAi, Initiator, ModuleRead as _, RevisionToken,
};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName};
use fs_kernel_types::{BasicType, Utc};
use fs_rpc::handled::Parts as _;

use super::Line;
use super::witness::plain_fields;
use super::world::World;
use crate::HostedKind;

fn line(row: &'static str, key: &str, word: &str, ok: bool) -> Line {
    Line {
        ok,
        row,
        about: format!("{key}.{word}"),
    }
}

pub(super) fn stamped(
    key: &str,
    ty: &str,
    cx: fs_kernel_interfaces::module::Context,
    args: &[(String, String)],
) -> Option<fs_kernel_interfaces::object::Stamped> {
    let mut command = Command::new(
        KindName::parse(ty).ok()?,
        "Update",
        &CommandKey::parse(key).ok()?,
    );
    for (path, text) in args {
        command = command.arg(path, text);
    }
    Some(command.stamped_by_connection(cx, Utc::from_millis(0)))
}

fn refused_with(
    world: &World,
    key: &str,
    ty: &str,
    cx: &fs_kernel_interfaces::module::Context,
    args: &[(String, String)],
) -> Option<String> {
    let handler = world.host.handlers().get(key)?;
    let sent = stamped(key, ty, cx.clone(), args)?;
    let unit = world.host.unit(cx);
    futures_executor::block_on(handler.run(&unit, &sent))
        .err()
        .map(|r| r.detail().to_owned())
}

pub(super) fn words(world: &World, hosted: &HostedKind, out: &mut Vec<Line>) {
    let ty = hosted.kind.description().name.clone();
    let Some(ceilings) = world.host.ceilings() else {
        return;
    };
    let Some(entry) = world.entry(&hosted.key) else {
        return;
    };
    let unplaced = World::cx(&world.me, Actor::Bot);
    let module = World::person_cx(&world.me).started_by(Initiator::Module);
    let ai = World::person_cx(&world.me).as_ai();
    for word in hosted.kind.words() {
        let key = format!("{}.{word}", hosted.key);
        let opens = ceilings.opens_word(&ty, word);
        let ai_said = refused_with(world, &key, &ty, &ai, &[]);
        out.push(line(
            "ai.write",
            &hosted.key,
            word,
            (ai_said.as_deref() == Some("ai-not-allowed")) != opens,
        ));
        for cx in [&unplaced, &module] {
            let said = refused_with(world, &key, &ty, cx, &[]);
            out.push(line(
                "ai.unplaced",
                &hosted.key,
                word,
                said.as_deref() == Some("ai-not-allowed"),
            ));
        }
        // A shared `purge` is declared for a PERSON only (no bot, no run, no AI, whatever the ceiling); every other word follows the
        // ceiling.
        let declared = world.host.declared().get(&key).map(|f| {
            if word == "purge" {
                f.human_only
            } else {
                (f.ai == DoorAi::Open) == opens
            }
        });
        out.push(line(
            "audience.ai",
            &hosted.key,
            word,
            declared == Some(true),
        ));
    }
    grant_rows(world, hosted, entry, out);
    if hosted.kind.words().any(|w| w == "create") {
        // Only the REQUIRED fields (with a value that fits their type): any other typed field could be refused first for its own value, and
        // the row would then say nothing about the read-only field it asks about.
        let ok_args: Vec<(String, String)> = plain_fields(entry)
            .into_iter()
            .filter(|(name, _)| !read_only(hosted, name) && !secret(hosted, name))
            .filter(|(name, _)| required(hosted, name))
            .map(|(n, v)| {
                (
                    n.clone(),
                    super::witness::measure_sample(hosted, &n).unwrap_or_else(|| v.concat()),
                )
            })
            .collect();
        zone_rows(world, hosted, entry, &ty, out);
        for field in hosted
            .kind
            .description()
            .fields
            .iter()
            .filter(|f| f.read_only)
        {
            let mut args = ok_args.clone();
            args.push((field.name.clone(), "x".into()));
            let said = refused_with(
                world,
                &format!("{}.create", hosted.key),
                &ty,
                &World::person_cx(&world.me),
                &args,
            );
            out.push(line(
                "readonly.generic",
                &hosted.key,
                &field.name,
                said.is_some_and(|d| {
                    d.contains("read-only") || d.contains("a field the store makes")
                }),
            ));
        }
    }
}

pub(super) fn required_args(
    hosted: &HostedKind,
    entry: &serde_json::Value,
) -> Vec<(String, String)> {
    plain_fields(entry)
        .into_iter()
        .filter(|(name, _)| {
            !read_only(hosted, name) && !secret(hosted, name) && required(hosted, name)
        })
        .map(|(n, v)| {
            let value = super::witness::measure_sample(hosted, &n).unwrap_or_else(|| v.concat());
            (n, value)
        })
        .collect()
}

fn required(hosted: &HostedKind, name: &str) -> bool {
    hosted
        .kind
        .description()
        .find_field(name)
        .is_some_and(|f| f.required)
}

fn read_only(hosted: &HostedKind, name: &str) -> bool {
    hosted
        .kind
        .description()
        .find_field(name)
        .is_some_and(|f| f.read_only)
}

fn secret(hosted: &HostedKind, name: &str) -> bool {
    hosted
        .kind
        .description()
        .find_field(name)
        .is_some_and(|f| f.basic == BasicType::Secret)
}

/// The fields of the kind's `sees` that grant sight by a plain reference field (`via`, `group`, `through`, `by = "self"` `who`).
fn grant_fields(entry: &serde_json::Value) -> Vec<String> {
    let specs: Vec<&serde_json::Value> = match entry.get("sees") {
        Some(serde_json::Value::Array(all)) => all.iter().collect(),
        Some(one @ serde_json::Value::Object(_)) => vec![one],
        _ => Vec::new(),
    };
    specs
        .into_iter()
        .filter_map(|spec| {
            let by_self = spec.get("by").and_then(serde_json::Value::as_str) == Some("self");
            let name = ["via", "group", "through"]
                .iter()
                .find_map(|k| spec.get(*k))
                .or_else(|| by_self.then(|| spec.get("who")).flatten())?;
            name.as_str()
                .filter(|n| !n.contains('.'))
                .map(str::to_owned)
        })
        .collect()
}

/// M4: an AI that writes a grant field is refused (`ai-grant`), where the ceiling opens `update` for it at all.
fn grant_rows(world: &World, hosted: &HostedKind, entry: &serde_json::Value, out: &mut Vec<Line>) {
    let ty = hosted.kind.description().name.clone();
    let opens = world
        .host
        .ceilings()
        .is_some_and(|c| c.opens_word(&ty, "update"));
    if !opens || !hosted.kind.words().any(|w| w == "update") {
        return;
    }
    let key = format!("{}.update", hosted.key);
    for field in grant_fields(entry) {
        let record = world.record(&ty, &super::rows::sole_fields(entry));
        let oid = record.envelope.id;
        let id = crate::map::record_id(oid);
        world.put(record);
        let rev = futures_executor::block_on(world.store.get(oid))
            .ok()
            .flatten()
            .and_then(|o| RevisionToken::from_wire_text(&o.rev.to_string()));
        let ai = World::person_cx(&world.me).as_ai();
        let (Ok(kind), Ok(command_key)) = (KindName::parse(&ty), CommandKey::parse(&key)) else {
            continue;
        };
        let mut command = Command::new(kind, "Update", &command_key)
            .arg(&field, &format!("urn:uuid:{}", fs_objects::ObjectId::new()))
            .on(&id);
        command.what.expect = rev;
        let sent = command.stamped_by_connection(ai.clone(), Utc::from_millis(0));
        let handler = world.host.handlers().get(&key);
        let said = handler.and_then(|h| {
            futures_executor::block_on(h.run(&world.host.unit(&ai), &sent))
                .err()
                .map(|r| r.detail().to_owned())
        });
        out.push(line(
            "ai.grant",
            &hosted.key,
            &field,
            said.as_deref() == Some("ai-grant"),
        ));
    }
}

/// A `timeZone` field refuses a zone nobody knows AT THE WRITE: the same create with a known zone is taken, with an unknown one it is
/// refused (the control: the refusal is about the zone, not about another argument).
fn zone_rows(
    world: &World,
    hosted: &HostedKind,
    entry: &serde_json::Value,
    ty: &str,
    out: &mut Vec<Line>,
) {
    let create = format!("{}.create", hosted.key);
    let fields = entry.get("fields").and_then(serde_json::Value::as_array);
    for field in fields.into_iter().flatten() {
        let name = field
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let is_zone = field.get("basic").and_then(serde_json::Value::as_str) == Some("timeZone");
        if !is_zone || read_only(hosted, name) || secret(hosted, name) {
            continue;
        }
        let with = |zone: &str| {
            let mut args: Vec<(String, String)> = required_args(hosted, entry)
                .into_iter()
                .filter(|(n, _)| n != name)
                .collect();
            args.push((name.to_owned(), zone.to_owned()));
            args
        };
        let cx = World::person_cx(&world.me);
        let known = refused_with(world, &create, ty, &cx, &with("Europe/Berlin"));
        let unknown = refused_with(world, &create, ty, &cx, &with("Nowhere/Atlantis"));
        out.push(line(
            "timezone.unknown-refused",
            &hosted.key,
            name,
            known.is_none() && unknown.is_some(),
        ));
    }
}
