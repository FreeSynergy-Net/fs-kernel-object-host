//! The write side and the read-path details of `sees`: grant fields (S2), feeds (S5), the scan ceiling (S7), no oracle by counts (W-2),
//! who reads in a run (W-3), host-stamped times (T-1).
//! Pattern: Conformance rows through the shared words (the handlers of the door) and the read paths, over a sheet module in memory.
#![allow(
    clippy::map_unwrap_or,
    clippy::doc_markdown,
    clippy::semicolon_if_nothing_returned,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    clippy::similar_names,
    clippy::many_single_char_names
)]

mod support;

use fs_kernel_interfaces::module::{Actor, Initiator};
use fs_object_host::{Reader, Seat};
use serde_json::json;
use support::sees::*;

fn detail(
    r: Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal>,
) -> String {
    r.err()
        .map(|e| e.detail().to_owned())
        .unwrap_or_else(|| "ACCEPTED".into())
}

/// S2a nobody writes themselves into the people of a record (update and create).
#[test]
fn s2a_a_reader_cannot_write_themselves_into_participants() {
    let w = world("messaging", "s2a");
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let a = cx(&w.alice);
    let me = id_of(&w.alice);
    assert_eq!(
        detail(w.run(
            &a,
            "conversations.update",
            Some(&c),
            &[("participants", &me)]
        )),
        "sees-self-grant"
    );
    assert_eq!(
        detail(w.run(
            &a,
            "conversations.create",
            None,
            &[("title", "n"), ("participants", &me)]
        )),
        "sees-self-grant"
    );
    assert_eq!(
        detail(w.run(
            &a,
            "conversations.update",
            Some(&c),
            &[("participants", &id_of(&w.bob))]
        )),
        "ACCEPTED"
    );
}

/// S1 a write on a record the writer does not see is NotFound, the same as a record that is not there.
#[test]
fn s1_a_write_on_an_unseen_record_is_not_found() {
    let w = world("messaging", "s1");
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let there = detail(w.run(
        &cx(&w.bob),
        "conversations.update",
        Some(&c),
        &[("title", "x")],
    ));
    let gone = detail(w.run_as_seen(
        &cx(&w.bob),
        "conversations.update",
        Some("urn:uuid:01900000-0000-7000-8000-0000000000ff"),
        Some(&c),
        &[("title", "x")],
    ));
    assert_eq!(there, "unknown-record");
    assert_eq!(there, gone, "no oracle");
}

/// S2b a `through` field needs the writer to see the new target: create and move.
#[test]
fn s2b_a_comment_needs_the_writer_to_see_its_task() {
    let w = world("tasks", "s2b");
    let task = w.put(&rec(
        "Task",
        &w.me,
        &[("title", &["t"]), ("assignee", &[&id_of(&w.alice)])],
    ));
    let other = w.put(&rec("Task", &w.me, &[("title", &["u"])]));
    assert_eq!(
        detail(w.run(
            &cx(&w.bob),
            "comments.create",
            None,
            &[("body", "b"), ("task", &task)]
        )),
        "unknown-record"
    );
    let made = w
        .run(
            &cx(&w.alice),
            "comments.create",
            None,
            &[("body", "b"), ("task", &task)],
        )
        .expect("a comment on a seen task");
    assert!(w.sees(&cx(&w.alice), "comments", &made.record));
    // moving it to a task the writer does not see is refused; the owner of the comment is the writer
    assert_eq!(
        detail(w.run(
            &cx(&w.alice),
            "comments.update",
            Some(&made.record),
            &[("task", &other)]
        )),
        "unknown-record"
    );
}

/// S2c a `self` field names the writer and nobody else.
#[test]
fn s2c_a_read_mark_names_its_writer() {
    let w = world("messaging", "s2c");
    let a = cx(&w.alice);
    assert_eq!(
        detail(w.run(&a, "read-marks.create", None, &[("reader", &id_of(&w.bob))])),
        "sees-reader"
    );
    assert_eq!(
        detail(w.run(
            &a,
            "read-marks.create",
            None,
            &[("reader", &id_of(&w.alice))]
        )),
        "ACCEPTED"
    );
}

/// T-1 a client cannot set a time of a window: it is host-stamped (read-only).
#[test]
fn t1_a_client_sent_time_of_a_window_is_refused() {
    let w = world("messaging", "t1");
    let d = detail(w.run(
        &cx(&w.alice),
        "memberships.create",
        None,
        &[
            (
                "conversation",
                "urn:uuid:01900000-0000-7000-8000-0000000000aa",
            ),
            ("person", &id_of(&w.alice)),
            ("joinedAt", "2020-01-01T00:00:00Z"),
        ],
    ));
    assert!(d.contains("read-only"), "{d}");
}

