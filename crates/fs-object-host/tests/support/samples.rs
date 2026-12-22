//! Pattern: Object Mother (the `film` module with a sample set: a closed copy, the service over it, the parts of the sample start and what they show).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use fs_kernel_interfaces::module::{
    Actor, Applied, ModuleRead as _, PageQuery, Refusal, RevisionToken,
};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, Handler as _, KindName};
use fs_kernel_service_shell::ServiceStart as _;
use fs_kernel_types::Utc;
use fs_object_host::{HostService, ObjectHost};
use fs_rpc::handled::Parts as _;

use super::parts::Seen;
use super::{copy_of_module, runtime, trusting, who};

/// The sample set of the fixture module, as shipped.
pub fn shipped_set() -> String {
    std::fs::read_to_string(super::modules().join("film/samples.toml")).expect("the fixture")
}

/// A closed copy of the film module; `samples` is the text of its `samples.toml` (none: the package ships no sample set).
pub fn film_root(test: &str, samples: Option<&str>) -> PathBuf {
    module_root("film", test, samples)
}

/// A closed copy of the module `module` with `samples` as its `samples.toml`.
pub fn module_root(module: &str, test: &str, samples: Option<&str>) -> PathBuf {
    let root = copy_of_module(module, test);
    if let Some(text) = samples {
        std::fs::write(root.join(module).join("samples.toml"), text).expect("the sample file");
    }
    root
}

pub fn service(root: &Path) -> HostService {
    service_of("film", root)
}

pub fn service_of(module: &str, root: &Path) -> HostService {
    HostService::with_places(module, root.to_path_buf(), trusting(root)).expect("a module name")
}

/// The records of the form `form` as a person sees them.
pub fn shown(parts: &ObjectHost, form: &str) -> Vec<Seen> {
    let mut query = PageQuery::default();
    query.form = form.into();
    let page = runtime()
        .block_on(parts.page(&who(Actor::Person), query))
        .expect("a page");
    page.records.iter().map(Seen::of).collect()
}

/// The refusal text of a sample start that does not start.
pub fn says(root: &Path) -> String {
    service(root).sample().err().expect("no start").to_string()
}

pub fn started(root: &Path) -> ObjectHost {
    service(root).sample().expect("the sample starts").0
}

/// The records of the `rows` form as a person sees them.
pub fn movies(parts: &ObjectHost) -> Vec<Seen> {
    let mut query = PageQuery::default();
    query.form = "rows@1.0.0".into();
    let page = runtime()
        .block_on(parts.page(&who(Actor::Person), query))
        .expect("a page");
    page.records.iter().map(Seen::of).collect()
}

/// The record titled `title`.
pub fn movie(parts: &ObjectHost, title: &str) -> Seen {
    movies(parts)
        .into_iter()
        .find(|m| m.plain("title") == [title])
        .unwrap_or_else(|| panic!("no movie {title}"))
}

/// A word on the kind `Movie`, run as the door would run it.
pub fn word(
    parts: &ObjectHost,
    word: &str,
    record: Option<&str>,
    expect: Option<&str>,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal> {
    word_of(parts, ("movies", "Movie"), word, record, expect, args)
}

/// A word on the kind (`key`, `type`), run as the door would run it.
pub fn word_of(
    parts: &ObjectHost,
    (kind_key, kind): (&str, &str),
    word: &str,
    record: Option<&str>,
    expect: Option<&str>,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal> {
    let key = format!("{kind_key}.{word}");
    let handler = parts.handlers().get(&key).expect("a handler");
    let mut command = Command::new(
        KindName::parse(kind).unwrap(),
        "Update",
        &CommandKey::parse(&key).unwrap(),
    );
    for (path, text) in args {
        command = command.arg(path, text);
    }
    if let Some(id) = record {
        command = command.on(id);
    }
    command.what.expect = expect.and_then(RevisionToken::from_wire_text);
    let stamped = command.stamped_by_connection(who(Actor::Person), Utc::from_millis(0));
    let unit = parts.unit(&who(Actor::Person));
    runtime().block_on(handler.run(&unit, &stamped))
}
