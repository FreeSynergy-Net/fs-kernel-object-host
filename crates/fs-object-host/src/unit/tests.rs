//! The one row that needs the private state of the unit: a poisoned `dropped` lock refuses the purge (fail closed).
//!
//! Pattern: Guard - a lock that cannot be read refuses the purge, never an empty list.
//! Deviation: none.
use super::*;

#[test]
fn a_poisoned_dropped_lock_refuses_the_purge() {
    let store: Arc<dyn Store> = Arc::new(
        futures_executor::block_on(fs_objects::TursoStore::open_in_memory()).expect("a store"),
    );
    let by = By::new(
        "test",
        fs_kernel_types::PersonRef {
            id: fs_kernel_types::Reference::parse(&format!("urn:uuid:{}", ObjectId::new()))
                .unwrap(),
            art: fs_kernel_types::PersonArt::Person,
            abzug: None,
        },
    );
    let kind = ResolvedKind::new(fs_kernel_types::TypeDescription::new(
        "Note", "notes", "as2:Note", "Note",
    ));
    let unit = HostUnit::new(store, by).scoped(&kind);
    let id = record_id(ObjectId::new());
    unit.removed.lock().unwrap().insert(id.clone());
    let held = Arc::clone(&unit.dropped);
    let _ = std::thread::spawn(move || {
        let _guard = held.lock().unwrap();
        panic!("poison the lock");
    })
    .join();
    let refused = futures_executor::block_on(RecordUnit::purge(&unit, &id))
        .expect_err("the purge is refused, nothing is purged");
    assert_eq!(refused.status().code(), 500);
}
