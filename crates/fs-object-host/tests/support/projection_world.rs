#![allow(dead_code, clippy::result_large_err)]
//! Pattern: Object Mother - a hybrid host with probe natives and a projection, for the rows of `tests/projection.rs`.

use std::sync::{Arc, Mutex};

use super::*;
use fs_kernel_interfaces::module::{
    Actor, Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Handler, Keyed, KindName, Reply, Stamped,
};
use fs_kernel_types::Utc;
use fs_object_host::{
    HostUnit, JsonSheet, Match, Natives, ObjectHost, PageSource, facts_of, shipped_words,
};
use fs_objects::{By, Envelope, ObjectId, Store as _, StoredObject, TursoStore, Write};
use serde_json::{Value, json};

/// What the probe native asks the unit (set by the test after it put its records), and what it says back (as the refusal detail).
#[derive(Clone)]
pub enum Ask {
    Get(&'static str, String),
    Find(Match, Option<String>, usize),
}

pub type Slot = Arc<Mutex<Option<Ask>>>;

pub struct Probe {
    pub word: &'static str,
    pub ask: Slot,
}

impl Keyed for Probe {
    fn key(&self) -> &str {
        self.word
    }
}

impl Handler<HostUnit> for Probe {
    fn run<'a>(&'a self, unit: &'a HostUnit, _: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let ask = self.ask.lock().unwrap().clone().expect("the test asked");
            let said = match ask {
                Ask::Get(name, id) => unit
                    .project_get(name, KEY, &id)
                    .await
                    .map(|r| format!("{:?}", r.fields)),
                Ask::Find(by, after, limit) => unit
                    .project_find("names", KEY, &by, after.as_deref(), limit)
                    .await
                    .map(|p| {
                        format!(
                            "{}|{}",
                            p.rows
                                .iter()
                                .map(|r| r.id.clone())
                                .collect::<Vec<_>>()
                                .join(","),
                            p.next.unwrap_or_default()
                        )
                    }),
            };
            Err(Refusal::saying(
                &kinds::UNSUPPORTED,
                &said.unwrap_or_else(|r| r.detail().to_owned()),
            ))
        })
    }
}

pub struct Computed;

#[async_trait::async_trait(?Send)]
impl PageSource for Computed {
    fn form(&self) -> &'static str {
        "computed"
    }

    async fn page(&self, unit: &HostUnit, _: &PageQuery) -> Result<Page, Refusal> {
        let said = unit.project_get("names", KEY, "urn:uuid:x").await;
        Err(Refusal::saying(
            &kinds::UNSUPPORTED,
            &said
                .err()
                .map(|r| r.detail().to_owned())
                .unwrap_or_default(),
        ))
    }
}

pub fn kind_named() -> fs_record_words::ResolvedKind {
    let mut kind = fs_record_words::ResolvedKind::new(description())
        .naming(fs_kernel_types::PartName::parse("title").unwrap())
        .expect("the field exists");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

pub struct World {
    pub host: ObjectHost,
    pub store: Arc<TursoStore>,
    pub ask: Slot,
}

pub fn projection(fields: &[&str], words: &[&str]) -> Value {
    json!({
        "catalog_version": "1.0.0",
        "module": "note",
        "contract": "note",
        "contract_version": "0.1.0",
        "commands": [],
        "projections": { "names": {
            "words": words,
            "kinds": [{ "kind": KEY, "fields": fields }],
        } },
    })
}

/// A host with the probe natives `words` (all declared) and the projection `sheet`.
pub fn world(sheet: &Value, words: &[&'static str]) -> Result<World, String> {
    let ask: Slot = Arc::default();
    let natives: Vec<Box<dyn Handler<HostUnit>>> = words
        .iter()
        .map(|w| {
            Box::new(Probe {
                word: w,
                ask: Arc::clone(&ask),
            }) as Box<dyn Handler<HostUnit>>
        })
        .collect();
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let mut anchor = StoredObject::new(Envelope::new(TYPE, "me"), TYPE, json!({}));
    anchor.envelope.id = me;
    rt.block_on(fs_objects::Store::birth(
        store.as_ref(),
        &By::new("test", owner.clone()),
        anchor,
    ))
    .unwrap();
    let kind = hosted(kind_named());
    let mut facts = facts_of(&kind).expect("facts");
    for word in words {
        facts.push(CommandFacts::new(
            CommandKey::parse(word).unwrap(),
            KindName::parse(TYPE).unwrap(),
            "Names",
        ));
    }
    let projections = JsonSheet::parse("note", &sheet.to_string(), "{}")
        .unwrap()
        .projections(std::slice::from_ref(&kind))
        .map_err(|p| format!("{} {}", p.says, p.part))?;
    let host = ObjectHost::start_with(
        KEY,
        Arc::clone(&store) as Arc<dyn fs_objects::Store>,
        owner.clone(),
        rights(&owner),
        Declaration::of(facts).expect("a declaration"),
        vec![kind],
        &shipped_words(),
        Natives::of(natives, vec![])
            .with_pages(vec![Box::new(Computed)])
            .with_projections(projections),
    )
    .map_err(|p| format!("{} {}", p.says, p.part))?;
    Ok(World { host, store, ask })
}

impl World {
    pub fn put(&self, fields: &Value, index: &[(&str, &str)]) -> String {
        let id = ObjectId::new();
        let mut o = StoredObject::new(Envelope::new(TYPE, "x"), TYPE, fields.clone());
        o.envelope.id = id;
        for (k, v) in index {
            o.index.insert((*k).into(), vec![(*v).into()]);
        }
        runtime()
            .block_on(self.store.write_by(
                &By::new("test", person_of(ObjectId::new())),
                vec![Write::Put {
                    object: o,
                    expect: None,
                }],
            ))
            .unwrap();
        format!("urn:uuid:{id}")
    }

    /// `real` records of `fields` and `trashed` more in the trash, in ONE write.
    pub fn put_many(&self, fields: &Value, real: usize, trashed: usize) {
        let writes = (0..real + trashed)
            .map(|n| {
                let mut o = StoredObject::new(Envelope::new(TYPE, "x"), TYPE, fields.clone());
                o.envelope.id = ObjectId::new();
                if n >= real {
                    o.index.insert("trashed".into(), vec!["true".into()]);
                }
                Write::Put {
                    object: o,
                    expect: None,
                }
            })
            .collect();
        runtime()
            .block_on(
                self.store
                    .write_by(&By::new("test", person_of(ObjectId::new())), writes),
            )
            .unwrap();
    }

    /// The native `word` asked to do `ask`: what it says back.
    pub fn says(&self, word: &str, ask: Ask) -> String {
        *self.ask.lock().unwrap() = Some(ask);
        let cx = who(Actor::Person);
        let handler = fs_rpc::handled::Parts::handlers(&self.host)
            .get(word)
            .expect("the native is registered");
        let command = Command::new(
            KindName::parse(TYPE).unwrap(),
            "Names",
            &CommandKey::parse(word).unwrap(),
        );
        let sent = command.stamped_by_connection(cx.clone(), Utc::from_millis(0));
        let unit = fs_rpc::handled::Parts::unit(&self.host, &cx);
        runtime()
            .block_on(handler.run(&unit, &sent))
            .err()
            .map(|r| r.detail().to_owned())
            .unwrap_or_default()
    }
}

pub fn get(name: &'static str, id: &str) -> Ask {
    Ask::Get(name, id.to_owned())
}

pub fn text(t: &str) -> Match {
    Match::Text(t.to_owned())
}

pub fn titled(title: &str) -> Value {
    json!({ "title": [title] })
}
