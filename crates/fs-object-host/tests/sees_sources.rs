//! The sources of `sees`, one row each: owner, via, through, group, stay (with the window), self, shipped, and "no key = owner only".
//! Pattern: Conformance rows over a sheet module started in memory (messaging, tasks, memo), records put as the natives would put them.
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

use support::sees::*;

const JOIN: &str = "2026-01-10T00:00:00Z";
const LEFT: &str = "2026-01-20T00:00:00Z";

fn conv(w: &W, participants: &[&str]) -> String {
    w.put(&rec(
        "Conversation",
        &w.me,
        &[("title", &["t"]), ("participants", participants)],
    ))
}

/// SRC-1 owner: the owner always sees; nobody else on the strength of that.
#[test]
fn src1_the_owner_sees_and_a_stranger_does_not() {
    let w = world("messaging", "src1");
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["mine"])]));
    assert!(w.sees(&cx(&w.alice), "conversations", &c));
    assert!(w.got(&cx(&w.alice), "conversations", &c));
    assert!(!w.sees(&cx(&w.bob), "conversations", &c));
    assert!(!w.got(&cx(&w.bob), "conversations", &c));
}

/// SRC-2 via: the people a reference field names see; the others get NotFound/absent and the count does not move.
#[test]
fn src2_via_participants_see_and_the_count_does_not_leak() {
    let w = world("messaging", "src2");
    let before = w.total(&cx(&w.bob), "conversations");
    let c = conv(&w, &[&id_of(&w.alice)]);
    assert!(w.sees(&cx(&w.alice), "conversations", &c));
    assert!(!w.sees(&cx(&w.bob), "conversations", &c));
    assert_eq!(w.total(&cx(&w.bob), "conversations"), before);
    assert!(w.changed(&cx(&w.alice)).contains(&c));
    assert!(!w.changed(&cx(&w.bob)).contains(&c));
}

/// SRC-3 through: a Comment sees what its Task sees; a comment whose task is gone is seen by nobody but its owner.
#[test]
fn src3_through_follows_the_rule_of_the_record_it_points_at() {
    let w = world("tasks", "src3");
    let task = w.put(&rec(
        "Task",
        &w.me,
        &[("title", &["t"]), ("assignee", &[&id_of(&w.alice)])],
    ));
    let comment = w.put(&rec(
        "Comment",
        &w.me,
        &[("body", &["b"]), ("task", &[&task])],
    ));
    let orphan = w.put(&rec(
        "Comment",
        &w.me,
        &[
            ("body", &["b"]),
            (
                "task",
                &[&format!("urn:uuid:{}", fs_objects::ObjectId::new())],
            ),
        ],
    ));
    assert!(w.sees(&cx(&w.alice), "comments", &comment));
    assert!(!w.sees(&cx(&w.bob), "comments", &comment));
    assert!(!w.sees(&cx(&w.alice), "comments", &orphan));
}

/// SRC-4 group (S4): a member sees through the group port; an AI acting for the member does NOT count as a member.
#[test]
fn src4_group_members_see_and_an_ai_is_never_a_member() {
    let w = world("tasks", "src4");
    let task = w.put(&rec(
        "Task",
        &w.me,
        &[("title", &["t"]), ("team", &[&w.group])],
    ));
    assert!(w.sees(&cx(&w.alice), "tasks", &task));
    assert!(!w.sees(&cx(&w.bob), "tasks", &task));
    assert!(
        !w.sees(&ai(&w.alice), "tasks", &task),
        "AI status never counts as a group member"
    );
}

