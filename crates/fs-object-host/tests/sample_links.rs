//! Read-only, required link fields in sample rows (the kinds of a hybrid module): set once by the sample start, never by a door.
//! Pattern: Conformance kit - rows S-a (no impersonation), S-b (only the start), S-c (stays sample).
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_service_shell::ServiceStart as _;
use fs_object_host::reason;
use support::samples::*;

const SET: &str = include_str!("fixtures/modules/chat/samples.toml");
const MESSAGE: (&str, &str) = ("messages", "Message");
const CONVERSATION: (&str, &str) = ("conversations", "Conversation");

fn root(test: &str, set: &str) -> std::path::PathBuf {
    module_root("chat", test, Some(set))
}

fn started_chat(root: &std::path::Path) -> fs_object_host::ObjectHost {
    service_of("chat", root).sample().expect("starts").0
}

fn refused_start(root: &std::path::Path) -> String {
    service_of("chat", root)
        .sample()
        .err()
        .expect("no start")
        .to_string()
}

/// S-a0: the sample set with a read-only, required `author`, `context` and `sent` starts, and shows them.
#[test]
fn s_a0_read_only_link_fields_are_set_once_by_the_start() {
    let parts = started_chat(&root("a0", SET));
    let messages = shown(&parts, "messages@1.0.0");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].plain("sent"), ["2026-12-01T10:00:00Z"]);
    assert!(messages[0].plain("author")[0].starts_with("urn:uuid:"));
}

/// S-a: a sample message "by" a real person (an id, a name that is no sample person) is refused `host.sample.person`.
#[test]
fn s_a_a_sample_never_speaks_for_a_real_person() {
    for who in ["urn:uuid:01900000-0000-7000-8000-0000000000aa", "bob"] {
        let set = SET.replace("author = \"ann\"", &format!("author = \"{who}\""));
        let said = refused_start(&root("a", &set));
        assert!(said.contains(reason::SAMPLE_PERSON), "{who:?}: {said}");
    }
    let nobody = SET.replace("people = [\"ann\"]\n", "");
    assert!(refused_start(&root("a-none", &nobody)).contains(reason::SAMPLE_PERSON));
}

/// S-b: through the door the same row is refused (a plain create names a read-only field); and after a sample start has run in the
/// SAME host object, each read-only field alone is still refused: the once-stored lock does not leak out of the start.
#[test]
fn s_b_a_door_create_cannot_set_the_read_only_fields() {
    let parts = started_chat(&root("b", SET));
    let args = [
        ("body", "Hi"),
        ("context", "urn:uuid:01900000-0000-7000-8000-0000000000c1"),
        ("author", "urn:uuid:01900000-0000-7000-8000-0000000000aa"),
        ("sent", "2026-12-01T10:00:00Z"),
    ];
    let why = word_of(&parts, MESSAGE, "create", None, None, &args).expect_err("refused");
    assert!(why.detail().contains("read-only"), "{}", why.detail());
    for (field, text) in &args[1..] {
        let one = [("body", "Hi"), (field, text)];
        let why = word_of(&parts, MESSAGE, "create", None, None, &one).expect_err("refused");
        assert!(
            why.detail().contains("read-only"),
            "{field}: {}",
            why.detail()
        );
    }
    assert_eq!(
        shown(&parts, "messages@1.0.0").len(),
        1,
        "nothing was added"
    );
}

/// S-c: the rows stay sample rows (never edited, an own write goes to the own layer) and no set means no rows.
#[test]
fn s_c_the_rows_stay_sample_rows() {
    let root = root("c", SET);
    let parts = started_chat(&root);
    let message = shown(&parts, "messages@1.0.0").remove(0);
    let edit = [("body", "Edited")];
    let why = word_of(
        &parts,
        MESSAGE,
        "update",
        Some(&message.id),
        Some(&message.revision),
        &edit,
    )
    .expect_err("refused");
    assert!(why.detail().contains("shipped-layer"), "{}", why.detail());
    word_of(
        &parts,
        CONVERSATION,
        "create",
        None,
        None,
        &[("title", "Mine")],
    )
    .expect("an own record");
    assert_eq!(shown(&parts, "conversations@1.0.0").len(), 2);
    // removing the sample set removes them all
    std::fs::remove_file(root.join("chat/samples.toml")).unwrap();
    let bare = started_chat(&root);
    assert!(shown(&bare, "messages@1.0.0").is_empty());
    assert!(shown(&bare, "conversations@1.0.0").is_empty());
}
