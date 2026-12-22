//! Pattern: Value object (a record as the page shows it, its parts taken out in order).
#![allow(dead_code)]

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{RecordView, RevisionToken};

/// A record as the page shows it, its parts taken out in order.
#[derive(Debug)]
pub struct Seen {
    pub id: String,
    pub revision: String,
    pub values: Vec<(String, String)>,
}

impl Seen {
    pub fn of(view: &RecordView) -> Self {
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