/// SRC-5 stay window: before the join not seen, after it seen, shared history lifts the start, a closed stay ends at `leftAt`.
#[test]
fn src5_a_message_is_seen_from_the_join_on_and_until_the_leave() {
    let w = world("messaging", "src5");
    let c = conv(&w, &[]);
    let alice = id_of(&w.alice);
    let join = |shared: &str, left: &[&str]| {
        w.put(&rec(
            "Membership",
            &w.me,
            &[
                ("conversation", &[&c]),
                ("person", &[&alice]),
                ("joinedAt", &[JOIN]),
                ("leftAt", left),
                ("sharedHistory", &[shared]),
            ],
        ))
    };
    let msg = |sent: &str| {
        w.put(&rec(
            "Message",
            &w.me,
            &[("body", &["b"]), ("context", &[&c]), ("sent", &[sent])],
        ))
    };
    let (early, mid, late) = (
        msg("2026-01-05T00:00:00Z"),
        msg("2026-01-15T00:00:00Z"),
        msg("2026-01-25T00:00:00Z"),
    );
    let a = cx(&w.alice);
    join("false", &[]);
    assert!(!w.sees(&a, "messages", &early), "before the join");
    assert!(w.sees(&a, "messages", &mid) && w.sees(&a, "messages", &late));
    assert!(!w.changed(&a).contains(&early), "also not through the feed");
    assert!(!w.sees(&cx(&w.bob), "messages", &mid), "a non-participant");
}

/// SRC-5b shared history lifts the start; SRC-5c a closed stay ends at leftAt; SRC-5d a rejoin: the union, never only the last.
#[test]
fn src5b_shared_history_a_closed_stay_and_the_rejoin() {
    let w = world("messaging", "src5b");
    let c = conv(&w, &[]);
    let alice = id_of(&w.alice);
    let stay = |from: &str, left: &[&str], shared: &str| {
        w.put(&rec(
            "Membership",
            &w.me,
            &[
                ("conversation", &[&c]),
                ("person", &[&alice]),
                ("joinedAt", &[from]),
                ("leftAt", left),
                ("sharedHistory", &[shared]),
            ],
        ))
    };
    let msg = |sent: &str| {
        w.put(&rec(
            "Message",
            &w.me,
            &[("body", &["b"]), ("context", &[&c]), ("sent", &[sent])],
        ))
    };
    let (early, inside, gap, again, after) = (
        msg("2026-01-05T00:00:00Z"),
        msg("2026-01-12T00:00:00Z"),
        msg("2026-01-22T00:00:00Z"),
        msg("2026-02-05T00:00:00Z"),
        msg("2026-03-01T00:00:00Z"),
    );
    let a = cx(&w.alice);
    stay(JOIN, &[LEFT], "false");
    assert!(w.sees(&a, "messages", &inside));
    assert!(
        !w.sees(&a, "messages", &early) && !w.sees(&a, "messages", &gap),
        "a closed stay sees exactly its window"
    );
    stay("2026-02-01T00:00:00Z", &[], "false");
    assert!(
        w.sees(&a, "messages", &inside),
        "the first window still counts: the union of ALL windows"
    );
    assert!(w.sees(&a, "messages", &again) && w.sees(&a, "messages", &after));
    assert!(
        !w.sees(&a, "messages", &gap),
        "the gap between the stays stays hidden"
    );
    assert!(!w.sees(&a, "messages", &early));
    stay("2026-02-01T00:00:00Z", &[], "true");
    assert!(
        w.sees(&a, "messages", &gap) && w.sees(&a, "messages", &early),
        "sharedHistory lifts the start"
    );
}

/// SRC-5e a closed stay with sharedHistory still ends at leftAt (history lifts the start, not the end).
#[test]
fn src5e_shared_history_does_not_lift_the_end() {
    let w = world("messaging", "src5e");
    let c = conv(&w, &[]);
    w.put(&rec(
        "Membership",
        &w.me,
        &[
            ("conversation", &[&c]),
            ("person", &[&id_of(&w.alice)]),
            ("joinedAt", &[JOIN]),
            ("leftAt", &[LEFT]),
            ("sharedHistory", &["true"]),
        ],
    ));
    let msg = |sent: &str| {
        w.put(&rec(
            "Message",
            &w.me,
            &[("body", &["b"]), ("context", &[&c]), ("sent", &[sent])],
        ))
    };
    let (before, after) = (msg("2026-01-02T00:00:00Z"), msg("2026-02-01T00:00:00Z"));
    assert!(w.sees(&cx(&w.alice), "messages", &before));
    assert!(!w.sees(&cx(&w.alice), "messages", &after));
}

