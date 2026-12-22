//! Pattern: Object Mother (the fixture specs of the owned-parts rows and the arguments of a part list).
#![allow(dead_code)]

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
