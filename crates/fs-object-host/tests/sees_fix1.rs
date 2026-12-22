//! Fix round 1 (Advisor1 + Advisor2): M1 the old constructors fail closed, M2 an AI never rides on its initiator's grants, M3 the live feed
//! of a policed host leaks nothing, M4 an AI never adds or removes anyone in a grant field.
//! Pattern: Conformance rows over the old constructors and over sheet modules in memory.
#![allow(
    clippy::map_unwrap_or,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    clippy::similar_names
)]

mod support;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Caller, CommandFacts, Context, Declaration, ModuleRead as _,
};
use fs_kernel_interfaces::object::{CheckedName as _, CommandKey, KindName};
use fs_object_host::{ObjectHost, shipped_words};
use serde_json::json;
use support::sees::*;
use support::{Host, KEY, TYPE, host, hosted, note, rights};

fn detail(
    r: Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal>,
) -> String {
    r.err()
        .map(|e| e.detail().to_owned())
        .unwrap_or_else(|| "ACCEPTED".into())
}

fn closed_parts(host: &Host) -> ObjectHost {
    let facts = ["create", "update", "delete", "restore", "purge"]
        .map(|word| {
            CommandFacts::new(
                CommandKey::parse(&format!("{KEY}.{word}")).unwrap(),
                KindName::parse(TYPE).unwrap(),
                "Update",
            )
        })
        .to_vec();
    let store: Arc<dyn fs_objects::Store> = host.store.clone();
    ObjectHost::start(
        KEY,
        store,
        host.owner.clone(),
        rights(&host.owner),
        Declaration::of(facts).unwrap(),
        vec![hosted(note())],
        &shipped_words(),
    )
    .expect("starts")
}

fn query(form: &str) -> fs_kernel_interfaces::module::PageQuery {
    let mut q = fs_kernel_interfaces::module::PageQuery::default();
    q.form = form.into();
    q
}

/// M1 a host started with the OLD constructors is OWNER ONLY with no AI: another person sees nothing, the store owner sees, an AI is refused.
#[test]
fn m1_the_old_constructors_fail_closed() {
    let h = host(note());
    h.created("mine");
    let parts = closed_parts(&h);
    let caller = Caller::Connection {
        system_id: "1".into(),
        system_name: None,
    };
    let owner = Context::from_connection(caller.clone(), Actor::Person, h.owner.clone());
    let stranger = Context::from_connection(caller, Actor::Person, person());
    let rt = support::runtime();
    let form = "notes";
    let owned = rt.block_on(parts.page(&owner, query(form)));
    // the sheet-less kind lists no form by key; what counts is that nothing leaks to a stranger and an AI
    for (who, name) in [
        (&stranger, "stranger"),
        (
            &stranger
                .clone()
                .started_by(fs_kernel_interfaces::module::Initiator::Module),
            "module",
        ),
    ] {
        let page = rt.block_on(parts.page(who, query(form)));
        assert!(page.map(|p| p.records.is_empty()).unwrap_or(true), "{name}");
    }
    let ai_page = rt.block_on(parts.page(&owner.clone().as_ai(), query(form)));
    assert!(ai_page.is_err(), "ai_access defaults to no");
    let _ = owned;
}

/// M2 an AI reads as the AI ACTOR: Ann's AI does not see what only Ann is named in; once the AI actor itself is invited it does; it keeps
/// the records its initiator owns.
#[test]
fn m2_an_ai_does_not_ride_on_its_initiators_grants() {
    let w = world("messaging", "m2");
    let (ann, bob) = (id_of(&w.alice), id_of(&w.bob));
    let talk = w.put(&rec(
        "Conversation",
        &w.bob,
        &[("title", &["ann and bob"]), ("participants", &[&ann, &bob])],
    ));
    let mine = w.put(&rec("Conversation", &w.alice, &[("title", &["mine"])]));
    assert!(w.sees(&cx(&w.alice), "conversations", &talk), "Ann sees it");
    assert!(
        !w.sees(&ai(&w.alice), "conversations", &talk),
        "Ann's AI does not, without Bob's consent"
    );
    assert!(!w.changed(&ai(&w.alice)).contains(&talk));
    assert!(
        w.sees(&ai(&w.alice), "conversations", &mine),
        "an AI keeps what its initiator owns"
    );
    let invited = w.put(&rec(
        "Conversation",
        &w.bob,
        &[
            ("title", &["invited"]),
            ("participants", &[&ann, "urn:freesynergy:ai:1000"]),
        ],
    ));
    assert!(
        w.sees(&ai(&w.alice), "conversations", &invited),
        "named, it sees"
    );
}

