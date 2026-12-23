//! Pattern: Object Mother (a sheet module started in memory with its policy, three people, a group, and the helpers the `sees` rows share).
#![allow(dead_code, clippy::needless_pass_by_value)]

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, ChangesQuery, Context, ModuleRead as _, PageQuery, Refusal,
};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, Handler as _, KindName};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference, Utc};
use fs_object_host::{HostService, ObjectHost, StaticGroups};
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, Write};
use fs_record_words::RecordUnit as _;
use fs_rpc::handled::Parts as _;
use serde_json::Value;

use super::{copy_of_module, runtime, trusting};

pub struct W {
    pub parts: ObjectHost,
    pub store: Arc<dyn Store>,
    pub me: PersonRef,
    pub alice: PersonRef,
    pub bob: PersonRef,
    pub group: String,
}

pub fn person() -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new())).unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

pub fn id_of(p: &PersonRef) -> String {
    p.id.canonical()
}

/// The module `module` started in memory; `edit` may change its `commands.json` first (a ceiling, a rule).
pub fn world_edited(module: &str, test: &str, edit: impl FnOnce(&mut Value)) -> Result<W, String> {
    let root = copy_of_module(module, test);
    let file = root.join(module).join("catalog/commands.json");
    let mut sheet: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    edit(&mut sheet);
    std::fs::write(&file, serde_json::to_string_pretty(&sheet).unwrap()).unwrap();
    let service = HostService::with_places(module, root.clone(), trusting(&root)).unwrap();
    let (alice, bob) = (person(), person());
    let group = format!("urn:uuid:{}", ObjectId::new());
    let groups = StaticGroups::default().with(&group, &id_of(&alice));
    let (parts, store, me) = service
        .in_memory(Arc::new(groups))
        .map_err(|e| e.to_string())?;
    Ok(W {
        parts,
        store,
        me,
        alice,
        bob,
        group,
    })
}

/// A world over an already built service (a lowering, other places).
pub fn build(service: HostService) -> W {
    let (alice, bob) = (person(), person());
    let group = format!("urn:uuid:{}", ObjectId::new());
    let groups = StaticGroups::default().with(&group, &id_of(&alice));
    let (parts, store, me) = service.in_memory(Arc::new(groups)).expect("starts");
    W {
        parts,
        store,
        me,
        alice,
        bob,
        group,
    }
}

/// What the declaration says of a command.
pub struct Declared {
    pub barred: bool,
    pub human_only: bool,
}

impl W {
    pub fn parts_declared(&self, key: &str) -> Declared {
        let facts = self.parts.declared().get(key).expect("declared");
        Declared {
            barred: facts.ai == fs_kernel_interfaces::module::AiAccess::Barred,
            human_only: facts.human_only,
        }
    }
}

/// Resolves a store read that returns `Result<Option<T>>` in a test.
pub trait Now<T> {
    fn await_now(self) -> T;
}

impl<F, T, E: std::fmt::Debug> Now<T> for F
where
    F: std::future::Future<Output = Result<Option<T>, E>>,
{
    fn await_now(self) -> T {
        runtime()
            .block_on(self)
            .expect("the store answers")
            .expect("a record")
    }
}

pub fn world(module: &str, test: &str) -> W {
    world_edited(module, test, |_| {}).expect("the module starts")
}

pub fn cx(p: &PersonRef) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, Actor::Person, p.clone())
}

pub fn ai(p: &PersonRef) -> Context {
    cx(p).as_ai()
}

/// A record of `object` attributed to `owner` with `fields`.
pub fn rec(object: &str, owner: &PersonRef, fields: &[(&str, &[&str])]) -> StoredObject {
    let map: BTreeMap<_, _> = fields
        .iter()
        .map(|(k, v)| {
            (
                (*k).to_owned(),
                Value::from(v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()),
            )
        })
        .collect();
    let mut envelope = Envelope::new(object, "x");
    envelope.attributed_to = Some(id_of(owner));
    StoredObject::new(envelope, object, Value::Object(map.into_iter().collect()))
}

