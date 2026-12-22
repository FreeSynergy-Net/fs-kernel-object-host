//! M2b: the owner's AI passes `owner` only for sole data, at every hop; the AI actor must be named (invited) otherwise.
//! Pattern: Conformance rows over sheet modules in memory (messaging, tasks).
#![allow(
    clippy::semicolon_if_nothing_returned,
    clippy::map_unwrap_or,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    clippy::similar_names
)]

mod support;

use support::sees::*;

/// M2b the owner's AI passes `owner` only for SOLE data, at every hop: Ann owns the conversation with Bob, Bob writes: Ann's AI sees
/// neither; once the AI actor is invited (participants / stay) it sees both; sole data stays seen; a person is unchanged.
#[test]
fn m2b_an_ai_passes_owner_only_for_sole_data_at_every_hop() {
    let w = world("messaging", "m2b-owner");
    let (ann, bob) = (id_of(&w.alice), id_of(&w.bob));
    let (a, ann_ai) = (cx(&w.alice), ai(&w.alice));
    let talk = w.put(&rec(
        "Conversation",
        &w.alice,
        &[("title", &["with bob"]), ("participants", &[&bob])],
    ));
    w.put(&rec(
        "Membership",
        &w.alice,
        &[
            ("conversation", &[&talk]),
            ("person", &[&bob]),
            ("joinedAt", &["2026-01-01T00:00:00Z"]),
        ],
    ));
    let msg = w.put(&rec(
        "Message",
        &w.bob,
        &[
            ("body", &["hi"]),
            ("context", &[&talk]),
            ("sent", &["2026-01-02T00:00:00Z"]),
        ],
    ));
    let own_msg = w.put(&rec(
        "Message",
        &w.alice,
        &[
            ("body", &["mine"]),
            ("context", &[&talk]),
            ("sent", &["2026-01-03T00:00:00Z"]),
        ],
    ));
    assert!(
        w.sees(&a, "conversations", &talk),
        "Ann (a person) is unchanged: she owns it"
    );
    assert!(w.sees(&a, "messages", &own_msg));
    for (form, id) in [
        ("conversations", &talk),
        ("messages", &msg),
        ("messages", &own_msg),
    ] {
        assert!(
            !w.sees(&ann_ai, form, id),
            "{form}: Ann's AI sees none of the shared data"
        );
        assert!(!w.changed(&ann_ai).contains(id));
    }
    // sole data: a conversation that names nobody else
    let sole = w.put(&rec("Conversation", &w.alice, &[("title", &["notes"])]));
    assert!(w.sees(&ann_ai, "conversations", &sole));
    // invited by the participants: the conversation is seen, and (stay) a message only from the AI actor's own stay on
    let invited = w.put(&rec(
        "Conversation",
        &w.alice,
        &[
            ("title", &["x"]),
            ("participants", &[&bob, "urn:freesynergy:ai:1000"]),
        ],
    ));
    assert!(w.sees(&ann_ai, "conversations", &invited));
    // invited by a stay: it sees the conversation and the messages the stay covers
    w.put(&rec(
        "Membership",
        &w.alice,
        &[
            ("conversation", &[&talk]),
            ("person", &["urn:freesynergy:ai:1000"]),
            ("joinedAt", &["2026-01-01T00:00:00Z"]),
        ],
    ));
    assert!(w.sees(&ann_ai, "conversations", &talk) && w.sees(&ann_ai, "messages", &msg));
    let _ = ann;
}

/// M2b through: a Comment through a task that names Bob is not passed by the owner's AI; named, it is.
#[test]
fn m2b_through_does_not_pass_on_the_owner() {
    let w = world("tasks", "m2b-through");
    let (ann, bob) = (id_of(&w.alice), id_of(&w.bob));
    let task = w.put(&rec(
        "Task",
        &w.alice,
        &[("title", &["t"]), ("assignee", &[&ann, &bob])],
    ));
    let comment = w.put(&rec(
        "Comment",
        &w.alice,
        &[("body", &["b"]), ("task", &[&task])],
    ));
    assert!(w.sees(&cx(&w.alice), "comments", &comment));
    assert!(!w.sees(&ai(&w.alice), "comments", &comment));
    let open = w.put(&rec(
        "Task",
        &w.alice,
        &[("title", &["u"]), ("assignee", &[&ann])],
    ));
    let own = w.put(&rec(
        "Comment",
        &w.alice,
        &[("body", &["b"]), ("task", &[&open])],
    ));
    assert!(
        w.sees(&ai(&w.alice), "comments", &own),
        "sole data through a sole task"
    );
    let invited = w.put(&rec(
        "Task",
        &w.alice,
        &[
            ("title", &["v"]),
            ("assignee", &[&bob, "urn:freesynergy:ai:1000"]),
        ],
    ));
    let c2 = w.put(&rec(
        "Comment",
        &w.alice,
        &[("body", &["b"]), ("task", &[&invited])],
    ));
    assert!(w.sees(&ai(&w.alice), "comments", &c2));
}
