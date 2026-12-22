//! Which write words a hosted kind joins: the functions of its sets, less what it declares absent and less what the sheet declares as
//! a command of its own.
//!
//! Pattern: Specification (a pure function of the sheet; no state). Deviation: none.

use std::collections::BTreeSet;

use fs_kernel_interfaces::function_sets::FunctionSets;
use fs_kernel_module::DeclaredKind;
use serde_json::Value;

/// The keys of the commands the sheet declares itself (`capability`): a hybrid module's natives.
pub(crate) fn own_commands(root: &Value) -> BTreeSet<String> {
    root.get("commands")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| {
            c.get("capability")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

/// The write words the kind joined: the functions of its sets, less what it declares absent and less every word the sheet declares as a
/// command of its OWN (`<kind key>.<word>` among the `capability` keys: a hybrid module's native replaces the generic function, the host
/// serves no generic word of that key). A word the host has no object for (a read word) is left to the read door.
pub(crate) fn words_of(
    kind: &DeclaredKind,
    sets: &FunctionSets,
    key: &str,
    own: &BTreeSet<String>,
) -> Vec<String> {
    let written: Vec<String> = crate::shipped_words()
        .iter()
        .map(|w| w.key().to_owned())
        .collect();
    let mut words = BTreeSet::new();
    for set in &kind.sets {
        for function in sets.functions_of(&set.name, set.version) {
            words.insert(function.word.clone());
        }
    }
    words
        .into_iter()
        .filter(|w| written.contains(w) && !kind.absent.iter().any(|a| &a.function == w))
        .filter(|w| !own.contains(&format!("{key}.{w}")))
        .collect()
}
