//! The text arguments of a create or update: `field` (untagged) and `field.<tag>` (one language), taken out and made one plan.
//!
//! Pattern: Adapter at the door (the arguments of the wire become a checked [`TextPlan`] and one representative value per field that the
//! shared word checks as it checks any text; the raw per-language arguments never reach the word). Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, Value, kinds};
use fs_kernel_interfaces::object::Stamped;

use super::{TextEdit, TextFields, TextMap, TextPlan, codec};
use crate::HostUnit;

/// The plan of the text arguments of `sent` for the kind of type `object`, and the command without them (each text field replaced by its
/// representative value); `None` when the command carries none. `record` is the record an update is on: its stored map is the base, so
/// a language the command does not carry stays (M7).
///
/// # Errors
/// `bad-arguments` with the detail of the [`TextRefusal`](super::TextRefusal): a bad or duplicate tag, a value over its ceiling, an empty
/// map, a removal of a language that is not there.
pub(crate) async fn planned(
    texts: &TextFields,
    object: &str,
    unit: &HostUnit,
    sent: &Stamped,
) -> Result<Option<(TextPlan, Stamped)>, Refusal> {
    let command = sent.command();
    let mut plan = TextPlan::default();
    let mut rest: Vec<Value> = command.what.args.clone();
    for field in texts.of_type(object) {
        let tagged = format!("{}.", field.field);
        let mine: Vec<&Value> = command
            .what
            .args
            .iter()
            .filter(|a| a.path == field.field || a.path.starts_with(&tagged))
            .collect();
        if mine.is_empty() {
            continue;
        }
        let entries: Vec<(Option<&str>, &str)> = mine
            .iter()
            .map(|a| (a.path.strip_prefix(&tagged), a.text.as_str()))
            .collect();
        let refused =
            |why: super::TextRefusal| Refusal::saying(&kinds::BAD_ARGUMENTS, &why.detail());
        let edit = TextEdit::parse(field.kind, field.limits, &entries).map_err(refused)?;
        let stored = match command.what.record.as_deref().filter(|r| !r.is_empty()) {
            Some(record) => unit.text_of(record, &field.field).await?,
            None => TextMap::default(),
        };
        let map = edit.apply(&stored).map_err(refused)?;
        rest.retain(|a| a.path != field.field && !a.path.starts_with(&tagged));
        if let Some(text) = codec::representative(&map) {
            rest.push(Value::new(&field.field, text));
        }
        plan = plan.with(&field.field, map);
    }
    if plan.is_empty() {
        return Ok(None);
    }
    Ok(Some((plan, sent.with_args(rest))))
}
