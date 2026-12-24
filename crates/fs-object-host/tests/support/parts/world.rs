//! Pattern: Object Mother (a host over a fixture sheet of owned parts: `tests/fixtures/parts/<name>.json`, read by the real `JsonSheet`).
#![allow(clippy::result_large_err, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Applied, CommandFacts, Declaration, ModuleRead as _, PageQuery, RecordView, Refusal,
    RevisionToken,
};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Handler, KindName, Stamped,
};
use fs_kernel_types::Utc;
use fs_object_host::{
    HostedKind, JsonSheet, Natives, ObjectHost, SheetSource as _, declaration_of, facts_of,
    shipped_words,
};
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, TursoStore};
use fs_rpc::handled::Parts as _;

use super::super::{person_of, rights, runtime, who};

use super::seen::Seen;
use super::spec::{Sent, Spec, args, fresh};

pub struct World {
    pub store: Arc<TursoStore>,
    pub host: ObjectHost,
    pub owner: fs_kernel_types::PersonRef,
    pub kinds: Vec<HostedKind>,
    pub name: &'static str,
    natives: Vec<&'static str>,
}

pub fn load(name: &str) -> (Vec<HostedKind>, fs_object_host::PartLimits) {
    let path = format!(
        "{}/tests/fixtures/parts/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).expect("the fixture");
    let sheet = JsonSheet::parse(name, &text, "").unwrap();
    let mut kinds = sheet.kinds().expect("the kinds");
    for kind in &mut kinds {
        kind.forms = vec![kind.key.clone()];
    }
    (kinds, sheet.part_limits().expect("the limits"))
}

pub fn declared(kinds: &[HostedKind], natives: &[(&str, &str)]) -> Declaration {
    if natives.is_empty() {
        return declaration_of(kinds).expect("a declaration");
    }
    let mut facts: Vec<CommandFacts> = kinds
        .iter()
        .flat_map(|k| facts_of(k).expect("facts"))
        .collect();
    for (key, kind) in natives {
        facts.push(CommandFacts::new(
            CommandKey::parse(key).unwrap(),
            KindName::parse(kind).unwrap(),
            "Update",
        ));
    }
    Declaration::of(facts).expect("a declaration")
}

pub fn world(spec: &Spec) -> World {
    world_of(spec.name, spec.parent_type, |_| {
        (Natives::none(), Vec::new())
    })
}

/// The host of the fixture `name`; `natives` makes the native words of a hybrid module from the kinds (and says their keys and kinds).
pub fn world_of(
    name: &'static str,
    anchor: &str,
    natives: impl FnOnce(&[HostedKind]) -> (Natives, Vec<(&'static str, &'static str)>),
) -> World {
    world_with(name, anchor, natives, |limits| limits)
}

/// The host of the fixture `name` with the part limits changed by `change`.
pub fn world_with_limits(
    name: &'static str,
    anchor: &str,
    change: impl FnOnce(fs_object_host::PartLimits) -> fs_object_host::PartLimits,
) -> World {
    world_with(name, anchor, |_| (Natives::none(), Vec::new()), change)
}

fn world_with(
    name: &'static str,
    anchor: &str,
    natives: impl FnOnce(&[HostedKind]) -> (Natives, Vec<(&'static str, &'static str)>),
    change: impl FnOnce(fs_object_host::PartLimits) -> fs_object_host::PartLimits,
) -> World {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let by = By::new("test", owner.clone());
    let mut object = StoredObject::new(Envelope::new(anchor, "me"), anchor, serde_json::json!({}));
    object.envelope.id = me;
    rt.block_on(store.birth(&by, object)).unwrap();
    let (kinds, limits) = load(name);
    let limits = change(limits);
    let (made, keys) = natives(&kinds);
    let host = ObjectHost::start_composed_open(
        name,
        store.clone(),
        owner.clone(),
        rights(&owner),
        declared(&kinds, &keys),
        kinds.clone(),
        &shipped_words(),
        made,
        &limits,
    )
    .expect("the host starts");
    World {
        store,
        host,
        owner,
        kinds,
        name,
        natives: keys.iter().map(|(k, _)| *k).collect(),
    }
}

impl World {
    /// Run the command `key` as the door would: a lookup by key, then the handler on a fresh unit of this request.
    pub fn run(
        &self,
        key: &str,
        kind: &str,
        record: Option<&str>,
        expect: Option<&str>,
        args: &[(String, String)],
    ) -> Result<Applied, Refusal> {
        let handler = self.host.handlers().get(key).ok_or_else(|| {
            Refusal::saying(
                &fs_kernel_interfaces::module::kinds::UNKNOWN_COMMAND,
                "no handler",
            )
        })?;
        let cx = who(Actor::Person);
        let mut command = Command::new(
            KindName::parse(kind).unwrap(),
            "Update",
            &CommandKey::parse(key).unwrap(),
        );
        for (path, text) in args {
            command = command.arg(path, text);
        }
        if let Some(id) = record {
            command = command.on(id);
        }
        command.what.expect = expect.and_then(RevisionToken::from_wire_text);
        let stamped: Stamped =
            command.stamped_by_connection(who(Actor::Person), Utc::from_millis(0));
        let unit = self.host.unit(&cx);
        runtime().block_on(handler.run(&unit, &stamped))
    }

    pub fn word(
        &self,
        spec: &Spec,
        word: &str,
        record: Option<&str>,
        expect: Option<&str>,
        args: &[(String, String)],
    ) -> Result<Applied, Refusal> {
        self.run(
            &format!("{}.{word}", spec.parent_key),
            spec.parent_type,
            record,
            expect,
            args,
        )
    }

    /// The records of the form `form` as the page shows them to a person.
    pub fn page(&self, form: &str) -> Result<Vec<Seen>, Refusal> {
        let mut query = PageQuery::default();
        query.form = form.into();
        let page = runtime().block_on(self.host.page(&who(Actor::Person), query))?;
        Ok(page.records.iter().map(Seen::of).collect())
    }

    pub fn record(&self, form: &str, id: &str) -> Seen {
        self.page(form)
            .expect("a page")
            .into_iter()
            .find(|r| r.id == id)
            .expect("the record is shown")
    }

    pub fn object(&self, id: &str) -> Option<StoredObject> {
        let oid: ObjectId = id.parse().expect("an id");
        runtime()
            .block_on(Store::get(self.store.as_ref(), oid))
            .expect("the store answers")
    }

    /// How many objects of the type `kind` the store holds (trashed or not).
    pub fn count(&self, kind: &str) -> usize {
        runtime()
            .block_on(Store::query(
                self.store.as_ref(),
                &fs_objects::Query::new().of_type(kind),
            ))
            .expect("the store answers")
            .len()
    }

    pub fn natives(&self) -> &[&'static str] {
        &self.natives
    }
}

/// A parent with `n` good parts of the fixture, and how the page shows it.
pub fn made(world: &World, spec: &Spec, n: usize) -> (String, Seen) {
    let sent: Vec<Sent> = (0..n).map(|i| fresh((spec.good)(i))).collect();
    let id = world
        .word(
            spec,
            "create",
            None,
            None,
            &args(spec.base, spec.field, &sent),
        )
        .expect("a create with parts")
        .record;
    let seen = world.record(spec.parent_key, &id);
    (id, seen)
}

/// The reason a host over the fixture `name` does not start (the fixture must be one that is refused).
pub fn start_error(name: &'static str) -> fs_object_host::StartProblem {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let owner = person_of(ObjectId::new());
    let (kinds, limits) = load(name);
    match ObjectHost::start_composed_open(
        name,
        store,
        owner.clone(),
        rights(&owner),
        declared(&kinds, &[]),
        kinds.clone(),
        &shipped_words(),
        Natives::none(),
        &limits,
    ) {
        Ok(_) => panic!("the host must not start"),
        Err(problem) => problem,
    }
}
