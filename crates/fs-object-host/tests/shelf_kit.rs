//! Conformance rows of the shelf: what every `RecordShelf` / `ShippedShelf` must keep, run here against the store adapter.
//! Pattern: Conformance kit - each row is one rule, asked through `shelf_rows!`-free plain functions over a `dyn` shelf pair.
#![allow(clippy::result_large_err)]

mod support;

use std::marker::PhantomData;
use std::sync::Arc;

use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_object_host::{
    HostUnit, Layer, RecordName, RecordShelf, ShippedShelf, Source, StoreShelf, WordHandler,
};
use fs_objects::{By, Query, Store};
use fs_record_words::{Fields, RecordUnit as _, Write, WriteKind};
use support::*;

fn fields(pairs: &[(&str, &str)]) -> Fields {
    pairs
        .iter()
        .map(|(n, v)| ((*n).to_owned(), vec![(*v).to_owned()]))
        .collect()
}

struct Rig {
    host: Host,
    shelf: StoreShelf,
    kind: KindName,
    name: RecordName,
}

fn rig() -> Rig {
    let host = host(note());
    let by = By::new("install", host.owner.clone());
    let store: Arc<dyn Store> = host.store.clone();
    Rig {
        shelf: StoreShelf::new(store, by),
        kind: KindName::parse(TYPE).unwrap(),
        name: RecordName::parse("install-package").unwrap(),
        host,
    }
}

fn run<T>(f: impl std::future::Future<Output = T>) -> T {
    runtime().block_on(f)
}

#[test]
fn unique_kind_name_layer_one_row_each() {
    let r = rig();
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "a")])))
    .unwrap();
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "b")])))
    .unwrap();
    run(r.shelf.put_own(&r.kind, &r.name, fields(&[("title", "c")]))).unwrap();
    run(r.shelf.put_own(&r.kind, &r.name, fields(&[("title", "d")]))).unwrap();
    let rows = run(r.host.store.query(
        &Query::new()
            .of_type(TYPE)
            .with_index("shelf.name", "install-package"),
    ))
    .unwrap();
    assert_eq!(rows.len(), 2, "one shipped row and one own row, never more");
    let record = run(r.shelf.get(&r.kind, &r.name)).unwrap().unwrap();
    assert_eq!(record.layer(Layer::Shipped)["title"], ["b"]);
    assert_eq!(record.layer(Layer::Own)["title"], ["d"]);
    assert_eq!(
        run(r.shelf.names(&r.kind)).unwrap(),
        std::slice::from_ref(&r.name),
        "one name, once"
    );
}

#[test]
fn put_own_and_put_shipped_write_their_own_layer_only() {
    let r = rig();
    run(r
        .shelf
        .put_own(&r.kind, &r.name, fields(&[("title", "mine")])))
    .unwrap();
    let only_own = run(r.shelf.get(&r.kind, &r.name)).unwrap().unwrap();
    assert!(only_own.layer(Layer::Shipped).is_empty());
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "theirs")])))
    .unwrap();
    let both = run(r.shelf.get(&r.kind, &r.name)).unwrap().unwrap();
    assert_eq!(
        both.layer(Layer::Own)["title"],
        ["mine"],
        "put_shipped keeps the own layer"
    );
    assert_eq!(both.resolve()["title"].source(), Source::Own);
}

#[test]
fn an_empty_own_write_returns_the_record_to_what_is_shipped() {
    let r = rig();
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "s")])))
    .unwrap();
    run(r.shelf.put_own(&r.kind, &r.name, fields(&[("title", "o")]))).unwrap();
    run(r.shelf.put_own(&r.kind, &r.name, Fields::new())).unwrap();
    assert!(
        run(r.shelf.get(&r.kind, &r.name))
            .unwrap()
            .unwrap()
            .is_as_shipped()
    );
}

#[test]
fn remove_shipped_leaves_own_and_the_orphan_shows() {
    let r = rig();
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "s"), ("note", "n")])))
    .unwrap();
    run(r
        .shelf
        .put_own(&r.kind, &r.name, fields(&[("title", "mine")])))
    .unwrap();
    run(r.shelf.remove_shipped(&r.kind, &r.name)).unwrap();
    let orphan = run(r.shelf.get(&r.kind, &r.name))
        .unwrap()
        .expect("shown, not dropped");
    assert!(orphan.layer(Layer::Shipped).is_empty());
    assert_eq!(orphan.resolve()["title"].source(), Source::Own);
    assert!(!orphan.resolve().contains_key("note"));
    assert_eq!(
        run(r.shelf.names(&r.kind)).unwrap(),
        std::slice::from_ref(&r.name)
    );
}

