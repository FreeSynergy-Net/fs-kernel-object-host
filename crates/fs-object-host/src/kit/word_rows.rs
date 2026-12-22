//! The word rows of the kit: what the ceiling, the audience and the read-only fields imply for the shared words of a kind.
//!
//! Pattern: Conformance kit rows (one function per row family) over the in-memory world; the words are run as the door would run them.

use fs_kernel_interfaces::module::{Actor, AiAccess as DoorAi, Initiator, ModuleRead as _};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName};
use fs_rpc::handled::Parts as _;
use fs_types::{BasicType, Utc};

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

fn stamped(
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
        let declared = world
            .host
            .declared()
            .get(&key)
            .map(|f| f.ai == DoorAi::Open);
        out.push(line(
            "audience.ai",
            &hosted.key,
            word,
            declared == Some(opens),
        ));
    }
    if hosted.kind.words().any(|w| w == "create") {
        let ok_args: Vec<(String, String)> = plain_fields(entry)
            .into_iter()
            .filter(|(name, _)| !read_only(hosted, name) && !secret(hosted, name))
            .map(|(n, v)| (n, v.concat()))
            .collect();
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
                said.is_some_and(|d| d.contains("read-only")),
            ));
        }
    }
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
