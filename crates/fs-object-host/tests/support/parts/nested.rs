//! Pattern: Object Mother (the Drawing fixture of the nested parts rows: a Drawing holds Shapes, a Shape holds Shapes).
#![allow(dead_code)]

use super::{Seen, World, world_of};

pub type Args = Vec<(String, String)>;

pub fn pair(k: &str, v: &str) -> (String, String) {
    (k.to_owned(), v.to_owned())
}

/// The deep fixture (20 parts per list and tree) under a depth of `depth` (what a sheet key `max_depth` will say).
pub fn drawing_deep(depth: usize) -> World {
    super::world_with_limits("drawing_deep", "Drawing", |limits| {
        limits
            .with_depth(depth)
            .expect("a depth within the ceiling")
    })
}

pub fn drawing() -> World {
    world_of("drawing", "Drawing", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    })
}

/// A drawing with one group `g` that holds the children `names`.
pub fn group_args(title: &str, children: &[&str]) -> Args {
    let mut out = vec![pair("title", title), pair("shapes[0].name", "g")];
    if children.is_empty() {
        out.push(pair("shapes[0].children[]", ""));
    }
    for (at, name) in children.iter().enumerate() {
        out.push(pair(&format!("shapes[0].children[{at}].name"), name));
    }
    out
}

pub fn create(world: &World, args: &Args) -> Result<String, fs_kernel_interfaces::module::Refusal> {
    world
        .run("drawings.create", "Drawing", None, None, args)
        .map(|a| a.record)
}

/// The names of the shapes under `prefix` (`shapes[0].children`), in order, as the page shows them.
pub fn names(seen: &Seen, prefix: &str) -> Vec<String> {
    seen.values
        .iter()
        .filter(|(p, _)| p.starts_with(&format!("{prefix}[")) && p.ends_with("].name"))
        .map(|(_, t)| t.clone())
        .collect()
}

/// A drawing with TWO owned part fields (`shapes`, `labels`), each bound by 1000 of its own: the whole record is bound by 1000 as well.
pub fn drawing_two() -> World {
    world_of("drawing_two", "Drawing", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    })
}

/// `count` parts named `n0..` for the owned field `field` (`labels[0].name`, ...).
pub fn many(field: &str, count: usize) -> Args {
    (0..count)
        .map(|at| pair(&format!("{field}[{at}].name"), &format!("n{at}")))
        .collect()
}
