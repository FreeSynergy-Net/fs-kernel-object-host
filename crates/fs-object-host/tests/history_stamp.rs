//! The host stamps `at` and `by` of a history entry: from the stamp of the command, never from an argument; a record of a history kind made
//! outside a native word is refused. Pattern: Conformance rows through `ObjectHost::start_with` and the native handler by key.
#![allow(clippy::result_large_err, clippy::too_many_lines)]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, Applied, CommandFacts, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Handler, Keyed, KindName, Reply, Stamped,
};
use fs_kernel_types::{BasicType, FieldDescription, PartName, TypeDescription, Utc};
use fs_object_host::{HostUnit, Natives, ObjectHost, facts_of, shipped_words};
use fs_objects::{By, Envelope, ObjectId, Store as _, StoredObject, TursoStore};
use fs_record_words::{Fields, RecordUnit as _, Write, WriteKind};
use serde_json::json;
use support::*;

const ENTRY: &str = "Entry";
const WORD: &str = "entries.write";
const WORDS: [&str; 5] = [
    WORD,
    "entries.rewrite",
    "entries.discard",
    "entries.erase",
    "entries.via",
];

/// A kind that owns entries as parts: its unit may touch the entry type too (the scope check passes), the target floor must stop it.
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

fn entry_kind() -> fs_record_words::ResolvedKind {
    let description = TypeDescription::new(ENTRY, "entries", "as2:Note", "Entry")
        .field(FieldDescription::new("text", BasicType::Text).required())
        .field(FieldDescription::new("at", BasicType::DateTime).read_only())
        .field(FieldDescription::new("by", BasicType::Reference).read_only());
    fs_record_words::ResolvedKind::new(description)
        .naming(PartName::parse("text").unwrap())
        .expect("the field exists")
}

/// What the writer does after it made its record.
#[derive(Clone, Copy)]
enum Then {
    Nothing,
    Update,
    Trash,
    Remove,
    /// An update through the unit of ANOTHER kind that owns the entry kind as a part.
    UpdateViaOwner,
}

/// The one writer: makes a record of the kind with the fields it is given, passing its OWN values for `at` and `by` (they must be dropped);
/// then, in the rows of the append-only floor, tries to change or remove it.
struct Writer(fs_record_words::ResolvedKind, &'static str, Then);

impl Keyed for Writer {
    fn key(&self) -> &str {
        self.1
    }
}

impl Handler<HostUnit> for Writer {
    fn run<'a>(&'a self, unit: &'a HostUnit, _: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let mut fields = Fields::new();
            fields.insert("text".into(), vec!["hello".into()]);
            fields.insert("at".into(), vec!["1999-01-01T00:00:00Z".into()]);
            fields.insert("by".into(), vec!["urn:uuid:forged".into()]);
            let scoped = unit.scoped(&self.0);
            let made = scoped.write(vec![Write::create(fields)]).await;
            let said = match (made, self.2) {
                (Ok(change), Then::Nothing) => format!("made {}", change.object),
                (Ok(change), then) => {
                    let id = change.object;
                    let write = match then {
                        Then::Update => {
                            let mut forged = Fields::new();
                            forged.insert("by".into(), vec!["urn:uuid:forged".into()]);
                            Write::on(&id, &change.revision, WriteKind::Update(forged))
                        }
                        Then::Trash => Write::on(&id, &change.revision, WriteKind::Trash(true)),
                        Then::UpdateViaOwner => {
                            let mut forged = Fields::new();
                            forged.insert("by".into(), vec!["urn:uuid:forged".into()]);
                            let owner = unit.scoped(&owner_kind());
                            let write = Write::on(&id, &change.revision, WriteKind::Update(forged));
                            let said = match owner.write(vec![write]).await {
                                Ok(_) => "ACCEPTED".to_owned(),
                                Err(refusal) => refusal.detail().to_owned(),
                            };
                            return Err(Refusal::saying(&kinds::UNSUPPORTED, &said));
                        }
                        _ => Write::on(&id, &change.revision, WriteKind::Remove),
                    };
                    match scoped.write(vec![write]).await {
                        Ok(_) => "ACCEPTED".to_owned(),
                        Err(refusal) => refusal.detail().to_owned(),
                    }
                }
                (Err(refusal), _) => refusal.detail().to_owned(),
            };
            Err(Refusal::saying(&kinds::UNSUPPORTED, &said))
        })
    }
}

struct World {
    host: ObjectHost,
    store: Arc<TursoStore>,
}

