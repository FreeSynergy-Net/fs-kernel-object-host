//! The `ai_access` ceiling: A-1 (never a grant), A-2 (the AI is stamped as the AI), A-3 (stricter only), A-4 (purge person-only), S6 (the
//! owner of an AI-made record is the person it acts for), reads under each value, the secret floor, bots and module seats under every value.
//! Pattern: Conformance rows through the handlers and the read paths of a sheet module in memory.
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

use std::sync::Arc;

use fs_kernel_interfaces::module::Initiator;
use fs_object_host::{AiAccess, FixedLowering, HostService};
use fs_objects::ObjectId;
use support::sees::*;

fn detail(
    r: Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal>,
) -> String {
    r.err()
        .map(|e| e.detail().to_owned())
        .unwrap_or_else(|| "ACCEPTED".into())
}

/// Reads under each value: `no` is NotFound-style (an unknown form), `read` and `write` show the page as the person would minus secrets.
#[test]
fn reads_follow_the_ceiling() {
    let w = world("messaging", "ai-reads");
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
    let a = ai(&w.alice);
    assert!(
        w.sees(&a, "conversations", &c),
        "read: the AI acting for the owner sees it"
    );
    assert!(w.changed(&a).contains(&c), "and the feed hands it over");
    assert!(
        w.page(&a, "memberships").is_err(),
        "no: the form is unknown to it"
    );
    assert!(!w.changed(&a).contains(&m), "no: not in the feed either");
    assert!(
        w.sees(&cx(&w.alice), "memberships", &m),
        "the person is not affected"
    );
}

/// A-1 the ceiling is never a grant: it still has to SEE the record, and it never writes where it may not.
#[test]
fn a1_a_ceiling_grants_nothing() {
    let w = world("tasks", "a1");
    let t = w.put(&rec("Task", &w.alice, &[("title", &["t"])]));
    assert_eq!(
        detail(w.run(&ai(&w.bob), "tasks.update", Some(&t), &[("title", "x")])),
        "unknown-record",
        "ceiling write, but bob's AI does not see it"
    );
    assert!(!w.sees(&ai(&w.bob), "tasks", &t));
    // read ceiling: no write word at all
    let task = w.put(&rec(
        "Task",
        &w.me,
        &[("title", &["t"]), ("assignee", &[&id_of(&w.alice)])],
    ));
    assert_eq!(
        detail(w.run(
            &ai(&w.alice),
            "comments.create",
            None,
            &[("body", "b"), ("task", &task)]
        )),
        "ai-not-allowed"
    );
}

/// A-2 + S6 an AI write is stamped with the AI actor, and the record belongs to the person the AI acts for.
#[test]
fn a2_an_ai_write_is_stamped_as_the_ai_and_owned_by_the_initiator() {
    let w = world("tasks", "a2");
    let mut feed = w.store.subscribe();
    let made = w
        .run(&ai(&w.alice), "tasks.create", None, &[("title", "by ai")])
        .expect("write: an AI creates");
    let stored = w
        .store
        .get(made.record.parse::<ObjectId>().unwrap())
        .await_now();
    assert_eq!(
        stored.envelope.attributed_to.as_deref(),
        Some(id_of(&w.alice).as_str()),
        "S6: the owner is the person"
    );
    let activity = feed.try_recv().expect("the write is logged");
    assert!(
        activity.actor.starts_with("urn:freesynergy:ai:"),
        "A-2: {}",
        activity.actor
    );
    let person = w
        .run(&cx(&w.alice), "tasks.create", None, &[("title", "by me")])
        .expect("a person creates");
    let again = w
        .store
        .get(person.record.parse::<ObjectId>().unwrap())
        .await_now();
    assert_eq!(again.envelope.attributed_to, stored.envelope.attributed_to);
    assert!(
        feed.try_recv()
            .expect("logged")
            .actor
            .starts_with("urn:freesynergy:os-user:")
    );
}

