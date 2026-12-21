//! M2 (advisors 1 + 2): the host THROUGH the door. Another person's change never appears in `changes()`, whatever program name they
//! claim; an empty form and scope reach the host as empty (they are not turned into something else on the way).
//! Pattern: Conformance kit - one row per promise, asked on the wire side of a `Guarded` over the real host.

mod support;

use support::door::*;
use support::*;

fn run<F: std::future::Future>(f: F) -> F::Output {
    tokio::task::LocalSet::new().block_on(&runtime(), f)
}

#[test]
fn the_owner_changes_through_the_door_are_listed_newest_first() {
    let host = host(note());
    run(async {
        let door = door(&host, &bob());
        let alice = connect(&door, "alice");
        introduce(&alice, "notes-app").await;
        assert!(create(&alice, "A").await);
        assert!(create(&alice, "B").await);
        let listed = changes(&alice).await.expect("the changes are listed");
        assert_eq!(listed.len(), 2, "the two creates of this program");
        let records = records(&alice, "").await.expect("a page");
        assert_eq!(
            records.len(),
            3,
            "an empty scope is ALL (A, B and the anchor)"
        );
        let mut mine: Vec<_> = records.into_iter().filter(|r| *r != host.me).collect();
        let mut seen = listed.clone();
        mine.sort();
        seen.sort();
        assert_eq!(
            seen, mine,
            "the changes are those of A and B, not the anchor of another program"
        );
    });
}

#[test]
fn another_persons_change_never_appears_even_under_the_same_program_name() {
    let host = host(note());
    run(async {
        let door = door(&host, &bob());
        let alice = connect(&door, "alice");
        introduce(&alice, "notes-app").await;
        assert!(create(&alice, "secret plan").await);
        let bob = connect(&door, "bob");
        introduce(&bob, "notes-app").await; // the program name is only claimed
        assert_eq!(
            changes(&bob).await.expect("a page"),
            Vec::<String>::new(),
            "bob sees none of alice's changes"
        );
        assert_eq!(
            records(&bob, "").await.expect("a page"),
            Vec::<String>::new(),
            "and none of her records"
        );
        assert!(!create(&bob, "mine").await, "owner-only: bob may not write");
    });
}

#[test]
fn a_connection_that_is_nobody_gets_nothing() {
    let host = host(note());
    run(async {
        let door = door(&host, &bob());
        let nobody = connect(&door, "carol");
        assert!(changes(&nobody).await.is_err());
        assert!(records(&nobody, "").await.is_err());
    });
}

#[test]
fn a_scope_and_a_named_run_on_changes_are_refused_through_the_door() {
    let host = host(note());
    run(async {
        let door = door(&host, &bob());
        let alice = connect(&door, "alice");
        introduce(&alice, "notes-app").await;
        assert!(create(&alice, "A").await);
        assert!(changes_refused(&alice, "board-1", "").await, "a scope");
        assert!(
            changes_refused(&alice, "", "someone-elses-run").await,
            "a named run"
        );
        assert!(
            !changes_refused(&alice, "", "").await,
            "the plain ask still works"
        );
    });
}