fn world() -> World {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let mut anchor = StoredObject::new(Envelope::new(ENTRY, "me"), ENTRY, json!({}));
    anchor.envelope.id = me;
    rt.block_on(fs_objects::Store::birth(
        store.as_ref(),
        &By::new("test", owner.clone()),
        anchor,
    ))
    .unwrap();
    let kind = fs_object_host::HostedKind {
        key: "entries".into(),
        kind: Arc::new(entry_kind()),
        forms: vec!["entries".into()],
    };
    let owner_hosted = fs_object_host::HostedKind {
        key: "threads".into(),
        kind: Arc::new(owner_kind()),
        forms: vec!["threads".into()],
    };
    let mut facts = facts_of(&kind).expect("facts");
    for word in WORDS {
        facts.push(CommandFacts::new(
            CommandKey::parse(word).unwrap(),
            KindName::parse(ENTRY).unwrap(),
            "Write",
        ));
    }
    let host = ObjectHost::start_with(
        "entries",
        Arc::clone(&store) as Arc<dyn fs_objects::Store>,
        owner.clone(),
        rights(&owner),
        Declaration::of(facts).expect("a declaration"),
        vec![kind, owner_hosted],
        &shipped_words(),
        Natives::of(
            vec![
                Box::new(Writer(entry_kind(), WORD, Then::Nothing)),
                Box::new(Writer(entry_kind(), "entries.rewrite", Then::Update)),
                Box::new(Writer(entry_kind(), "entries.discard", Then::Trash)),
                Box::new(Writer(entry_kind(), "entries.erase", Then::Remove)),
                Box::new(Writer(entry_kind(), "entries.via", Then::UpdateViaOwner)),
            ],
            vec![],
        )
        .with_history(BTreeSet::from(["entries".to_owned()])),
    )
    .expect("starts");
    World { host, store }
}

impl World {
    fn run(&self, who: &fs_kernel_interfaces::module::Context, at: i64) -> String {
        self.run_word(WORD, who, at)
    }

    fn run_word(&self, word: &str, who: &fs_kernel_interfaces::module::Context, at: i64) -> String {
        let handler = fs_rpc::handled::Parts::handlers(&self.host)
            .get(word)
            .expect("the native is registered");
        let command = Command::new(
            KindName::parse(ENTRY).unwrap(),
            "Write",
            &CommandKey::parse(word).unwrap(),
        );
        let sent = command.stamped_by_connection(who.clone(), Utc::from_millis(at));
        let unit = fs_rpc::handled::Parts::unit(&self.host, who);
        runtime()
            .block_on(handler.run(&unit, &sent))
            .err()
            .map(|r| r.detail().to_owned())
            .unwrap_or_default()
    }

    fn stored(&self, id: &str) -> StoredObject {
        let id = id
            .trim_start_matches("urn:uuid:")
            .parse::<ObjectId>()
            .unwrap();
        runtime()
            .block_on(self.store.get(id))
            .unwrap()
            .expect("the record is there")
    }
}

/// `at` is the time of the command stamp and `by` is the sender; the writer's own values are dropped.
#[test]
fn the_host_stamps_at_and_by_and_drops_the_writers_values() {
    let w = world();
    let said = w.run(&who(Actor::Person), 86_400_000);
    let id = said.strip_prefix("made ").expect(&said).to_owned();
    let record = w.stored(&id);
    let held = record.content.to_string();
    assert!(
        held.contains("1970-01-02T00:00:00"),
        "at is the stamp time: {held}"
    );
    assert!(!held.contains("1999") && !held.contains("forged"), "{held}");
    assert!(held.contains("urn:uuid:"), "by is the sender: {held}");
}

/// An AI is stamped as the AI actor, never in a person's name.
#[test]
fn an_ai_is_stamped_as_the_ai() {
    let w = world();
    let said = w.run(&who(Actor::Person).as_ai(), 0);
    let id = said.strip_prefix("made ").expect(&said).to_owned();
    let held = w.stored(&id).content.to_string();
    assert!(
        held.contains("freesynergy:ai"),
        "by is the AI actor: {held}"
    );
}

/// A record of a history kind made outside a native word (a unit with no command stamp) is refused.
#[test]
fn a_record_made_outside_a_native_word_is_refused() {
    let w = world();
    let cx = who(Actor::Person);
    let unit = fs_rpc::handled::Parts::unit(&w.host, &cx).scoped(&entry_kind());
    let mut fields = Fields::new();
    fields.insert("text".into(), vec!["hello".into()]);
    let refused = runtime()
        .block_on(unit.write(vec![Write::create(fields)]))
        .err()
        .map(|r| r.detail().to_owned());
    assert_eq!(refused.as_deref(), Some("history-unstamped"));
}

/// An entry is APPEND-ONLY: a native cannot update it (rewrite `by`), trash it or remove it, not even through the unit of a kind that owns
/// entries as parts (the floor judges the TARGET record, not only the scope of the unit).
#[test]
fn a_native_cannot_update_trash_or_remove_an_entry() {
    let w = world();
    for word in [
        "entries.rewrite",
        "entries.discard",
        "entries.erase",
        "entries.via",
    ] {
        let said = w.run_word(word, &who(Actor::Person), 0);
        assert_eq!(said, "history-append-only", "{word}");
    }
}
