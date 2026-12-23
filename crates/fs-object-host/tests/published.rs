//! The `published` source of `sees`: a kind that lists it is read whole by the door-made neighbour read seat and by nobody else.
//! Pattern: Conformance rows through the read paths and the rights rule of a sheet module in memory.
#![allow(clippy::doc_markdown, clippy::too_many_lines)]

mod support;

use fs_kernel_interfaces::decision::Ruling;
use fs_kernel_interfaces::module::{
    Actor, Ask, Caller, Connection, Context, ModuleRead as _, READ_COMMAND,
};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::Utc;
use support::sees::*;

/// The seat the door makes: a bot in the reserved run on a LIVING connection (keep the connection while the seat is used).
fn neighbour(w: &W) -> (Context, Connection) {
    let caller = Caller::Connection(fs_kernel_way::Caller::made_up("1000", None));
    let live = Connection::new();
    let seat = Context::from_connection(caller, Actor::Bot, w.me.clone())
        .over(&live)
        .in_run(ProfileRef::named("neighbour-read").unwrap());
    (seat, live)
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
    let (n, _live) = neighbour(&w);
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
    let caller = Caller::Connection(fs_kernel_way::Caller::made_up("1000", None));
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
    assert!(!w.sees(&neighbour(&w).0, "conversations", &c));
}

/// The rule says yes to the read word for that seat only, and to no other word.
#[test]
fn the_seat_may_read_and_may_not_send_a_write_word() {
    let w = publishing("pub-words", &["conversations"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let (n, _live) = neighbour(&w);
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
    let (n, _live) = neighbour(&w);
    assert_eq!(w.ids(&n, "conversations"), Vec::<String>::new());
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
    let hidden = w.parts.rules().hidden(&neighbour(&w).0, &c, "title");
    assert!(
        hidden.is_none(),
        "a plain field of a published kind is whole"
    );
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
    assert!(
        said.contains("host.sheet.sees") || said.contains("host.sheet.json"),
        "{said}"
    );
}

/// A kind that follows a published parent by `through` is NOT published by that: the seat sees no child, by get or by list.
#[test]
fn a_through_child_of_a_published_kind_is_absent_for_the_seat() {
    let w = world_edited("tasks", "pub-through", |sheet| {
        for entry in sheet["kinds"].as_array_mut().unwrap() {
            if entry["kind"] == "tasks" {
                entry["sees"]
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!({ "published": true }));
            }
        }
    })
    .expect("the module starts");
    let t = w.put(&rec("Task", &w.alice, &[("title", &["t"])]));
    let c = w.put(&rec(
        "Comment",
        &w.alice,
        &[("body", &["b"]), ("task", &[&t])],
    ));
    let (n, _live) = neighbour(&w);
    assert!(w.sees(&n, "tasks", &t), "the published parent");
    assert!(!w.sees(&n, "comments", &c), "the child, by list");
    assert!(!w.got(&n, "comments", &c), "the child, by get");
    assert!(
        w.sees(&cx(&w.alice), "comments", &c),
        "the owner still sees it"
    );
}

/// A neighbour context on a link that has ended reads nothing, and the rule says no to it.
#[test]
fn a_neighbour_seat_on_a_dead_link_reads_nothing() {
    let w = publishing("pub-dead", &["conversations"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let (n, live) = neighbour(&w);
    assert!(w.sees(&n, "conversations", &c), "alive: read");
    assert!(yes(&w, &n, READ_COMMAND, &c));
    drop(live);
    assert!(!w.sees(&n, "conversations", &c), "dead: nothing");
    assert!(!yes(&w, &n, READ_COMMAND, &c), "dead: no yes from the rule");
}

/// A `secret` field of a published kind stays hidden from the seat: the floor is outside the published rule.
#[test]
fn a_secret_field_of_a_published_kind_stays_hidden() {
    let w = publishing("pub-secret-field", &["messages"]);
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let m = w.put(&rec(
        "Message",
        &w.alice,
        &[
            ("body", &["hello"]),
            ("context", &[&c]),
            ("sent", &["2026-01-02T00:00:00Z"]),
            ("secretNote", &["s3cret"]),
        ],
    ));
    let (n, _live) = neighbour(&w);
    let page = w.page(&n, "messages").expect("a page");
    let record = page
        .records
        .iter()
        .find(|r| r.id == m)
        .expect("the record is read");
    assert!(
        record.values.iter().any(|v| v.text == "hello"),
        "the published record is whole"
    );
    assert!(
        record
            .values
            .iter()
            .all(|v| v.path != "secretNote" && v.text != "s3cret"),
        "the secret field is hidden"
    );
}
