//! The append-only floor through the part list of an OWNER: a kind that owns entries as parts may add a new entry, but cannot change or
//! drop one (the plan of the owner's write is judged, not only the single write). Pattern: Conformance rows through `ObjectHost::start_with`.
#![allow(clippy::result_large_err, clippy::too_many_lines)]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, Applied, CommandFacts, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Handler, Keyed, KindName, Reply, Stamped,
};
use fs_kernel_types::{BasicType, FieldDescription, PartName, TypeDescription, Utc};
use fs_object_host::{HostUnit, HostedKind, Natives, ObjectHost, facts_of, shipped_words};
use fs_objects::{By, Envelope, ObjectId, StoredObject, TursoStore};
use fs_record_words::{Fields, RecordUnit as _};
use serde_json::json;
use support::*;

const ENTRY: &str = "Entry";

fn entry_kind() -> fs_record_words::ResolvedKind {
    let description = TypeDescription::new(ENTRY, "entries", "as2:Note", "Entry")
        .field(FieldDescription::new("text", BasicType::Text).required())
        .field(FieldDescription::new("at", BasicType::DateTime).read_only())
        .field(FieldDescription::new("by", BasicType::Reference).read_only());
    fs_record_words::ResolvedKind::new(description)
        .naming(PartName::parse("text").unwrap())
        .expect("the field exists")
}

fn owner_kind() -> fs_record_words::ResolvedKind {
    let description = TypeDescription::new("Thread", "threads", "as2:Note", "Thread")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(
            FieldDescription::new("entries", BasicType::Reference)
                .multiple()
                .target(ENTRY),
        );
    fs_record_words::ResolvedKind::new(description)
        .naming(PartName::parse("title").unwrap())
        .expect("the field exists")
        .owning("entries")
}

#[derive(Clone, Copy)]
enum Then {
    AddPart,
    SetPart,
}

/// Makes a thread with one entry part, then does `Then` through the owner's unit.
struct Writer(&'static str, Then);

impl Keyed for Writer {
    fn key(&self) -> &str {
        self.0
    }
}

fn text(value: &str) -> Fields {
    let mut fields = Fields::new();
    fields.insert("text".into(), vec![value.into()]);
    fields
}

impl Handler<HostUnit> for Writer {
    fn run<'a>(&'a self, unit: &'a HostUnit, _: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let thread = unit.scoped(&owner_kind());
            let mut fields = Fields::new();
            fields.insert("title".into(), vec!["t".into()]);
            let said = match thread
                .create_with_parts(fields, vec![("entries".into(), text("first"))])
                .await
            {
                Err(refusal) => format!("create {}", refusal.detail()),
                Ok(added) => {
                    let stored = thread.get(&added.id).await.ok().flatten();
                    let part = stored
                        .and_then(|s| s.fields.get("entries").and_then(|e| e.first().cloned()))
                        .unwrap_or_default();
                    let outcome = match self.1 {
                        Then::AddPart => thread
                            .add_part(&added.id, "entries", text("second"))
                            .await
                            .map(|_| ()),
                        Then::SetPart => thread
                            .set_part(&added.id, &part, text("rewritten"))
                            .await
                            .map(|_| ()),
                    };
                    outcome.map_or_else(|r| r.detail().to_owned(), |()| "ACCEPTED".to_owned())
                }
            };
            Err(Refusal::saying(&kinds::UNSUPPORTED, &said))
        })
    }
}

fn host() -> ObjectHost {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let mut anchor = StoredObject::new(Envelope::new("Thread", "me"), "Thread", json!({}));
    anchor.envelope.id = me;
    rt.block_on(fs_objects::Store::birth(
        store.as_ref(),
        &By::new("test", owner.clone()),
        anchor,
    ))
    .unwrap();
    let kinds_hosted = vec![
        HostedKind {
            key: "entries".into(),
            kind: Arc::new(entry_kind()),
            forms: vec!["entries".into()],
        },
        HostedKind {
            key: "threads".into(),
            kind: Arc::new(owner_kind()),
            forms: vec!["threads".into()],
        },
    ];
    let mut facts = facts_of(&kinds_hosted[0]).expect("facts");
    facts.extend(facts_of(&kinds_hosted[1]).expect("facts"));
    for word in ["threads.add", "threads.set"] {
        facts.push(CommandFacts::new(
            CommandKey::parse(word).unwrap(),
            KindName::parse("Thread").unwrap(),
            "Write",
        ));
    }
    ObjectHost::start_with(
        "threads",
        store as Arc<dyn fs_objects::Store>,
        owner.clone(),
        rights(&owner),
        Declaration::of(facts).expect("a declaration"),
        kinds_hosted,
        &shipped_words(),
        Natives::of(
            vec![
                Box::new(Writer("threads.add", Then::AddPart)),
                Box::new(Writer("threads.set", Then::SetPart)),
            ],
            vec![],
        )
        .with_history(BTreeSet::from(["entries".to_owned()])),
    )
    .expect("starts")
}

fn says(host: &ObjectHost, word: &str) -> String {
    let cx = who(Actor::Person);
    let handler = fs_rpc::handled::Parts::handlers(host)
        .get(word)
        .expect("the native is registered");
    let command = Command::new(
        KindName::parse("Thread").unwrap(),
        "Write",
        &CommandKey::parse(word).unwrap(),
    );
    let sent = command.stamped_by_connection(cx.clone(), Utc::from_millis(0));
    let unit = fs_rpc::handled::Parts::unit(host, &cx);
    runtime()
        .block_on(handler.run(&unit, &sent))
        .err()
        .map(|r| r.detail().to_owned())
        .unwrap_or_default()
}

/// A NEW entry part through the owner is fine (append), a changed one is refused (the plan of the owner is judged).
#[test]
fn an_owner_may_append_an_entry_but_not_rewrite_one() {
    let h = host();
    assert_eq!(says(&h, "threads.add"), "ACCEPTED", "append");
    assert_eq!(
        says(&h, "threads.set"),
        "history-append-only",
        "rewrite through the owner"
    );
}
