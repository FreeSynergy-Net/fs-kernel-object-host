//! The projection reads of a native: the declared fields only, with the host's own authority; one refusal for everything that is not
//! there; a secret field cannot be listed; the scan ceiling refuses, never cuts. Pattern: Conformance rows over a sheet module in memory.
#![allow(clippy::doc_markdown, clippy::too_many_lines)]

mod support;

use fs_object_host::Match;
use fs_rpc::handled::Parts as _;
use support::runtime;
use support::sees::*;

fn declared(kinds: serde_json::Value) -> impl FnOnce(&mut serde_json::Value) {
    move |sheet| {
        sheet["projections"] = serde_json::json!({ "names": { "kinds": kinds } });
    }
}

fn world_with(test: &str, kinds: serde_json::Value) -> Result<W, String> {
    world_edited("messaging", test, declared(kinds))
}

fn plain() -> serde_json::Value {
    serde_json::json!([{ "kind": "conversations", "fields": ["title"] }])
}

/// A record's declared field leaves, nothing else does, and the asker's `sees` does not decide (the field list does).
#[test]
fn only_the_declared_fields_leave() {
    let w = world_with("proj-get", plain()).expect("starts");
    let c = w.put(&rec(
        "Conversation",
        &w.alice,
        &[("title", &["hello"]), ("participants", &[&id_of(&w.bob)])],
    ));
    // bob is not the owner and may not see it through `sees`; the projection is not bound to that
    let unit = w.parts.unit(&cx(&w.bob));
    let row = runtime()
        .block_on(unit.project_get("names", "conversations", &c))
        .expect("a row");
    assert_eq!(row.fields.keys().collect::<Vec<_>>(), vec!["title"]);
    assert_eq!(row.fields["title"], vec!["hello".to_owned()]);
}

/// Unknown projection, unknown kind, unknown record, a record with no name and a trashed one: ONE refusal.
#[test]
fn everything_that_is_not_there_is_one_refusal() {
    let w = world_with("proj-none", plain()).expect("starts");
    let unit = w.parts.unit(&cx(&w.alice));
    let none = w.put(&rec("Conversation", &w.alice, &[]));
    let c = w.put(&rec("Conversation", &w.alice, &[("title", &["t"])]));
    let said = |r: Result<_, fs_kernel_interfaces::module::Refusal>| {
        r.map(|_: fs_object_host::ProjectedRow| ())
            .err()
            .map(|e| e.detail().to_owned())
    };
    let get = |name: &str, kind: &str, id: &str| {
        said(runtime().block_on(unit.project_get(name, kind, id)))
    };
    assert_eq!(
        get("other", "conversations", &c).as_deref(),
        Some("unknown-record")
    );
    assert_eq!(
        get("names", "memberships", &c).as_deref(),
        Some("unknown-record")
    );
    assert_eq!(
        get(
            "names",
            "conversations",
            "urn:uuid:00000000-0000-0000-0000-000000000000"
        )
        .as_deref(),
        Some("unknown-record")
    );
    assert_eq!(
        get("names", "conversations", &none).as_deref(),
        Some("unknown-record")
    );
    assert_eq!(
        get("names", "conversations", "garbage").as_deref(),
        Some("unknown-record")
    );
    assert!(
        get("names", "conversations", &c).is_none(),
        "the named one is there"
    );
}

/// Find by text over the naming field and by a declared field; paging by the last id; a field not declared is refused.
#[test]
fn find_matches_pages_and_refuses_an_undeclared_field() {
    let w = world_with(
        "proj-find",
        serde_json::json!([{ "kind": "conversations", "fields": ["title", "participants"] }]),
    )
    .expect("starts");
    let ids: Vec<String> = ["Alpha one", "alpha two", "Beta"]
        .iter()
        .map(|t| {
            w.put(&rec(
                "Conversation",
                &w.alice,
                &[("title", &[t]), ("participants", &[&id_of(&w.bob)])],
            ))
        })
        .collect();
    let unit = w.parts.unit(&cx(&w.bob));
    let page = runtime()
        .block_on(unit.project_find(
            "names",
            "conversations",
            &Match::Text("ALPHA".into()),
            None,
            1,
        ))
        .expect("a page");
    assert_eq!(page.rows.len(), 1, "limit 1");
    let next = page.next.clone().expect("more");
    let rest = runtime()
        .block_on(unit.project_find(
            "names",
            "conversations",
            &Match::Text("alpha".into()),
            Some(&next),
            10,
        ))
        .expect("a page");
    assert_eq!(rest.rows.len(), 1);
    assert!(rest.next.is_none());
    let all: Vec<_> = page
        .rows
        .iter()
        .chain(&rest.rows)
        .map(|r| r.id.clone())
        .collect();
    assert!(
        all.iter().all(|i| ids[..2].contains(i)),
        "the two alphas, not beta"
    );
    let by = runtime()
        .block_on(unit.project_find(
            "names",
            "conversations",
            &Match::Field("participants".into(), id_of(&w.bob)),
            None,
            10,
        ))
        .expect("a page");
    assert_eq!(by.rows.len(), 3);
    let refused = runtime()
        .block_on(unit.project_find(
            "names",
            "conversations",
            &Match::Field("secretNote".into(), "x".into()),
            None,
            10,
        ))
        .err()
        .map(|e| e.detail().to_owned());
    assert_eq!(refused.as_deref(), Some("unknown-record"));
}

/// A sheet that lists a secret field, an unknown field or an unknown kind does not start.
#[test]
fn a_bad_shape_is_no_start() {
    for (label, kinds) in [
        (
            "secret",
            serde_json::json!([{ "kind": "messages", "fields": ["secretNote"] }]),
        ),
        (
            "field",
            serde_json::json!([{ "kind": "conversations", "fields": ["nope"] }]),
        ),
        (
            "kind",
            serde_json::json!([{ "kind": "nothing", "fields": ["title"] }]),
        ),
        (
            "twice",
            serde_json::json!([{ "kind": "conversations", "fields": ["title", "title"] }]),
        ),
        ("empty", serde_json::json!([])),
    ] {
        let said = world_with(&format!("proj-bad-{label}"), kinds)
            .err()
            .expect(label);
        assert!(said.contains("host.sheet.projection"), "{label}: {said}");
    }
}

/// A kind with more records than the scan ceiling is refused, never cut: the sheet's `sees_limits.scan` lowers the ceiling.
#[test]
fn a_find_over_the_scan_ceiling_is_refused() {
    let w = world_edited("messaging", "proj-ceiling", |sheet| {
        sheet["projections"] = serde_json::json!({ "names": { "kinds": plain() } });
        sheet["sees_limits"] = serde_json::json!({ "scan": 2 });
    })
    .expect("starts");
    for t in ["a", "b", "c"] {
        w.put(&rec("Conversation", &w.alice, &[("title", &[t])]));
    }
    let unit = w.parts.unit(&cx(&w.alice));
    let refused = runtime()
        .block_on(unit.project_find("names", "conversations", &Match::Text("a".into()), None, 10))
        .err()
        .map(|e| e.detail().to_owned());
    assert_eq!(refused.as_deref(), Some("scan-ceiling"));
}