/// S5 feeds: a record that becomes unseen stops appearing; a record that becomes seen appears (its current state is the page).
#[test]
fn s5_a_feed_follows_who_sees_now() {
    let w = world("messaging", "s5");
    let c = w.put(&rec(
        "Conversation",
        &w.me,
        &[("title", &["t"]), ("participants", &[&id_of(&w.alice)])],
    ));
    let (a, b, me) = (cx(&w.alice), cx(&w.bob), cx(&w.me));
    assert!(w.changed(&a).contains(&c) && !w.changed(&b).contains(&c));
    w.run(
        &me,
        "conversations.update",
        Some(&c),
        &[("participants", &id_of(&w.bob))],
    )
    .expect("the owner changes the people");
    assert!(!w.changed(&a).contains(&c), "alice stops seeing it");
    assert!(
        w.changed(&b).contains(&c) && w.sees(&b, "conversations", &c),
        "bob sees it, with its current state"
    );
}

/// S7 the scan ceiling is data with a floor: a question reads at most that many records.
#[test]
fn s7_the_scan_ceiling_bounds_a_list() {
    let w = world_edited("tasks", "s7", |sheet| {
        sheet["sees_limits"] = json!({"scan": 2, "hops": 3})
    })
    .expect("starts");
    for n in 0..4 {
        w.put(&rec("Task", &w.alice, &[("title", &[&format!("t{n}")])]));
    }
    let page = w.page(&cx(&w.alice), "tasks").expect("a page");
    assert_eq!(page.records.len(), 2);
    assert_eq!(
        page.total,
        Some(2),
        "the count is over what was looked at and seen, no hint of more"
    );
}

/// W-2 a word only an unseen record holds changes no count and no list.
#[test]
fn w2_an_unseen_record_leaves_no_trace_in_counts() {
    let w = world("tasks", "w2");
    let b = cx(&w.bob);
    let (ids, total) = (w.ids(&b, "tasks"), w.total(&b, "tasks"));
    w.put(&rec("Task", &w.alice, &[("title", &["needle"])]));
    assert_eq!((w.ids(&b, "tasks"), w.total(&b, "tasks")), (ids, total));
    assert!(w.page(&b, "tasks").unwrap().next.is_empty());
}

/// W-3 a context reads as ONE actor: a person, an AI, or nobody (a bot, a module seat).
#[test]
fn w3_a_run_reads_as_one_actor_never_the_union() {
    let w = world("tasks", "w3");
    assert_eq!(Reader::of(&cx(&w.alice)).seat(), Seat::Person);
    assert_eq!(
        Reader::of(&cx(&w.alice).started_by(Initiator::Person)).seat(),
        Seat::Person
    );
    assert_eq!(Reader::of(&ai(&w.alice)).seat(), Seat::Ai);
    assert_eq!(
        Reader::of(&cx(&w.alice).started_by(Initiator::Module)).seat(),
        Seat::Unplaced
    );
    let bot = bot_of(&w);
    assert_eq!(Reader::of(&bot).seat(), Seat::Unplaced);
    let t = w.put(&rec("Task", &w.alice, &[("title", &["t"])]));
    assert!(w.sees(&cx(&w.alice), "tasks", &t));
    assert!(
        w.page(&bot, "tasks").is_err(),
        "a seat nobody can place reads nothing"
    );
}

fn bot_of(w: &W) -> fs_kernel_interfaces::module::Context {
    let caller =
        fs_kernel_interfaces::module::Caller::Connection(fs_kernel_way::Caller::made_up("1", None));
    fs_kernel_interfaces::module::Context::from_connection(caller, Actor::Bot, w.alice.clone())
}

/// S7b a `sees_limits` key above the floor of the code, or zero, is no start (never clamped); the floor itself starts.
#[test]
fn s7b_a_sees_limit_over_the_floor_is_no_start() {
    for (name, limits) in [
        ("s7b1", json!({"hops": 9})),
        ("s7b2", json!({"hops": 8, "scan": 50_001})),
        ("s7b3", json!({"scan": 1_000_000})),
    ] {
        let refused = world_edited("tasks", name, |sheet| sheet["sees_limits"] = limits.clone())
            .err()
            .expect("over the floor is no start");
        assert!(
            refused.contains("host.sheet.sees-bound-over-ceiling"),
            "{refused}"
        );
    }
    world_edited("tasks", "s7b4", |sheet| {
        sheet["sees_limits"] = json!({"hops": 8, "scan": 50_000});
    })
    .expect("the floor itself starts");
}
