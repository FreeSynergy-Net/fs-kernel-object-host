//! A computed form (`PageSource`): the host routes the form to the source, over the reader-bound unit, for a person only; a form named by
//! a hosted kind or by two sources is no start. Pattern: Conformance rows through `ObjectHost::start_with` and `ModuleRead::page`.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use async_trait::async_trait;
use fs_kernel_interfaces::module::{
    Actor, Declaration, ModuleRead as _, Page, PageQuery, RecordView, Refusal,
};
use fs_kernel_types::CheckedName as _;
use fs_object_host::{HostUnit, Natives, ObjectHost, PageSource, facts_of, shipped_words};
use fs_objects::{By, ObjectId, TursoStore};
use support::*;

struct Named(&'static str);

#[async_trait(?Send)]
impl PageSource for Named {
    fn form(&self) -> &str {
        self.0
    }

    async fn page(&self, _unit: &HostUnit, _query: &PageQuery) -> Result<Page, Refusal> {
        let mut view = RecordView::default();
        view.id = "computed".into();
        let mut page = Page::default();
        page.records.push(view);
        Ok(page)
    }
}

fn started(pages: Vec<Box<dyn PageSource>>) -> Result<ObjectHost, String> {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let mut object = fs_objects::StoredObject::new(
        fs_objects::Envelope::new(TYPE, "me"),
        TYPE,
        serde_json::json!({}),
    );
    object.envelope.id = me;
    rt.block_on(fs_objects::Store::birth(
        store.as_ref(),
        &By::new("test", owner.clone()),
        object,
    ))
    .unwrap();
    let kind = hosted(note_kind());
    let facts = facts_of(&kind).expect("facts");
    ObjectHost::start_with(
        KEY,
        store,
        owner.clone(),
        rights(&owner),
        Declaration::of(facts).expect("a declaration"),
        vec![kind],
        &shipped_words(),
        Natives::none().with_pages(pages),
    )
    .map_err(|p| format!("{} {}", p.says, p.part))
}

fn note_kind() -> fs_record_words::ResolvedKind {
    let mut kind = fs_record_words::ResolvedKind::new(description())
        .naming(fs_kernel_types::PartName::parse("title").unwrap())
        .expect("the field exists");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

fn query(form: &str) -> PageQuery {
    let mut q = PageQuery::default();
    q.form = form.into();
    q
}

/// A person reads the computed form.
#[test]
fn a_person_reads_the_computed_form() {
    let host = started(vec![Box::new(Named("people"))]).expect("starts");
    let page = runtime()
        .block_on(host.page(&who(Actor::Person), query("people")))
        .expect("a page");
    assert_eq!(page.records[0].id, "computed");
}

/// An AI seat, a bot and a module seat are told the form is nobody's.
#[test]
fn nobody_but_a_person_reads_it() {
    let host = started(vec![Box::new(Named("people"))]).expect("starts");
    for (label, cx) in [
        ("an AI", who(Actor::Person).as_ai()),
        ("a bot", who(Actor::Bot)),
    ] {
        let said = runtime()
            .block_on(host.page(&cx, query("people")))
            .err()
            .map(|r| r.detail().to_owned());
        assert_eq!(said.as_deref(), Some("unknown-form"), "{label}");
    }
}

/// A form of a hosted kind is still the kind's, and a form nobody has is still nobody's.
#[test]
fn the_other_forms_are_unchanged() {
    let host = started(vec![Box::new(Named("people"))]).expect("starts");
    let cx = who(Actor::Person);
    assert!(runtime().block_on(host.page(&cx, query("notes"))).is_ok());
    let said = runtime()
        .block_on(host.page(&cx, query("nothing")))
        .err()
        .map(|r| r.detail().to_owned());
    assert_eq!(said.as_deref(), Some("unknown-form"));
}

/// A source whose form a hosted kind lists, or two sources of one form, do not start.
#[test]
fn a_taken_form_is_no_start() {
    assert_eq!(
        started(vec![Box::new(Named("notes"))]).err().as_deref(),
        Some("host.start.form-taken notes")
    );
    assert_eq!(
        started(vec![Box::new(Named("people")), Box::new(Named("people"))])
            .err()
            .as_deref(),
        Some("host.start.form-taken people")
    );
}
