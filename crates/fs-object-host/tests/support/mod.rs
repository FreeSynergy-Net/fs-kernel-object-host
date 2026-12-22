//! Pattern: Object Mother (the sheet-only kind `Note`, a real store in memory, the stamped asks and the helpers the rows share).
#![allow(clippy::result_large_err, dead_code, unused_imports)]

pub mod door;
pub mod fixture;
pub mod parts;
pub mod projection_world;
pub mod publication;
pub mod samples;
pub mod sees;
pub mod texts;

#[cfg(unix)]
pub use fixture::set_mode;
pub use fixture::{copy_of_module, modules, trusting};

use fs_trusted_path::SystemPlaces;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, Context, Refusal, RevisionToken, Value,
};
use fs_kernel_interfaces::object::{
    CheckedName, Command, CommandKey, ConditionSpec, Handlers, KindName, Stamped,
};
use fs_kernel_rights::RightsCatalog;
use fs_kernel_types::{
    BasicType, BasicValue as _, FieldDescription, PersonArt, PersonRef, Reference, TypeDescription,
    Utc,
};
use fs_kernel_types::{CheckedName as _, PartName};
use fs_object_host::{HostRights, HostUnit, HostedKind, handlers_of, shipped_words};
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, TursoStore};
use fs_record_words::{Fields, RecordUnit, ResolvedKind, Stored};

/// The type name of the sheet-only test kind; the host never sees it spelled in code.
pub const TYPE: &str = "Note";
pub const KEY: &str = "note";

pub fn person_of(object: ObjectId) -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:{object}")).unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

pub fn spec(kind: &str, args: &[(&str, &str)], parts: Vec<ConditionSpec>) -> ConditionSpec {
    let mut s = ConditionSpec::default();
    s.kind = kind.into();
    s.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    s.parts = parts;
    s
}

pub fn description() -> TypeDescription {
    TypeDescription::new(TYPE, "notes", "as2:Note", "Note")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("servings", BasicType::Integer))
        .field(
            FieldDescription::new("steps", BasicType::Reference)
                .multiple()
                .target(TYPE),
        )
}

/// A sheet-only kind: no module code, only data.
pub fn note() -> ResolvedKind {
    let mut kind = ResolvedKind::new(description())
        .naming(PartName::parse("title").unwrap())
        .expect("the field exists")
        .owning("steps");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

pub fn hosted(kind: ResolvedKind) -> HostedKind {
    HostedKind {
        key: KEY.into(),
        kind: Arc::new(kind),
        forms: vec!["notes".into()],
    }
}

/// A store with its owner "me" (a record of the kind, the anchor), the unit of "me" and the handlers of `kind`.
pub struct Host {
    pub store: Arc<TursoStore>,
    pub unit: HostUnit,
    pub handlers: Handlers<HostUnit>,
    pub me: String,
    pub owner: PersonRef,
}

pub fn host(kind: ResolvedKind) -> Host {
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me_id = ObjectId::new();
    let by = By::new("test", person_of(me_id));
    let mut me = StoredObject::new(
        Envelope::new(TYPE, "me"),
        TYPE,
        serde_json::json!({"title": ["me"]}),
    );
    me.envelope.id = me_id;
    rt.block_on(store.birth(&by, me)).unwrap();
    let owner = by.owner.clone();
    let unit = HostUnit::new(store.clone(), by);
    let handlers =
        handlers_of(&[hosted(kind)], &shipped_words(), &rights(&owner)).expect("the host starts");
    Host {
        store,
        unit,
        handlers,
        me: format!("urn:uuid:{me_id}"),
        owner,
    }
}

pub fn rights(owner: &PersonRef) -> HostRights {
    HostRights::named("owner-only", &RightsCatalog::standard(), owner).expect("a named rule")
}

pub fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
}

thread_local! {
    /// The one person a test speaks as: the same in every context of one test (a guarded host knows its people), another in another test.
    static THE_PERSON: ObjectId = ObjectId::new();
}

