//! The binding walk (cut §5a): chain, diamond with the same workflow, two-branch conflict refused, own binding beats the parents'.
//! Pattern: Conformance kit - one row per rule of the walk.
use std::collections::BTreeMap;

use fs_kernel_interfaces::object::{CheckedName as _, KindName};
use fs_kernel_types::{CommandWord, WorkflowName};
use fs_object_host::{Binding, BindingConflict, Bindings};

fn kind(n: &str) -> KindName {
    KindName::parse(n).expect("a kind")
}
fn word() -> CommandWord {
    CommandWord::parse("create").expect("a word")
}
fn flow(n: &str) -> WorkflowName {
    WorkflowName::parse(n).expect("a workflow")
}
fn bind(on: &str, w: &str) -> Binding {
    Binding::new(kind(on), word(), flow(w))
}
fn graph(edges: &[(&str, &[&str])]) -> BTreeMap<KindName, Vec<KindName>> {
    edges
        .iter()
        .map(|(k, p)| (kind(k), p.iter().map(|x| kind(x)).collect()))
        .collect()
}

#[test]
fn a_chain_walks_up_to_the_root_binding() {
    let g = graph(&[("Recipe", &["Work"]), ("Work", &["Object"])]);
    let b = Bindings::of(vec![bind("Object", "object.create.direct")]);
    assert_eq!(
        b.answer(&kind("Recipe"), &word(), &g),
        Ok(Some(flow("object.create.direct")))
    );
}

#[test]
fn an_own_binding_beats_the_parents() {
    let g = graph(&[("Recipe", &["Work"]), ("Work", &["Object"])]);
    let b = Bindings::of(vec![
        bind("Object", "object.create.direct"),
        bind("Work", "work.create.confirmed"),
        bind("Recipe", "recipe.create.own"),
    ]);
    assert_eq!(
        b.answer(&kind("Recipe"), &word(), &g),
        Ok(Some(flow("recipe.create.own")))
    );
    assert_eq!(
        b.answer(&kind("Work"), &word(), &g),
        Ok(Some(flow("work.create.confirmed")))
    );
}

#[test]
fn a_diamond_with_the_same_workflow_is_no_conflict() {
    let g = graph(&[("K", &["A", "B"]), ("A", &["Object"]), ("B", &["Object"])]);
    let b = Bindings::of(vec![bind("A", "same.flow"), bind("B", "same.flow")]);
    assert_eq!(
        b.answer(&kind("K"), &word(), &g),
        Ok(Some(flow("same.flow")))
    );
}

#[test]
fn two_branches_with_different_workflows_are_refused() {
    let g = graph(&[("K", &["A", "B"]), ("A", &["Object"]), ("B", &["Object"])]);
    let b = Bindings::of(vec![
        bind("A", "a.flow"),
        bind("B", "b.flow"),
        bind("Object", "object.create.direct"),
    ]);
    let Err(BindingConflict { workflows, .. }) = b.answer(&kind("K"), &word(), &g) else {
        panic!("a conflict was expected");
    };
    assert_eq!(workflows, vec![flow("a.flow"), flow("b.flow")]);
    // The kind's own binding settles it.
    let own = Bindings::of(vec![
        bind("A", "a.flow"),
        bind("B", "b.flow"),
        bind("K", "k.flow"),
    ]);
    assert_eq!(
        own.answer(&kind("K"), &word(), &g),
        Ok(Some(flow("k.flow")))
    );
}

#[test]
fn nothing_bound_is_none_and_a_cycle_ends() {
    let g = graph(&[("A", &["B"]), ("B", &["A"])]);
    assert_eq!(
        Bindings::default().answer(&kind("A"), &word(), &g),
        Ok(None)
    );
}
