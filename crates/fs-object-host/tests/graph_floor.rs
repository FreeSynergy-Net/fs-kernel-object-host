//! The graph floor of the kernel object host: no crate of a module is linked, and exactly one `fs-rpc`.
//! Pattern: Conformance kit (a row over the lock of the workspace); the module crate names are DATA (`tests/data/module-crate-names.txt`).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn names_in_lock() -> Vec<String> {
    let lock = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let text = fs::read_to_string(lock).expect("the workspace lock is there");
    text.lines()
        .filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))
        .map(str::to_owned)
        .collect()
}

fn module_prefixes() -> Vec<String> {
    include_str!("data/module-crate-names.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.trim().to_owned())
        .collect()
}

#[test]
fn the_graph_links_no_crate_of_a_module() {
    let names = names_in_lock();
    // positive control: the kernel client of the owner IS in the graph, so this row cannot pass by reading nothing
    assert!(
        names.iter().any(|n| n == "fs-kernel-service-shell"),
        "the lock names no fs-kernel-service-shell: the row reads nothing"
    );
    let prefixes = module_prefixes();
    let found: BTreeSet<&String> = names
        .iter()
        .filter(|n| prefixes.iter().any(|p| n.starts_with(p.as_str())))
        .collect();
    assert!(
        found.is_empty(),
        "a module crate is in the graph: {found:?}"
    );
}

#[test]
fn the_lock_holds_one_fs_rpc() {
    let count = names_in_lock().iter().filter(|n| *n == "fs-rpc").count();
    assert_eq!(count, 1, "the lock holds {count} fs-rpc packages");
}
