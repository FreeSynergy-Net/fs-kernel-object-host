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
use fs_object_host::{
    HostedKind, JsonSheet, Natives, ObjectHost, SheetSource as _, declaration_of, facts_of,
    shipped_words,
};
use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, TursoStore};
use fs_rpc::handled::Parts as _;
use fs_types::Utc;

use super::{person_of, rights, runtime, who};

/// One fixture: where its parts hang and how a good part looks (a function of its place in the list).
pub struct Spec {
    pub name: &'static str,
    pub parent_key: &'static str,
    pub parent_type: &'static str,
    pub field: &'static str,
    pub part_key: &'static str,
    pub part_type: &'static str,
    pub base: &'static [(&'static str, &'static str)],
    pub good: fn(usize) -> Vec<(String, String)>,
    pub missing: &'static [(&'static str, &'static str)],
    pub bad_choice: &'static [(&'static str, &'static str)],
    pub edit: (&'static str, &'static str),
}

fn pair(k: &str, v: &str) -> (String, String) {
    (k.to_owned(), v.to_owned())
}

fn movie_part(n: usize) -> Vec<(String, String)> {
    vec![
        pair(
            "person",
            &format!("urn:uuid:01900000-0000-7000-8000-00000000000{n}"),
        ),
        pair("role", ["director", "actor", "writer"][n % 3]),
        pair("character", &format!("c{n}")),
    ]
}

fn language_part(n: usize) -> Vec<(String, String)> {
    vec![
        pair("language", ["en", "de", "fr", "es"][n % 4]),
        pair("text", &format!("t{n}")),
        pair("state", "draft"),
    ]
}

pub const MOVIE: Spec = Spec {
    name: "movie",
    parent_key: "movies",
    parent_type: "Movie",
    field: "credits",
    part_key: "movie-credits",
    part_type: "Credit",
    base: &[("title", "Heat")],
    good: movie_part,
    missing: &[("role", "actor")],
    bad_choice: &[
        ("person", "urn:uuid:01900000-0000-7000-8000-0000000000aa"),
        ("role", "gaffer"),
    ],
    edit: ("character", "edited"),
};

pub const SHOWN: Spec = Spec {
    name: "shown-text",
    parent_key: "texts",
    parent_type: "ShownText",
    field: "languages",
    part_key: "shown-languages",
    part_type: "ShownLanguage",
    base: &[("name", "Hello")],
    good: language_part,
    missing: &[("language", "en")],
    bad_choice: &[("language", "en"), ("text", "x"), ("state", "zzz")],
    edit: ("text", "edited"),
};

/// A part of a list as a caller sends it: the id of a part that is there (or none) and its values.
pub struct Sent {
    pub id: Option<String>,
    pub values: Vec<(String, String)>,
}

pub fn fresh(values: Vec<(String, String)>) -> Sent {
    Sent { id: None, values }
}

pub fn kept(id: &str, values: Vec<(String, String)>) -> Sent {
    Sent {
        id: Some(id.to_owned()),
        values,
    }
}

/// The arguments of a create or update: the plain ones, then the part list of `field`.
pub fn args(base: &[(&str, &str)], field: &str, parts: &[Sent]) -> Vec<(String, String)> {
    let mut out: Vec<_> = base.iter().map(|(k, v)| pair(k, v)).collect();
    if parts.is_empty() {
        out.push(pair(&format!("{field}[]"), ""));
    }
    for (at, part) in parts.iter().enumerate() {
        if let Some(id) = &part.id {
            out.push(pair(&format!("{field}[{at}].id"), id));
        }
        for (k, v) in &part.values {
            out.push(pair(&format!("{field}[{at}].{k}"), v));
        }
    }
    out
}

/// A record as the page shows it, its parts taken out in order.
#[derive(Debug)]
pub struct Seen {
    pub id: String,
    pub revision: String,
    pub values: Vec<(String, String)>,
}

impl Seen {
    fn of(view: &RecordView) -> Self {
        Self {
            id: view.id.clone(),
            revision: view
                .revision
                .as_ref()
                .map(|r| RevisionToken::wire(r).to_owned())
                .unwrap_or_default(),
            values: view
                .values
                .iter()
                .map(|v| (v.path.clone(), v.text.clone()))
                .collect(),
        }
    }

    pub fn plain(&self, name: &str) -> Vec<String> {
        self.values
            .iter()
            .filter(|(p, _)| p == name)
            .map(|(_, t)| t.clone())
            .collect()
    }

    /// The parts of `field`, in order, each as its values by part field (`id` included).
    pub fn parts(&self, field: &str) -> Vec<BTreeMap<String, Vec<String>>> {
        let mut out: Vec<BTreeMap<String, Vec<String>>> = Vec::new();
        for (path, text) in &self.values {
            let Some(rest) = path.strip_prefix(&format!("{field}[")) else {
                continue;
            };
            let (at, name) = rest.split_once("].").expect("a part path");
            let at: usize = at.parse().expect("an index");
            while out.len() <= at {
                out.push(BTreeMap::new());
            }
            out[at]
                .entry(name.to_owned())
                .or_default()
                .push(text.clone());
        }
        out
    }

    pub fn ids(&self, field: &str) -> Vec<String> {
        self.parts(field)
            .iter()
            .map(|p| p["id"][0].clone())
            .collect()
    }
}

pub struct World {
    pub store: Arc<TursoStore>,
    pub host: ObjectHost,
    pub owner: fs_types::PersonRef,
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
    let sheet = JsonSheet::new(name, &text, "");
    let mut kinds = sheet.kinds().expect("the kinds");
    for kind in &mut kinds {
        kind.forms = vec![kind.key.clone()];
    }
    (kinds, sheet.part_limits())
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
    let rt = runtime();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let by = By::new("test", owner.clone());
    let mut object = StoredObject::new(Envelope::new(anchor, "me"), anchor, serde_json::json!({}));
    object.envelope.id = me;
    rt.block_on(store.birth(&by, object)).unwrap();
    let (kinds, limits) = load(name);
    let (made, keys) = natives(&kinds);
    let host = ObjectHost::start_composed(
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
