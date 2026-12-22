//! The host as the parts of a module: the declaration and the handlers must agree, a command runs through the core, a page leaves the
//! trash out. Pattern: Conformance kit - asked through `Handled` and `ModuleRead` as the wrapper does.
#![allow(clippy::result_large_err)]

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, CommandFacts, Declaration, ModuleCore, ModuleRead, PageQuery,
};
use fs_kernel_interfaces::object::{CheckedName as _, CommandKey, KindName};
use fs_object_host::{ObjectHost, shipped_words};
use fs_rpc::handled::Handled;
use support::*;

fn parts(host: &Host, declared: Declaration) -> ObjectHost {
    let store: Arc<dyn fs_objects::Store> = host.store.clone();
    ObjectHost::start_open(
        KEY,
        store,
        host.owner.clone(),
        rights(&host.owner),
        declared,
        vec![hosted(note())],
        &shipped_words(),
    )
    .expect("the host starts")
}

fn all_five() -> Declaration {
    let facts = ["create", "update", "delete", "restore", "purge"]
        .map(|word| {
            CommandFacts::new(
                CommandKey::parse(&format!("{KEY}.{word}")).unwrap(),
                KindName::parse(TYPE).unwrap(),
                "Update",
            )
        })
        .to_vec();
    Declaration::of(facts).expect("a declaration")
}

#[test]
fn declared_must_equal_handled() {
    let host = host(note());
    assert!(Handled::new(parts(&host, Declaration::of(Vec::new()).unwrap())).is_err());
    assert!(Handled::new(parts(&host, all_five())).is_ok());
}

#[test]
fn a_command_runs_through_the_core_on_the_store() {
    let host = host(note());
    let core = Handled::new(parts(&host, all_five())).expect("starts");
    let made = runtime()
        .block_on(core.apply(&ask("create").arg("title", "Soup").stamped()))
        .expect("a create");
    assert_eq!(host.stored(&made.record).unwrap().fields["title"], ["Soup"]);
}

#[test]
fn a_page_leaves_out_the_trash() {
    let host = host(note());
    let parts = parts(&host, all_five());
    let keep = host.created("Keep").record;
    let drop = host.created("Drop").record;
    host.run(&ask("delete").on(&drop)).expect("a delete");
    let mut query = PageQuery::default();
    query.form = "notes".into();
    let cx = who(Actor::Person);
    let page = runtime().block_on(parts.page(&cx, query)).expect("a page");
    let ids: Vec<_> = page.records.iter().map(|r| r.id.clone()).collect();
    assert!(ids.contains(&keep) && !ids.contains(&drop));
    let mut unknown = PageQuery::default();
    unknown.form = "nothing".into();
    assert!(runtime().block_on(parts.page(&cx, unknown)).is_err());
}
