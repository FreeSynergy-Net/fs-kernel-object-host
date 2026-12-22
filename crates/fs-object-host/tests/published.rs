//! The `published` source of `sees`: a kind that lists it is read whole by the door-made neighbour read seat and by nobody else.
//! Pattern: Conformance rows through the read paths and the rights rule of a sheet module in memory.
#![allow(clippy::doc_markdown, clippy::too_many_lines)]

mod support;

use fs_kernel_interfaces::decision::Ruling;
use fs_kernel_interfaces::module::{
    Actor, Ask, Caller, Context, ModuleRead as _, READ_COMMAND,
};
use fs_kernel_interfaces::object::ProfileRef;
use fs_types::Utc;
use support::sees::*;

fn neighbour(w: &W) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, Actor::Bot, w.me.clone())
        .in_run(ProfileRef::named("neighbour-read").unwrap())
}

fn publishing(test: &str, kinds: &[&str]) -> W {
    world_edited("messaging", test, |sheet| {
        for entry in sheet["kinds"].as_array_mut().unwrap() {
            if kinds.contains(&entry["kind"].as_str().unwrap()) {
                entry["sees"]
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!({ "published": true }));
            }
        }
    })
    .expect("the module starts")
}

fn yes(w: &W, who: &Context, command: &str, record: &str) -> bool {
    matches!(
        w.parts
            .rules()
            .decide(&Ask::new(who, command, Some(record), Utc::from_millis(0))),
        Ruling::Yes(_)
    )
}

/// The neighbour seat reads a published record of someone else; the unpublished kind is not there for it.
#[test]
fn the_neighbour_seat_reads_a_published_record_and_nothing_else() {
    let w = publishing("pub-reads", &["conversations"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let m = w.put(&rec(
        "Membership",
        &w.alice,
        &[
            ("conversation", &[&c]),
            ("person", &[&id_of(&w.alice)]),
            ("joinedAt", &["2026-01-01T00:00:00Z"]),
        ],
    ));
    let n = neighbour(&w);
    assert!(w.sees(&n, "conversations", &c), "the published record");
    assert!(
        !w.sees(&n, "memberships", &m),
        "the unpublished kind is not there"
    );
    assert_eq!(
        w.total(&n, "conversations"),
        Some(1),
        "count over the visible set"
    );
}

/// Nobody else rides on it: another person, an AI, a bot with no run, a bot in another run.
#[test]
fn nobody_else_reads_someone_elses_published_record() {
    let w = publishing("pub-others", &["conversations"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    assert!(!w.sees(&cx(&w.bob), "conversations", &c), "another person");
    assert!(!w.sees(&ai(&w.bob), "conversations", &c), "an AI seat");
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let bare = Context::from_connection(caller.clone(), Actor::Bot, w.me.clone());
    assert!(!w.sees(&bare, "conversations", &c), "a bot with no run");
    let other = Context::from_connection(caller, Actor::Bot, w.me.clone())
        .in_run(ProfileRef::named("work").unwrap());
    assert!(!w.sees(&other, "conversations", &c), "a bot in another run");
    assert!(
        w.sees(&cx(&w.alice), "conversations", &c),
        "the owner is unchanged"
    );
}

/// With no `published` source the neighbour seat sees nothing: the host does not open a kind by itself.
#[test]
fn a_module_that_publishes_nothing_shows_the_neighbour_nothing() {
    let w = world("messaging", "pub-none");
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    assert!(!w.sees(&neighbour(&w), "conversations", &c));
}

/// The rule says yes to the read word for that seat only, and to no other word.
#[test]
fn the_seat_may_read_and_may_not_send_a_write_word() {
    let w = publishing("pub-words", &["conversations"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let n = neighbour(&w);
    assert!(yes(&w, &n, READ_COMMAND, &c), "form.read");
    assert!(!yes(&w, &n, "conversations.update", &c), "an update word");
    assert!(!yes(&w, &n, "conversations.delete", &c), "a delete word");
    assert!(
        w.run(&n, "conversations.update", Some(&c), &[("title", "x")])
            .is_err(),
        "the write word is refused"
    );
    assert!(
        !yes(&w, &cx(&w.bob), READ_COMMAND, &c),
        "another person keeps the named rule"
    );
}

/// A trashed or purged record is gone for the seat at once, and one born later is there at once.
#[test]
fn a_record_born_later_is_read_and_a_trashed_one_is_gone() {
    let w = publishing("pub-life", &["conversations"]);
    let n = neighbour(&w);
    assert!(w.ids(&n, "conversations").is_empty());
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    assert!(w.sees(&n, "conversations", &c), "born later, read at once");
    assert!(
        w.run(&cx(&w.alice), "conversations.delete", Some(&c), &[])
            .is_ok(),
        "the owner trashes it"
    );
    assert!(!w.sees(&n, "conversations", &c), "trashed: absent");
}

/// A plain field of a published kind is whole for the seat (a `secret` field row waits for a fixture kind with one: card).
#[test]
fn a_plain_field_of_a_published_kind_is_whole() {
    let w = publishing("pub-secret", &["conversations"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let hidden = w.parts.rules().hidden(&neighbour(&w), &c, "title");
    assert!(hidden.is_none(), "a plain field of a published kind is whole");
}

/// An unknown or malformed source word is no start, as for every `sees` source.
#[test]
fn published_must_be_true() {
    let said = world_edited("messaging", "pub-bad", |sheet| {
        sheet["kinds"][0]["sees"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({ "published": false }));
    })
    .err()
    .expect("no start");
    assert!(said.contains("host.sheet.sees"), "{said}");
}
