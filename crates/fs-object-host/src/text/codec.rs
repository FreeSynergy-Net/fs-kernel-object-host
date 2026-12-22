//! The ONE codec between a text value and the index keys of its record.
//!
//! Pattern: Adapter (`TextMap` <-> the index of the SAME object: `<field>#` = untagged, `<field>#<tag>` = one language, the tag in
//! BCP 47 canonical case). The record's content keeps one representative value of the field (the untagged text, else the first
//! language), which the shared words check (type, required) and which an old reader shows; the map is read from the index. A record with
//! no index key of the field (written before, or by a native word) reads as its content value, untagged. Same object, so the same
//! revision, `expect`, unit, undo, trash, restore and purge. Every generic path (the words' checks, `sees`, the answer, the sample start)
//! goes through here; a raw `field#tag` is never a field name on the wire or in a door argument. Deviation: none.

use fs_kernel_types::{BasicValue as _, Language};
use fs_objects::IndexFields;

use super::TextMap;
use crate::limits::TEXT_KEY_SEP;

/// The index key of one language of `field` (`None`: the untagged value). The tag is made canonical here, so `de-DE` and `de-de` are one key.
#[must_use]
pub fn key_of(field: &str, language: Option<&Language>) -> String {
    let tag = language.map(Language::canonical).unwrap_or_default();
    format!("{field}{TEXT_KEY_SEP}{tag}")
}

fn prefix(field: &str) -> String {
    format!("{field}{TEXT_KEY_SEP}")
}

/// The map of `field` of a record: its index keys, else (no key) the content value as the untagged text.
#[must_use]
pub fn read(index: &IndexFields, content_value: Option<&str>, field: &str) -> TextMap {
    let head = prefix(field);
    let mut map = TextMap::default();
    for (key, values) in index {
        let (Some(tag), Some(text)) = (key.strip_prefix(&head), values.first()) else {
            continue;
        };
        if tag.is_empty() {
            map.set(None, text.clone());
        } else if let Ok(language) = Language::parse(tag) {
            map.set(Some(language), text.clone());
        } else {
            // never skipped silently: the key (a field name and a tag, never a value) is named
            eprintln!("fs-object-host: text.unreadable-key: {key}");
        }
    }
    if map.is_empty()
        && let Some(text) = content_value.filter(|t| !t.is_empty())
    {
        map.set(None, text.to_owned());
    }
    map
}

/// Puts `map` into `index` as the keys of `field`: the old keys of the field go, the new ones come (one replacement, never a merge).
pub fn write(index: &mut IndexFields, field: &str, map: &TextMap) {
    clear(index, field);
    for (language, text) in map.entries() {
        index.insert(key_of(field, language.as_ref()), vec![text.clone()]);
    }
}

/// Drops every key of `field` (a plain write of the field's content makes them stale).
pub fn clear(index: &mut IndexFields, field: &str) {
    let head = prefix(field);
    index.retain(|key, _| !key.starts_with(&head));
}

/// The representative value of the map for the content and for `text` of an answer: the untagged text, else the English one (the
/// convention of `Value::text_map`: "the untagged or English value, which an old reader shows"), else the first language's.
#[must_use]
pub fn representative(map: &TextMap) -> Option<&str> {
    let english = Language::parse("en").ok();
    map.get(None)
        .or_else(|| map.get(english.as_ref()))
        .or_else(|| map.entries().first().map(|(_, t)| t.as_str()))
}