pub fn who(actor: Actor) -> Context {
    who_as(actor, THE_PERSON.with(|p| *p))
}

pub fn who_as(actor: Actor, person: ObjectId) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, actor, person_of(person))
}

pub struct Ask<'a> {
    command: String,
    record: Option<&'a str>,
    args: Vec<(&'a str, &'a str)>,
    expect: Option<&'a str>,
    actor: Actor,
}

pub fn ask(word: &str) -> Ask<'_> {
    Ask {
        command: format!("{KEY}.{word}"),
        record: None,
        args: Vec::new(),
        expect: None,
        actor: Actor::Person,
    }
}

impl<'a> Ask<'a> {
    pub fn on(mut self, id: &'a str) -> Self {
        self.record = Some(id);
        self
    }
    pub fn arg(mut self, path: &'a str, text: &'a str) -> Self {
        self.args.push((path, text));
        self
    }
    pub fn expecting(mut self, revision: &'a str) -> Self {
        self.expect = Some(revision);
        self
    }
    pub fn stamped(&self) -> Stamped {
        let key = CommandKey::parse(&self.command).expect("a command key");
        let mut command = Command::new(KindName::parse(TYPE).unwrap(), "Update", &key);
        for (path, text) in &self.args {
            command = command.arg(path, text);
        }
        if let Some(id) = self.record {
            command = command.on(id);
        }
        command.what.expect = self.expect.and_then(RevisionToken::from_wire_text);
        command.stamped_by_connection(who(self.actor), Utc::from_millis(0))
    }
}

impl Host {
    /// Run the command through the registry of the host, the way the door does: a lookup by key.
    pub fn run(&self, asked: &Ask<'_>) -> Result<Applied, Refusal> {
        let handler = self.handlers.get(&asked.command).ok_or_else(|| {
            Refusal::saying(
                &fs_kernel_interfaces::module::kinds::UNKNOWN_COMMAND,
                "no handler",
            )
        })?;
        runtime().block_on(handler.run(&self.unit, &asked.stamped()))
    }

    pub fn created(&self, title: &str) -> Applied {
        self.run(&ask("create").arg("title", title))
            .expect("a create")
    }

    /// The record as the words of the kind read it.
    pub fn stored(&self, id: &str) -> Option<Stored> {
        let scoped = self.unit.scoped(&note());
        runtime()
            .block_on(scoped.get(id))
            .expect("the unit answers")
    }
}

/// The stored object behind a record id, as the store keeps it (envelope name, index fields).
pub fn object_of(host: &Host, id: &str) -> Option<StoredObject> {
    let oid: ObjectId = id.parse().expect("a record id");
    runtime()
        .block_on(Store::get(host.store.as_ref(), oid))
        .expect("the store answers")
}

/// The one-field kind `Vault` with a `secret` field, one record in a fresh store, and the parts of the host over it.
pub fn vault_parts() -> (tokio::runtime::Runtime, fs_object_host::ObjectHost) {
    let description = TypeDescription::new("Vault", "vaults", "as2:Note", "Vault")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("token", BasicType::Secret));
    let kind = HostedKind {
        key: "vault".into(),
        kind: Arc::new(ResolvedKind::new(description)),
        forms: vec!["vaults".into()],
    };
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let id = ObjectId::new();
    let owner = person_of(id);
    let by = By::new("test", owner.clone());
    let mut object = StoredObject::new(
        Envelope::new("Vault", "v"),
        "Vault",
        serde_json::json!({"title": ["Key"], "token": ["s3cret"]}),
    );
    object.envelope.id = id;
    rt.block_on(store.birth(&by, object)).unwrap();
    let parts = fs_object_host::ObjectHost::start_open(
        "vault",
        store,
        owner.clone(),
        rights(&owner),
        fs_object_host::declaration_of(std::slice::from_ref(&kind)).expect("a declaration"),
        vec![kind],
        &shipped_words(),
    )
    .expect("the host starts");
    (rt, parts)
}
