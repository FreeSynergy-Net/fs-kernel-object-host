//! The kinds of a sheet that extend the base kind `history-entry`: append-only records with ONE writer.
//!
//! Pattern: Tolerant Reader (the `extends` list of a kind entry - the object names it is a kind of - read as plain JSON beside the typed reader) + start check (fail closed).
//! A kind that extends it is APPEND-ONLY: it joins NO shared word (every shared word writes: create, update, delete, trash, purge and the
//! rest are closed to every person, AI and module seat; the one writer of the kind is a native word). Its READS stay the ordinary ones, and the fields `at` and `by` are host-stamped, so they exist
//! and are `read_only` (a client value for them is refused by the words that would carry one). Which fields may enter an entry is the
//! one `SecretArgs` guard ([`SecretArgs::stripped`](crate::SecretArgs::stripped)). Deviation: none.

use std::collections::BTreeSet;

use fs_kernel_types::BasicType;
use serde_json::Value;

use crate::limits::reason;
use crate::start::problem;
use crate::{HostedKind, JsonSheet, StartProblem};

/// The two spellings that name the base kind in an `extends` list: its word and its object name (a sheet may write either; neither
/// may escape the rules).
const BASES: [&str; 2] = ["history-entry", "HistoryEntry"];

/// The stamped fields of the base kind and their types.
const STAMPED: [(&str, BasicType); 2] = [("at", BasicType::DateTime), ("by", BasicType::Reference)];

fn bad(kind: &str, detail: &str) -> StartProblem {
    problem(reason::SHEET_HISTORY, kind, detail)
}

impl JsonSheet {
    /// The keys of the kinds that are a kind of `history-entry`: their `extends` list names it, or names the object of another kind of the
    /// sheet that is one (an extension of an extension). Other `extends` entries are the kind hierarchy of the sheet and change nothing.
    ///
    /// # Errors
    /// `host.sheet.history`: such a kind joins a shared word, or lacks a `read_only` stamped field `at` (a date and time) or `by` (a
    /// reference).
    pub fn history_kinds(&self, hosted: &[HostedKind]) -> Result<BTreeSet<String>, StartProblem> {
        let root: Value = serde_json::from_str(&self.commands)
            .map_err(|e| problem("host.sheet.json", "", &e.to_string()))?;
        let parents = |key: &str| -> Vec<String> {
            root.get("kinds")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find(|e| e.get("kind").and_then(Value::as_str) == Some(key))
                .and_then(|e| e.get("extends"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        };
        let mut names: BTreeSet<String> = BASES.iter().map(|b| (*b).to_owned()).collect();
        let mut found = BTreeSet::new();
        loop {
            let before = found.len();
            for kind in hosted {
                if !found.contains(&kind.key)
                    && parents(&kind.key).iter().any(|p| names.contains(p))
                {
                    names.insert(kind.kind.description().name.clone());
                    found.insert(kind.key.clone());
                }
            }
            if found.len() == before {
                break;
            }
        }
        for kind in hosted.iter().filter(|h| found.contains(&h.key)) {
            let key = &kind.key;
            // every shared word WRITES (create, update, delete, restore, purge, copy, link, archive); the reads of a record are the form's
            // page and the changes feed, which a kind with no word still has: a history kind is read by the ordinary read paths, under `sees`
            if let Some(word) = kind.kind.words().next() {
                return Err(bad(
                    key,
                    &format!("an entry kind joins no shared word: {word}"),
                ));
            }
            for (name, basic) in STAMPED {
                let stamped = kind
                    .kind
                    .description()
                    .find_field(name)
                    .is_some_and(|f| f.basic == basic && f.read_only);
                if !stamped {
                    return Err(bad(
                        key,
                        &format!("{name} must be a read_only stamped field"),
                    ));
                }
            }
        }
        Ok(found)
    }
}