pub fn rid(o: &StoredObject) -> String {
    format!("urn:uuid:{}", o.envelope.id)
}

impl W {
    pub fn put(&self, o: &StoredObject) -> String {
        let by = By::new("test", self.me.clone());
        runtime()
            .block_on(self.store.write_by(
                &by,
                vec![Write::Put {
                    object: o.clone(),
                    expect: None,
                }],
            ))
            .unwrap();
        rid(o)
    }

    pub fn page(
        &self,
        who: &Context,
        form: &str,
    ) -> Result<fs_kernel_interfaces::module::Page, Refusal> {
        let mut q = PageQuery::default();
        q.form = format!("{form}@1.0.0");
        q.limit = 500;
        runtime().block_on(self.parts.page(who, q))
    }

    pub fn ids(&self, who: &Context, form: &str) -> Vec<String> {
        self.page(who, form)
            .map(|p| p.records.iter().map(|r| r.id.clone()).collect())
            .unwrap_or_default()
    }

    pub fn total(&self, who: &Context, form: &str) -> Option<u64> {
        self.page(who, form).ok().and_then(|p| p.total)
    }

    pub fn sees(&self, who: &Context, form: &str, id: &str) -> bool {
        self.ids(who, form).iter().any(|i| i == id)
    }

    pub fn changed(&self, who: &Context) -> Vec<String> {
        let page = runtime().block_on(self.parts.changes(who, ChangesQuery::default()));
        page.map(|p| p.changes.into_iter().map(|c| c.object).collect())
            .unwrap_or_default()
    }

    pub fn got(&self, who: &Context, key: &str, id: &str) -> bool {
        let kind = self
            .parts
            .hosted()
            .iter()
            .find(|k| k.key == key)
            .unwrap()
            .kind
            .clone();
        let unit = self.parts.unit(who).scoped(&kind);
        matches!(runtime().block_on(unit.get(id)), Ok(Some(_)))
    }

    /// A shared word run as the door would run it: key `<kind>.<word>`.
    pub fn run(
        &self,
        who: &Context,
        key: &str,
        record: Option<&str>,
        args: &[(&str, &str)],
    ) -> Result<Applied, Refusal> {
        self.run_as_seen(who, key, record, record, args)
    }

    /// As [`W::run`], but the revision sent is the one of `seen_as` (a record that is not there is asked with a revision that was).
    pub fn run_as_seen(
        &self,
        who: &Context,
        key: &str,
        record: Option<&str>,
        seen_as: Option<&str>,
        args: &[(&str, &str)],
    ) -> Result<Applied, Refusal> {
        let kind = self
            .parts
            .hosted()
            .iter()
            .find(|k| key.starts_with(&format!("{}.", k.key)))
            .unwrap();
        let ty = kind.kind.description().name.clone();
        let mut c = Command::new(
            KindName::parse(&ty).unwrap(),
            "Update",
            &CommandKey::parse(key).unwrap(),
        );
        for (p, t) in args {
            c = c.arg(p, t);
        }
        if let Some(r) = record {
            c = c.on(r);
            // the revision the caller "saw": taken from the store, so the refusal that follows is the one under test
            let stored = seen_as
                .unwrap_or(r)
                .parse::<ObjectId>()
                .ok()
                .and_then(|id| runtime().block_on(self.store.get(id)).ok().flatten());
            c.what.expect = stored.and_then(|o| {
                fs_kernel_interfaces::module::RevisionToken::from_wire_text(&o.rev.to_string())
            });
        }
        let sent = c.stamped_by_connection(who.clone(), Utc::from_millis(0));
        let unit = self.parts.unit(who);
        runtime().block_on(
            self.parts
                .handlers()
                .get(key)
                .expect("a handler")
                .run(&unit, &sent),
        )
    }
}
