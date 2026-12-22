//! The offers of the host (cut 5a, joint answer): each joined word with the workflow its binding names, locked with the reason the
//! seat's locks give, never a word without a binding. Pattern: Conformance kit - one row per answer of the three.
#![allow(clippy::result_large_err)]

mod support;

use std::collections::BTreeMap;

use fs_kernel_interfaces::object::{CheckedName as _, KindName, OffersScope, OffersSource as _};
use fs_kernel_types::{CommandWord, ObjectName, WorkflowName};
use fs_object_host::{Binding, Bindings, HostOffers, NoLocks, SeatLocks, StaticBindings};
use support::*;

fn word(w: &str) -> CommandWord {
    CommandWord::parse(w).expect("a word")
}

fn workflows() -> StaticBindings {
    let kind = |n: &str| KindName::parse(n).expect("a kind");
    let flow = |w: &str, f: &str| {
        Binding::new(
            kind("Object"),
            word(w),
            WorkflowName::parse(f).expect("a flow"),
        )
    };
    StaticBindings::of(
        Bindings::of(vec![
            flow("create", "object.create.direct"),
            flow("delete", "object.delete.confirmed"),
        ]),
        BTreeMap::from([(kind(TYPE), vec![kind("Object")])]),
    )
}

struct LocksDelete;

impl SeatLocks for LocksDelete {
    fn locked(&self, key: &str) -> Option<ObjectName> {
        (key == format!("{KEY}.delete"))
            .then(|| ObjectName::parse("offers.not-for-you").expect("a name"))
    }
}

async fn ask(locks: &dyn SeatLocks) -> fs_kernel_interfaces::object::Offers {
    let kinds = [hosted(note())];
    let workflows = workflows();
    let source = HostOffers::new(&kinds, &workflows, locks);
    let scope = OffersScope::of_kind(KindName::parse(TYPE).expect("a kind"));
    source.offers(&scope).await.expect("offers")
}

#[tokio::test(flavor = "current_thread")]
async fn a_bound_word_is_offered_with_its_workflow_and_an_unbound_one_is_not_carried() {
    let offers = ask(&NoLocks).await;
    assert_eq!(
        offers
            .workflow_of(&word("create"))
            .map(ToString::to_string)
            .as_deref(),
        Some("object.create.direct")
    );
    assert!(offers.workflow_of(&word("update")).is_none());
    assert!(offers.reason_of(&word("update")).is_none());
}

#[tokio::test(flavor = "current_thread")]
async fn a_word_the_seat_may_not_use_is_locked_with_the_reason_of_its_locks() {
    let offers = ask(&LocksDelete).await;
    assert!(offers.workflow_of(&word("delete")).is_none());
    assert_eq!(
        offers
            .reason_of(&word("delete"))
            .map(ToString::to_string)
            .as_deref(),
        Some("offers.not-for-you")
    );
    assert!(offers.workflow_of(&word("create")).is_some());
}

#[tokio::test(flavor = "current_thread")]
async fn an_unknown_kind_answers_nothing() {
    let kinds = [hosted(note())];
    let workflows = workflows();
    let source = HostOffers::new(&kinds, &workflows, &NoLocks);
    let scope = OffersScope::of_kind(KindName::parse("Elsewhere").expect("a kind"));
    let offers = source.offers(&scope).await.expect("offers");
    assert_eq!(offers.offered().count() + offers.locked().count(), 0);
}
