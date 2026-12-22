//! `changes()`: the changes of the asking program, newest first, in pages; a bad cursor, a scope and a form are refused.
//! Pattern: Conformance kit - asked through `ModuleRead` as the wrapper does, over a real store in memory.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, ChangesQuery, CommandFacts, Declaration, ModuleRead, kinds,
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

fn query(cursor: &str, limit: u32) -> ChangesQuery {
    let mut q = ChangesQuery::default();
    q.cursor = cursor.into();
    q.limit = limit;
    q
}

#[test]
fn the_changes_come_newest_first_in_pages() {
    let host = host(note());
    let parts = parts(&host);
    let a = host.created("A").record;
    let b = host.created("B").record;
    let c = host.created("C").record;
    let cx = who(Actor::Person);
    let rt = runtime();
    let first = rt
        .block_on(parts.changes(&cx, query("", 2)))
        .expect("a page");
    assert_eq!(first.changes.len(), 2);
    assert_eq!(first.changes[0].object, c, "the newest first");
    assert_eq!(first.changes[1].object, b);
    assert_eq!(first.next, "2", "more to come");
    let second = rt
        .block_on(parts.changes(&cx, query(&first.next, 2)))
        .expect("the last page");
    // the anchor "me" of the test store was written first, so it is the oldest change
    assert_eq!(second.changes.len(), 2);
    assert_eq!(second.changes[0].object, a);
    assert_eq!(second.changes[1].object, host.me);
    assert_eq!(second.next, "", "the last page has no cursor");
}

#[test]
fn a_bad_cursor_a_named_run_a_scope_and_a_form_are_refused() {
    let host = host(note());
    let parts = parts(&host);
    let cx = who(Actor::Person);
    let rt = runtime();
    let bad = rt.block_on(parts.changes(&cx, query("not-a-number", 0)));
    assert!(bad.expect_err("a bad cursor").is(kinds::BAD_ARGUMENTS));
    let mut scoped = ChangesQuery::default();
    scoped.scope = "board-1".into();
    let refused = rt.block_on(parts.changes(&cx, scoped));
    assert!(refused.expect_err("a scope").is(kinds::UNSUPPORTED));
    let mut named = ChangesQuery::default();
    named.run = "someone-elses-run".into();
    let refused = rt.block_on(parts.changes(&cx, named));
    assert!(refused.expect_err("a named run").is(kinds::UNSUPPORTED));
    let mut formed = ChangesQuery::default();
    formed.form = "notes@1.0".into();
    assert!(rt.block_on(parts.changes(&cx, formed)).is_err());
}

#[test]
fn a_store_with_only_its_anchor_has_one_change_and_no_next_page() {
    let host = host(note());
    let parts = parts(&host);
    let page = runtime()
        .block_on(parts.changes(&who(Actor::Person), query("", 0)))
        .expect("a page");
    assert_eq!(
        page.changes.len(),
        1,
        "only the anchor \"me\" of the test store"
    );
    assert_eq!(page.next, "");
}
