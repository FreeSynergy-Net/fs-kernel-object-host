//! Pattern: Object Mother (the `notes` host with text fields `title` (line, 3 languages), `body` (prose) and `slug` (text), and how it answers).
#![allow(clippy::result_large_err, dead_code)]

use fs_kernel_interfaces::module::{Actor, ModuleRead as _, PageQuery, RecordView, Refusal};
use fs_object_host::TextMap;

use super::parts::*;
use super::{runtime, who};

pub fn notes() -> World {
    world_of("notes", "Note", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    })
}

pub fn run(
    w: &World,
    word: &str,
    record: Option<&str>,
    expect: Option<&str>,
    args: &[(&str, &str)],
) -> Result<fs_kernel_interfaces::module::Applied, Refusal> {
    let args: Vec<(String, String)> = args
        .iter()
        .map(|(a, b)| ((*a).into(), (*b).into()))
        .collect();
    w.run(&format!("notes.{word}"), "Note", record, expect, &args)
}

pub fn view(w: &World, id: &str) -> Option<RecordView> {
    let mut query = PageQuery::default();
    query.form = "notes".into();
    let page = runtime()
        .block_on(w.host.page(&who(Actor::Person), query))
        .expect("a page");
    page.records.into_iter().find(|r| r.id == id)
}

pub fn revision(w: &World, id: &str) -> String {
    w.record("notes", id).revision
}

/// The full map of `title` as the page answers it: (untagged text, [(language, text)]).
pub fn title(w: &World, id: &str) -> (String, Vec<(String, String)>) {
    let v = view(w, id).expect("shown");
    let value = v
        .values
        .iter()
        .find(|x| x.path == "title")
        .expect("a title");
    let map = TextMap::of_line(&value.text_map);
    let tagged = map
        .entries()
        .iter()
        .filter_map(|(l, t)| {
            Some((
                fs_kernel_types::BasicValue::canonical(l.as_ref()?),
                t.clone(),
            ))
        })
        .collect();
    (value.text.clone(), tagged)
}

pub fn index_keys(w: &World, id: &str) -> Vec<String> {
    w.object(id)
        .expect("the object")
        .index
        .keys()
        .filter(|k| k.starts_with("title"))
        .cloned()
        .collect()
}

pub fn made_note(w: &World) -> String {
    run(
        w,
        "create",
        None,
        None,
        &[
            ("title", "Plain"),
            ("title.en", "Arrival"),
            ("title.de", "Ankunft"),
            ("body.en", "One\nTwo"),
        ],
    )
    .expect("a create")
    .record
}