/// A-4 purge is person-only under EVERY value; the reversible words follow the ceiling.
#[test]
fn a4_purge_stays_person_only_under_write() {
    let w = world("tasks", "a4");
    let t = w.put(&rec("Task", &w.alice, &[("title", &["t"])]));
    assert_eq!(
        detail(w.run(&ai(&w.alice), "tasks.purge", Some(&t), &[])),
        "ai-not-allowed"
    );
    assert_ne!(
        detail(w.run(&ai(&w.alice), "tasks.delete", Some(&t), &[])),
        "ai-not-allowed",
        "delete (trash) is reversible, so it follows the ceiling"
    );
    let facts = w.parts_declared("tasks.purge");
    assert!(
        facts.human_only,
        "the declaration says it: a person only, no bot and no run"
    );
}

/// Bots, module seats and what the door could not place are refused under every value (write words and reads).
#[test]
fn bots_and_module_seats_are_refused_under_every_value() {
    let w = world("tasks", "unplaced");
    let t = w.put(&rec("Task", &w.alice, &[("title", &["t"])]));
    let module = cx(&w.alice).started_by(Initiator::Module);
    for key in [
        "tasks.create",
        "tasks.update",
        "comments.create",
        "tasks.purge",
    ] {
        assert_eq!(
            detail(w.run(&module, key, None, &[])),
            "ai-not-allowed",
            "{key}"
        );
    }
    assert!(w.page(&module, "tasks").is_err() && !w.changed(&module).contains(&t));
}

/// A-3 an instance setting may only LOWER the ceiling: sheet write, instance read: an AI write is refused; a "raise" changes nothing.
#[test]
fn a3_an_instance_setting_lowers_and_never_raises() {
    let lowered = lowered_world("a3-low", AiAccess::Read);
    assert_eq!(
        detail(lowered.run(&ai(&lowered.alice), "tasks.create", None, &[("title", "x")])),
        "ai-not-allowed"
    );
    let raised = lowered_world("a3-high", AiAccess::Write);
    assert_eq!(
        detail(raised.run(
            &ai(&raised.alice),
            "comments.create",
            None,
            &[
                ("body", "b"),
                ("task", "urn:uuid:01900000-0000-7000-8000-0000000000aa")
            ]
        )),
        "ai-not-allowed",
        "comments stay at read: a setting never raises the sheet"
    );
    let off = lowered_world("a3-no", AiAccess::No);
    let t = off.put(&rec("Task", &off.alice, &[("title", &["t"])]));
    assert!(
        off.page(&ai(&off.alice), "tasks").is_err() && !off.changed(&ai(&off.alice)).contains(&t)
    );
}

fn lowered_world(test: &str, to: AiAccess) -> W {
    let root = support::copy_of_module("tasks", test);
    let service = HostService::with_places("tasks", root.clone(), support::trusting(&root))
        .unwrap()
        .with_lowering(Arc::new(FixedLowering(to)));
    build(service)
}

/// The secret floor never lifts: an AI under read or write never sees a `secret` field.
#[test]
fn the_secret_floor_holds_for_an_ai() {
    let w = world("messaging", "ai-secret");
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let m = w.put(&rec(
        "Message",
        &w.alice,
        &[
            ("body", &["b"]),
            ("context", &[&c]),
            ("sent", &["2026-01-02T00:00:00Z"]),
            ("secretNote", &["s3cret"]),
        ],
    ));
    let page = w.page(&ai(&w.alice), "messages").expect("write: readable");
    let record = page.records.iter().find(|r| r.id == m).expect("seen");
    assert!(
        record
            .values
            .iter()
            .all(|v| v.path != "secretNote" && v.text != "s3cret")
    );
    let person = w.page(&cx(&w.alice), "messages").unwrap();
    assert!(
        person
            .records
            .iter()
            .any(|r| r.values.iter().any(|v| v.path == "secretNote")),
        "the person does see it"
    );
}
