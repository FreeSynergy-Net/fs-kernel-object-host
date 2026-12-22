//! The floor of the read path: a field of the basic type `secret` is never shown to a sender that is not a person at their own
//! connection. Pattern: Conformance kit - asked through `ModuleRead::page` as the wrapper does.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, HiddenReason, ModuleRead, PageQuery};
use fs_kernel_types::{BasicType, FieldDescription, TypeDescription};
use fs_object_host::{HostedKind, ObjectHost, declaration_of, shipped_words};
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, TursoStore};
use fs_record_words::ResolvedKind;
use support::*;

fn vault_kind() -> HostedKind {
    let description = TypeDescription::new("Vault", "vaults", "as2:Note", "Vault")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("token", BasicType::Secret));
    HostedKind {
        key: "vault".into(),
        kind: Arc::new(ResolvedKind::new(description)),
        forms: vec!["vaults".into()],
    }
}

#[test]
fn a_secret_field_is_shown_to_a_person_only() {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let id = ObjectId::new();
    let owner = person_of(id);
    let by = By::new("test", owner.clone());
    let mut object = StoredObject::new(
        Envelope::new("Vault", "v"),
        "Vault",
        serde_json::json!({"title": ["Key"], "token": ["s3cret"]}),
    );
    object.envelope.id = id;
    rt.block_on(store.birth(&by, object)).unwrap();
    let parts = ObjectHost::start_open(
        "vault",
        store,
        owner.clone(),
        rights(&owner),
        declaration_of(&[vault_kind()]).expect("a declaration"),
        vec![vault_kind()],
        &shipped_words(),
    )
    .expect("the host starts");
    let seen = |actor: Actor| -> Vec<String> {
        let mut query = PageQuery::default();
        query.form = "vaults".into();
        let page = rt.block_on(parts.page(&who(actor), query)).expect("a page");
        page.records
            .iter()
            .flat_map(|r| r.values.iter().map(|v| v.path.clone()))
            .collect()
    };
    assert!(seen(Actor::Person).iter().any(|n| n == "token"));
    assert!(!seen(Actor::Bot).iter().any(|n| n == "token"));
    assert!(seen(Actor::Bot).iter().any(|n| n == "title"));
}

/// K2: the rule of the host says WHY the field is withheld, so the wrapper can mark it hidden (sensitive) instead of leaving a gap.
#[test]
fn a_secret_field_is_hidden_as_sensitive_from_whoever_is_no_person() {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let id = ObjectId::new();
    let owner = person_of(id);
    let by = By::new("test", owner.clone());
    let mut object = StoredObject::new(
        Envelope::new("Vault", "v"),
        "Vault",
        serde_json::json!({"title": ["Key"], "token": ["s3cret"]}),
    );
    object.envelope.id = id;
    rt.block_on(store.birth(&by, object)).unwrap();
    let parts = ObjectHost::start_open(
        "vault",
        store,
        owner.clone(),
        rights(&owner),
        declaration_of(&[vault_kind()]).expect("a declaration"),
        vec![vault_kind()],
        &shipped_words(),
    )
    .expect("the host starts");
    let record = "urn:uuid:x";
    assert_eq!(
        parts.rules().hidden(&who(Actor::Bot), record, "token"),
        Some(HiddenReason::Sensitive)
    );
    // The named rule (owner-only) may hide for other reasons; the floor itself adds `Sensitive` for a non-person only.
    assert_ne!(
        parts.rules().hidden(&who(Actor::Person), record, "token"),
        Some(HiddenReason::Sensitive)
    );
    assert_ne!(
        parts.rules().hidden(&who(Actor::Bot), record, "title"),
        Some(HiddenReason::Sensitive)
    );
}
