//! `changes()` kit rows beyond the basics: the page size rules, a cursor past the end, a walk with no gap and no repeat, the kinds
//! and revisions of a change, and the changes of another program.
//! Pattern: Conformance kit - asked through `ModuleRead` as the wrapper does, over a real store in memory.
#![allow(clippy::result_large_err)]

mod support;

use std::collections::HashSet;
use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, ChangeKind, ChangePage, ChangesQuery, Claimed, CommandFacts, Context, Declaration,
    ModuleRead, kinds,
};
use fs_kernel_interfaces::object::{CheckedName as _, CommandKey, KindName};
use fs_object_host::{ObjectHost, shipped_words};
use support::*;

fn parts(host: &Host) -> ObjectHost {
    let store: Arc<dyn fs_objects::Store> = host.store.clone();
    let facts = ["create", "update", "delete", "restore", "purge"]
        .map(|word| {
            CommandFacts::new(
                CommandKey::parse(&format!("{KEY}.{word}")).unwrap(),
                KindName::parse(TYPE).unwrap(),
                "Update",
            )
        })
        .to_vec();
    ObjectHost::start_open(
        KEY,
        store,
        host.owner.clone(),
        rights(&host.owner),
        Declaration::of(facts).unwrap(),
        vec![hosted(note())],
        &shipped_words(),
    )
    .expect("the host starts")
}

fn page(
    parts: &ObjectHost,
    cx: &Context,
    cursor: &str,
    limit: u32,
) -> Result<ChangePage, fs_kernel_interfaces::module::Refusal> {
    let mut q = ChangesQuery::default();
    q.cursor = cursor.into();
    q.limit = limit;
    runtime().block_on(parts.changes(cx, q))
}

#[test]
fn a_limit_above_the_largest_page_is_cut_to_the_largest_page() {
    let host = host(note());
    let parts = parts(&host);
    for n in 0..3 {
        host.created(&format!("N{n}"));
    }
    let all = page(&parts, &who(Actor::Person), "", u32::MAX).expect("a page");
    assert_eq!(
        all.changes.len(),
        4,
        "the anchor and three notes: fewer than the largest page"
    );
    assert_eq!(all.next, "");
}

#[test]
fn a_cursor_past_the_end_is_an_empty_last_page() {
    let host = host(note());
    let parts = parts(&host);
    host.created("A");
    let got = page(&parts, &who(Actor::Person), "99", 10).expect("an empty page, not a refusal");
    assert_eq!(got.changes.len(), 0);
    assert_eq!(got.next, "");
}

#[test]
fn a_negative_or_padded_cursor_is_refused() {
    let host = host(note());
    let parts = parts(&host);
    let cx = who(Actor::Person);
    for bad in ["-1", " 1", "1.5", "0x1"] {
        let err = page(&parts, &cx, bad, 10).expect_err(bad);
        assert!(err.is(kinds::BAD_ARGUMENTS), "{bad}");
    }
}

#[test]
fn a_walk_of_one_change_per_page_meets_every_change_exactly_once() {
    let host = host(note());
    let parts = parts(&host);
    for n in 0..5 {
        host.created(&format!("N{n}"));
    }
    let cx = who(Actor::Person);
    let mut seen = HashSet::new();
    let mut cursor = String::new();
    let mut pages = 0;
    loop {
        let got = page(&parts, &cx, &cursor, 1).expect("a page");
        pages += 1;
        assert!(pages <= 7, "the walk ends");
        for change in &got.changes {
            assert!(seen.insert(change.activity.clone()), "no change twice");
        }
        if got.next.is_empty() {
            break;
        }
        cursor = got.next;
    }
    assert_eq!(seen.len(), 6, "the anchor and five notes");
}

#[test]
fn an_update_and_a_trash_say_what_they_were_and_the_revision_before() {
    let host = host(note());
    let parts = parts(&host);
    let id = host.created("A").record;
    let revision = host.stored(&id).unwrap().revision;
    host.run(&ask("update").on(&id).arg("title", "B").expecting(&revision))
        .expect("an update");
    host.run(&ask("delete").on(&id)).expect("a trash");
    let got = page(&parts, &who(Actor::Person), "", 3).expect("a page");
    let seen: Vec<ChangeKind> = got.changes.iter().map(|c| c.kind).collect();
    // A trash can be restored, so it is an Update of the record; only a purge is a Delete.
    assert_eq!(
        seen,
        [ChangeKind::Update, ChangeKind::Update, ChangeKind::Create],
        "newest first"
    );
    for c in &got.changes {
        assert_eq!(c.object, id);
        assert_eq!(c.undoes, None);
    }
    assert_eq!(got.changes[2].before, "", "a create has no revision before");
    let after: u64 = got.changes[1].revision.parse().unwrap();
    assert_eq!(got.changes[1].before, (after - 1).to_string());
}

#[test]
fn a_purged_record_leaves_no_change_behind() {
    let host = host(note());
    let parts = parts(&host);
    let id = host.created("A").record;
    host.run(&ask("delete").on(&id)).expect("a trash");
    host.run(&ask("purge").on(&id)).expect("a purge");
    let got = page(&parts, &who(Actor::Person), "", 0).expect("a page");
    assert!(
        got.changes.iter().all(|c| c.object != id),
        "forgotten means no trace in the list of changes: {got:?}"
    );
}

#[test]
fn another_program_hears_nothing_of_the_changes_of_this_one() {
    let host = host(note());
    let parts = parts(&host);
    host.created("A");
    let stranger = who(Actor::Person).with_claimed(Claimed::new("org.other.Program", "", ""));
    let got = page(&parts, &stranger, "", 0).expect("a page");
    assert!(
        got.changes.is_empty(),
        "a program reads only its own changes: {got:?}"
    );
}