#[test]
fn removing_a_record_that_is_not_shipped_is_a_typed_refusal() {
    let r = rig();
    let nothing = run(r.shelf.remove_shipped(&r.kind, &r.name)).expect_err("refused");
    assert_eq!(nothing.status().code(), 404);
    run(r
        .shelf
        .put_own(&r.kind, &r.name, fields(&[("title", "mine")])))
    .unwrap();
    let own_only = run(r.shelf.remove_shipped(&r.kind, &r.name)).expect_err("refused");
    assert!(own_only.detail().contains("not-shipped"));
    assert!(
        run(r.shelf.get(&r.kind, &r.name)).unwrap().is_some(),
        "own is untouched"
    );
}

#[test]
fn removing_the_last_layer_leaves_no_name() {
    let r = rig();
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "s")])))
    .unwrap();
    run(r.shelf.remove_shipped(&r.kind, &r.name)).unwrap();
    assert!(run(r.shelf.get(&r.kind, &r.name)).unwrap().is_none());
    assert_eq!(
        run(r.shelf.names(&r.kind)).unwrap(),
        Vec::<RecordName>::new()
    );
}

#[test]
fn the_layer_is_read_only_for_door_words() {
    let r = rig();
    let scoped = r.host.unit.scoped(&note());
    let named = fields(&[("title", "x"), ("shelf.layer", "shipped")]);
    let create = run(scoped.write(vec![Write::create(named.clone())])).expect_err("refused");
    assert!(create.detail().contains("layer-read-only"));
    // the door's own record may not be changed to name it either
    let id = r.host.created("Soup").record;
    let rev = r.host.stored(&id).expect("the record").revision;
    let edit = Write::on(&id, &rev, WriteKind::Update(named));
    let update = run(scoped.write(vec![edit])).expect_err("refused");
    assert!(update.detail().contains("layer-read-only"));
}

#[test]
fn a_door_word_cannot_write_a_shipped_row() {
    let r = rig();
    run(r
        .shelf
        .put_shipped(&r.kind, &r.name, fields(&[("title", "s")])))
    .unwrap();
    let rows = run(r.host.store.query(
        &Query::new()
            .of_type(TYPE)
            .with_index("shelf.layer", "shipped"),
    ))
    .unwrap();
    let id = format!("urn:uuid:{}", rows[0].envelope.id);
    let rev = rows[0].rev.to_string();
    let scoped = r.host.unit.scoped(&note());
    for kind in [
        WriteKind::Update(fields(&[("title", "hacked")])),
        WriteKind::Remove,
    ] {
        let refused = run(scoped.write(vec![Write::on(&id, &rev, kind)])).expect_err("refused");
        assert_eq!(refused.status().code(), 403);
    }
    assert_eq!(
        run(r.shelf.get(&r.kind, &r.name))
            .unwrap()
            .unwrap()
            .layer(Layer::Shipped)["title"],
        ["s"]
    );
}

/// Compile-time probe: `IS` is true only for a type that implements `ShippedShelf`.
struct Probe<T>(PhantomData<T>);
trait Not {
    const IS: bool = false;
}
impl<T> Not for Probe<T> {}
impl<T: ShippedShelf> Probe<T> {
    const IS: bool = true;
}

#[test]
fn no_door_object_holds_the_shipped_port() {
    let (port, unit, handler) = (
        Probe::<StoreShelf>::IS,
        Probe::<HostUnit>::IS,
        Probe::<WordHandler>::IS,
    );
    assert!(port, "the probe sees the port");
    assert!(!unit, "the unit of the words has no shipped port");
    assert!(!handler, "no handler of a word has it");
}

#[test]
fn a_record_name_refuses_unicode_format_characters() {
    for bad in [
        "a\u{202E}b",
        "a\u{200B}b",
        "\u{FEFF}a",
        "a\u{2066}b",
        "soft\u{00AD}hyphen",
        "tag\u{E0041}",
    ] {
        assert!(RecordName::parse(bad).is_err(), "{bad:?} passed");
    }
    assert!(
        RecordName::parse("café-ß-名前").is_ok(),
        "letters of every script stay"
    );
}