/// SRC-6 self: the reader and nobody else (the owner of the record is the reader).
#[test]
fn src6_a_read_mark_is_seen_by_its_reader_only() {
    let w = world("messaging", "src6");
    let mark = w.put(&rec(
        "ReadMark",
        &w.alice,
        &[("reader", &[&id_of(&w.alice)])],
    ));
    assert!(w.sees(&cx(&w.alice), "read-marks", &mark));
    assert!(!w.sees(&cx(&w.bob), "read-marks", &mark));
    assert!(
        !w.sees(&cx(&w.me), "read-marks", &mark),
        "not even the owner of the store"
    );
}

/// SRC-7 shipped (S8): the sample layer is seen by every person; a kind without the source does not show it.
#[test]
fn src7_shipped_rows_are_seen_by_every_person() {
    let w = world("tasks", "src7");
    let mut shipped = rec("CatalogEntry", &w.me, &[("title", &["s"])]);
    shipped
        .index
        .insert("shelf.layer".into(), vec!["sample".into()]);
    let id = w.put(&shipped);
    assert!(
        w.sees(&cx(&w.alice), "catalog-entries", &id)
            && w.sees(&cx(&w.bob), "catalog-entries", &id)
    );
    let mut other = rec("Task", &w.me, &[("title", &["s"])]);
    other
        .index
        .insert("shelf.layer".into(), vec!["sample".into()]);
    assert!(
        !w.sees(&cx(&w.alice), "tasks", &w.put(&other)),
        "a kind without `shipped` shows no sample row"
    );
}

/// SRC-7b (Advisor3): `shipped = true` lets everyone see ONLY records of the shipped or sample layer; a record a person made
/// (no layer, or a layer that is not shipped) stays owner only, even on a kind that names the source.
#[test]
fn src7b_shipped_never_shows_a_record_that_is_not_shipped() {
    let w = world("tasks", "src7b");
    let plain = w.put(&rec("CatalogEntry", &w.me, &[("title", &["p"])]));
    let mut own_layer = rec("CatalogEntry", &w.me, &[("title", &["o"])]);
    own_layer
        .index
        .insert("shelf.layer".into(), vec!["own".into()]);
    let own = w.put(&own_layer);
    for id in [&plain, &own] {
        assert!(
            !w.sees(&cx(&w.alice), "catalog-entries", id)
                && !w.sees(&cx(&w.bob), "catalog-entries", id),
            "a record that is not shipped is not seen through `shipped`"
        );
    }
}

/// SRC-8 no `sees` key = owner only (fail closed), also for a person who has the kind's read right.
#[test]
fn src8_a_kind_without_a_key_is_owner_only() {
    let w = world("memo", "src8");
    let id = w.put(&rec("Recipe", &w.alice, &[("title", &["r"])]));
    assert!(w.got(&cx(&w.alice), "recipes", &id));
    assert!(!w.got(&cx(&w.bob), "recipes", &id));
}

/// W-1 via one level into an owned part: the player of a seat sees the match.
#[test]
fn w1_via_goes_one_level_into_an_owned_part() {
    let w = world("games", "w1");
    let seat = w.put(&rec("MatchSeat", &w.me, &[("player", &[&id_of(&w.alice)])]));
    let m = w.put(&rec(
        "Match",
        &w.me,
        &[("title", &["m"]), ("seats", &[&seat])],
    ));
    assert!(w.sees(&cx(&w.alice), "matches", &m));
    assert!(!w.sees(&cx(&w.bob), "matches", &m));
}
