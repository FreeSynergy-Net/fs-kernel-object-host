//! S3: a runtime chain of `through` that circles or is longer than the hop floor ends as UNSEEN, never an error and never a hang.
//! Pattern: Conformance rows over `Sees` built by hand (the start check refuses a type-level cycle, so a data cycle needs a rule that
//! only the in-crate maker can build).

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::{By, Envelope, ObjectId, OpenOptions, Store, StoredObject, TursoStore, Write};

use super::{Reader, Sees, SeesLimitOverCeiling, SeesLimits, SeesSource, Session, Through};

fn person() -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new())).unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn store(owner: &PersonRef) -> Arc<dyn Store> {
    let options = OpenOptions::default()
        .with_sensitive_unencrypted()
        .with_owner(owner.clone());
    Arc::new(futures_executor::block_on(TursoStore::open_with(":memory:", options)).unwrap())
}

fn node(owner: &str, next: &[&str]) -> StoredObject {
    let mut envelope = Envelope::new("Node", "n");
    envelope.attributed_to = Some(owner.into());
    let content = serde_json::json!({ "next": next });
    StoredObject::new(envelope, "Node", content)
}

fn put(store: &dyn Store, by: &By, object: &StoredObject) {
    futures_executor::block_on(store.write_by(
        by,
        vec![Write::Put {
            object: object.clone(),
            expect: None,
        }],
    ))
    .unwrap();
}

fn id(o: &StoredObject) -> String {
    format!("urn:uuid:{}", o.envelope.id)
}

fn sees(owner: &PersonRef, limits: SeesLimits) -> Sees {
    let rules: BTreeMap<String, Vec<Box<dyn SeesSource>>> = BTreeMap::from([(
        "Node".to_owned(),
        vec![Box::new(Through::of("next")) as Box<dyn SeesSource>],
    )]);
    Sees::new(rules, &owner.id.canonical()).with_limits(limits)
}

#[test]
fn s3_a_data_cycle_is_unseen_not_an_error() {
    let (me, alice) = (person(), person());
    let store = store(&me);
    let by = By::new("t", me.clone());
    let mut a = node(&me.id.canonical(), &[]);
    let mut b = node(&me.id.canonical(), &[]);
    a.content = serde_json::json!({ "next": [id(&b)] });
    b.content = serde_json::json!({ "next": [id(&a)] });
    put(store.as_ref(), &by, &a);
    put(store.as_ref(), &by, &b);
    let rule = sees(&me, SeesLimits::default());
    let reader = Reader::person_named(&alice.id.canonical());
    let seen =
        futures_executor::block_on(rule.allows(store.as_ref(), &reader, &Session::default(), &a));
    assert!(!seen, "the loop ends at the hop floor as UNSEEN");
}

#[test]
fn s3_the_hop_floor_bounds_a_long_chain_and_a_sheet_cannot_lift_it() {
    let (me, alice) = (person(), person());
    let store = store(&me);
    let by = By::new("t", me.clone());
    let alice_id = alice.id.canonical();
    // n0 -> n1 -> ... -> n9, only the last one is alice's own
    let mut chain: Vec<StoredObject> = Vec::new();
    let mut next = node(&alice_id, &[]);
    put(store.as_ref(), &by, &next);
    chain.push(next.clone());
    for _ in 0..9 {
        next = node(&me.id.canonical(), &[&id(&next)]);
        put(store.as_ref(), &by, &next);
        chain.push(next.clone());
    }
    let head = chain.last().unwrap().clone();
    let reader = Reader::person_named(&alice_id);
    let asked = |hops: usize| {
        let rule = sees(&me, SeesLimits::new(hops, 100).unwrap());
        futures_executor::block_on(rule.allows(store.as_ref(), &reader, &Session::default(), &head))
    };
    assert!(!asked(4), "nine hops are more than four");
    assert!(
        !asked(8),
        "and more than the floor, whatever the sheet asks"
    );
    // a sheet cannot lift the floor: above it, or zero, is refused naming the key, never clamped
    assert_eq!(
        SeesLimits::new(1_000, 100),
        Err(SeesLimitOverCeiling("hops"))
    );
    assert_eq!(SeesLimits::new(0, 100), Err(SeesLimitOverCeiling("hops")));
    assert_eq!(
        SeesLimits::new(4, 50_001),
        Err(SeesLimitOverCeiling("scan"))
    );
    assert_eq!(SeesLimits::new(4, 0), Err(SeesLimitOverCeiling("scan")));
    assert!(SeesLimits::new(8, 50_000).is_ok());
    let near = &chain[2];
    let rule = sees(&me, SeesLimits::new(2, 100).unwrap());
    assert!(
        futures_executor::block_on(rule.allows(store.as_ref(), &reader, &Session::default(), near)),
        "two hops with two allowed"
    );
    let tight = sees(&me, SeesLimits::new(1, 100).unwrap());
    assert!(
        !futures_executor::block_on(tight.allows(
            store.as_ref(),
            &reader,
            &Session::default(),
            near
        )),
        "two hops with one allowed"
    );
}
