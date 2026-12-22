//! `kit --checkout`: the kit over a user's own checkout. Rows C-1 (a private checkout runs), C-2 (a folder others can write is refused),
//! C-3 (never as root), C-4 (the gate: only the kit builds checkout places; the serving path never does).
//! Pattern: Conformance kit - real files under the test tmp dir; a source scan for the gate.
#![cfg(unix)]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use fs_object_host::{may_run_checkout, run_kit_checkout};
use support::copy_of_module;

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn folder(test: &str) -> PathBuf {
    copy_of_module("tasks", test).join("tasks")
}

/// C-1: the user's own private checkout of a sheet module runs the kit (no root, no system place).
#[test]
fn c1_a_private_checkout_runs_the_kit() {
    let outcome = run_kit_checkout(&folder("c1"));
    assert_eq!(outcome.code(), 0, "{}", outcome.text());
}

/// C-2: a folder, a catalog folder or a file that anybody else may write is not a checkout the kit reads (refused as unreadable, exit 2).
#[test]
fn c2_a_part_others_can_write_is_refused() {
    let root = folder("c2");
    for part in [
        root.clone(),
        root.join("catalog"),
        root.join("catalog/commands.json"),
    ] {
        let old = fs::metadata(&part).unwrap().permissions().mode();
        mode(&part, 0o777);
        let outcome = run_kit_checkout(&root);
        assert_eq!(outcome.code(), 2, "{}: {}", part.display(), outcome.text());
        mode(&part, old & 0o7777);
    }
}

/// C-3: the root user never runs the kit over a checkout (an administrator, or an AI under root, is no owner of a user's folder).
#[test]
fn c3_root_never_runs_it() {
    assert!(!may_run_checkout(true));
    assert!(may_run_checkout(false));
}

/// C-4 (A1 gate): `for_checkout` (the checkout places) is built in ONE place, the kit; the serving path (`HostService::new`, the binary's
/// `serve`) never takes it. A source scan: no file but the definition and `kit/run.rs` names it.
#[test]
fn c4_only_the_kit_builds_checkout_places() {
    fn scan(dir: &Path, hits: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                scan(&path, hits);
            } else if path.extension().is_some_and(|e| e == "rs")
                && fs::read_to_string(&path).unwrap().contains("for_checkout")
            {
                hits.push(path.display().to_string());
            }
        }
    }
    let mut hits = Vec::new();
    scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut hits,
    );
    hits.sort();
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(hits[0].ends_with("src/kit/run.rs"), "{hits:?}");
    assert!(hits[1].ends_with("src/service.rs"), "{hits:?}");
}
