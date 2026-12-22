//! The read helpers of a native word obey the `ai_access` ceiling of the kind they read (Advisor1/Advisor3 must): an AI-started native
//! reads nothing of a kind under `no`, records of a kind under `read`; a person reads both. `anchor` asks the same `may_read_kind` as
//! `list` and `referencing`; its own row is open: a self-owned record can only be born once on a fresh store, so a policed world cannot
//! hold one (card).
//! Pattern: Conformance rows over the `messaging` sheet module started in memory (Conversation: read, Membership: no).
#![allow(clippy::result_large_err, clippy::similar_names)]

mod support;

use fs_kernel_interfaces::object::{CheckedName as _, KindName};
use fs_object_host::Trashed;
use fs_rpc::handled::Parts as _;
use support::runtime;
use support::sees::*;

fn kind(name: &str) -> KindName {
    KindName::parse(name).expect("a kind")
}

#[test]
fn a_native_of_an_ai_reads_only_the_kinds_the_ceiling_opens() {
    let w = world("messaging", "unit-reads-ceiling");
    let rt = runtime();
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
    let person = w.parts.unit(&cx(&w.alice));
    let ai = w.parts.unit(&ai(&w.alice));
    let (conversation, membership) = (kind("Conversation"), kind("Membership"));
    let listed = |unit: &fs_object_host::HostUnit, kind: &KindName| {
        rt.block_on(unit.list(kind, None, 50))
            .unwrap()
            .records
            .len()
    };
    // a person reads both
    assert_eq!(listed(&person, &conversation), 1);
    assert_eq!(listed(&person, &membership), 1);
    // an AI: Conversation is `read`, Membership is `no`
    assert_eq!(listed(&ai, &conversation), 1, "read: records");
    assert_eq!(listed(&ai, &membership), 0, "no: nothing");
    let by_ref = |unit: &fs_object_host::HostUnit, kind: &KindName, field: &str, to: &str| {
        rt.block_on(unit.referencing(kind, field, to, Trashed::With))
            .unwrap()
            .len()
    };
    assert_eq!(by_ref(&person, &membership, "conversation", &c), 1);
    assert_eq!(
        by_ref(&ai, &membership, "conversation", &c),
        0,
        "no: nothing"
    );
    let _ = m;
}
