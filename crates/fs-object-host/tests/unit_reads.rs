//! The read helpers of a native word over the unit: `anchor`, `referencing`, `list` and the birth of the anchor `ensure_anchor`.
//! Pattern: Conformance kit - the unit over a real in-memory store; rows U-1 (anchor), U-2 (birth, idempotent), U-3 (referencing and the
//! trash), U-4 (list pages), U-5 (another kind is not the anchor).
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::object::{CheckedName as _, KindName};
use fs_object_host::{HostUnit, Trashed};
use fs_objects::{By, Envelope, ObjectId, Store as _, StoredObject, TursoStore};
use fs_record_words::Fields;
use support::*;

fn kind() -> KindName {
    KindName::parse(TYPE).expect("a kind")
}

fn note_of(title: &str, trashed: bool) -> StoredObject {
    let mut object = StoredObject::new(
        Envelope::new(TYPE, title),
        TYPE,
        serde_json::json!({ "title": [title] }),
    );
    if trashed {
        object.index.insert("trashed".into(), vec!["true".into()]);
    }
    object
}

#[test]
fn u1_the_anchor_is_the_record_of_the_owner_and_only_of_its_kind() {
    let h = host(note());
    let rt = runtime();
    let anchor = rt.block_on(h.unit.anchor(&kind())).unwrap().expect("there");
    assert!(anchor.stored.anchor && !anchor.stored.trashed);
    assert_eq!(anchor.stored.id, h.me);
    assert_eq!(anchor.kind, kind());
    let other = KindName::parse("Other").unwrap();
    assert!(rt.block_on(h.unit.anchor(&other)).unwrap().is_none());
}

#[test]
fn u2_the_anchor_is_born_once_with_the_id_of_the_owner() {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let owner_id = ObjectId::new();
    let unit = HostUnit::new(store, By::new("test", person_of(owner_id)));
    assert!(rt.block_on(unit.anchor(&kind())).unwrap().is_none());
    let fields = Fields::from([("title".to_owned(), vec!["me".to_owned()])]);
    let born = rt.block_on(unit.ensure_anchor(&kind(), &fields)).unwrap();
    assert_eq!(born.stored.id, format!("urn:uuid:{owner_id}"));
    assert!(born.stored.anchor);
    let again = rt.block_on(unit.ensure_anchor(&kind(), &fields)).unwrap();
    assert_eq!(again.stored.revision, born.stored.revision, "idempotent");
}

#[test]
fn u3_referencing_hides_the_trash_unless_asked() {
    let h = host(note());
    let rt = runtime();
    rt.block_on(h.store.put(note_of("alive", false), "test"))
        .unwrap();
    rt.block_on(h.store.put(note_of("alive", true), "test"))
        .unwrap();
    let without = rt
        .block_on(
            h.unit
                .referencing(&kind(), "title", "alive", Trashed::Without),
        )
        .unwrap();
    let with = rt
        .block_on(h.unit.referencing(&kind(), "title", "alive", Trashed::With))
        .unwrap();
    assert_eq!(without.len(), 1);
    assert_eq!(with.len(), 2);
    assert!(with.iter().any(|r| r.stored.trashed));
}

#[test]
fn u4_list_pages_follow_the_cursor_and_skip_the_trash() {
    let h = host(note());
    let rt = runtime();
    for title in ["a", "b", "c"] {
        rt.block_on(h.store.put(note_of(title, false), "test"))
            .unwrap();
    }
    rt.block_on(h.store.put(note_of("gone", true), "test"))
        .unwrap();
    let first = rt.block_on(h.unit.list(&kind(), None, 2)).unwrap();
    assert_eq!(first.records.len(), 2);
    let rest = rt
        .block_on(h.unit.list(&kind(), first.next.as_ref(), 2))
        .unwrap();
    assert_eq!(rest.records.len(), 2, "me + a + b + c = 4 alive");
    assert!(rest.next.is_none());
    assert!(
        rest.records
            .iter()
            .chain(&first.records)
            .all(|r| !r.stored.trashed)
    );
}