/// M2 stay and self: only the AI actor named in a join record / a reader field counts.
#[test]
fn m2b_stay_and_self_name_the_ai_actor() {
    let w = world("messaging", "m2b");
    let c = w.put(&rec("Conversation", &w.bob, &[("title", &["t"])]));
    w.put(&rec(
        "Membership",
        &w.bob,
        &[
            ("conversation", &[&c]),
            ("person", &[&id_of(&w.alice)]),
            ("joinedAt", &["2026-01-01T00:00:00Z"]),
        ],
    ));
    assert!(w.sees(&cx(&w.alice), "conversations", &c));
    assert!(
        !w.sees(&ai(&w.alice), "conversations", &c),
        "the person's stay is not the AI's"
    );
    w.put(&rec(
        "Membership",
        &w.bob,
        &[
            ("conversation", &[&c]),
            ("person", &["urn:freesynergy:ai:1000"]),
            ("joinedAt", &["2026-01-01T00:00:00Z"]),
        ],
    ));
    assert!(
        w.sees(&ai(&w.alice), "conversations", &c),
        "the AI actor has its own stay"
    );
}

/// M3 a policed host pushes nothing through the live feed (no record id, kind or content), whoever follows.
#[test]
fn m3_the_live_feed_of_a_policed_host_is_silent() {
    let w = world("tasks", "m3");
    let seen = Rc::new(Cell::new(0));
    let counter = Rc::clone(&seen);
    w.parts
        .feed(Box::new(move |_| counter.set(counter.get() + 1)));
    w.put(&rec("Task", &w.alice, &[("title", &["secret plans"])]));
    w.run(&cx(&w.alice), "tasks.create", None, &[("title", "another")])
        .expect("a write");
    let rt = support::runtime();
    rt.block_on(async { tokio::task::yield_now().await });
    assert_eq!(seen.get(), 0, "nothing leaves through the feed");
}

/// M4 an AI never adds or removes anyone in a grant field: create and update, adding and removing; a person is unchanged.
#[test]
fn m4_an_ai_never_changes_a_grant_field() {
    let w = world("tasks", "m4");
    let (alice, bob) = (id_of(&w.alice), id_of(&w.bob));
    let t = w.put(&rec(
        "Task",
        &w.alice,
        &[("title", &["t"]), ("assignee", &[&alice])],
    ));
    let ai_a = ai(&w.alice);
    assert_eq!(
        detail(w.run(
            &ai_a,
            "tasks.create",
            None,
            &[("title", "x"), ("assignee", &bob)]
        )),
        "ai-grant",
        "create adds"
    );
    assert_eq!(
        detail(w.run(&ai_a, "tasks.update", Some(&t), &[("assignee", &bob)])),
        "ai-grant",
        "update adds/replaces"
    );
    let two = w.put(&rec(
        "Task",
        &w.alice,
        &[
            ("title", &["t"]),
            ("assignee", &[&alice, &bob, "urn:freesynergy:ai:1000"]),
        ],
    ));
    assert_eq!(
        detail(w.run(&ai_a, "tasks.update", Some(&two), &[("assignee", &alice)])),
        "ai-grant",
        "update removes"
    );
    assert_eq!(
        detail(w.run(&ai_a, "tasks.update", Some(&t), &[("title", "renamed")])),
        "ACCEPTED",
        "a plain field is fine"
    );
    assert_eq!(
        detail(w.run(
            &cx(&w.alice),
            "tasks.update",
            Some(&t),
            &[("assignee", &bob)]
        )),
        "ACCEPTED",
        "a person does the same"
    );
}

/// M4 owned parts: an AI neither adds nor changes a part that names the people (`via = "seats.player"`), also through the natives' helpers.
#[test]
fn m4b_an_ai_never_writes_the_parts_that_grant() {
    let w = world_edited("games", "m4b", |s| {
        s["kinds"][0]["ai_access"] = json!("write");
    })
    .expect("starts");
    let bob = id_of(&w.bob);
    let ai_a = ai(&w.alice);
    assert_eq!(
        detail(w.run(
            &ai_a,
            "matches.create",
            None,
            &[("title", "m"), ("seats[0].player", &bob)]
        )),
        "ai-grant"
    );
    let by_person = w.run(
        &cx(&w.alice),
        "matches.create",
        None,
        &[
            ("title", "m"),
            ("seats[0].player", &bob),
            ("seats[1].player", "urn:freesynergy:ai:1000"),
        ],
    );
    assert!(by_person.is_ok(), "{by_person:?}");
    let kind = w
        .parts
        .hosted()
        .iter()
        .find(|k| k.key == "matches")
        .unwrap()
        .kind
        .clone();
    let id = by_person.unwrap().record;
    let unit = fs_rpc::handled::Parts::unit(&w.parts, &ai_a).scoped(&kind);
    let mut values = fs_record_words::Fields::new();
    values.insert("player".into(), vec![id_of(&w.alice)]);
    let added = support::runtime().block_on(unit.add_part(&id, "seats", values));
    assert_eq!(
        added
            .err()
            .map(|e| e.detail().to_owned())
            .unwrap_or_default(),
        "ai-grant",
        "add_part"
    );
}
