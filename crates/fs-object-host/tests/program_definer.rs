//! The program `fs-object-host` never serves the module that defines `me` (the owner circle): it refuses in words and exits 2 before
//! anything is read or opened. Every other module is untouched. Pattern: Conformance rows over the real program and the one list.

use std::process::Command;

use fs_object_host::{definers_of_me, program_refusal};

#[test]
fn the_list_of_definers_is_closed_and_holds_person() {
    assert_eq!(definers_of_me(), ["person"]);
}

#[test]
fn the_definer_is_refused_in_words_and_another_module_is_not() {
    let words = program_refusal("person").expect("person is refused");
    assert!(
        words.contains("defines `me`") && words.contains("own program"),
        "{words}"
    );
    for other in ["memo", "task", "persons", "person-ai", "Person"] {
        assert_eq!(program_refusal(other), None, "{other} is served as before");
    }
}

#[test]
fn the_program_refuses_person_with_the_words_and_exit_2_before_it_reads_anything() {
    let out = Command::new(env!("CARGO_BIN_EXE_fs-object-host"))
        .args([
            "--module",
            "person",
            "--modules",
            "/nonexistent-modules-folder",
        ])
        .output()
        .expect("the program runs");
    assert_eq!(out.status.code(), Some(2));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("defines `me`"), "{said}");
    assert!(
        !said.contains("--module <name>"),
        "not the usage line: {said}"
    );
}
