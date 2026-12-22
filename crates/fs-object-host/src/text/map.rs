//! The checked map of one text value: language (or none) to canonical text, in the order they were set.
//!
//! Pattern: Value object (the form the host holds and compares; `Translated<V>` is its AS2 shape). Deviation: none.

use fs_kernel_types::{
    BasicValue as _, Language, LanguageChain, Line, MultilineText, Prose, Text, Translated,
};
use serde_json::{Map, Value};

use super::TextKind;

/// One text value in every language; `None` as language is the untagged entry (AS2 plain `name`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextMap {
    entries: Vec<(Option<Language>, String)>,
}

impl TextMap {
    /// The entries in the order they were set (never empty for a stored value).
    #[must_use]
    pub fn entries(&self) -> &[(Option<Language>, String)] {
        &self.entries
    }

    /// The text of one language (`None` = untagged), when there is one.
    #[must_use]
    pub fn get(&self, language: Option<&Language>) -> Option<&str> {
        self.entries
            .iter()
            .find(|(l, _)| l.as_ref() == language)
            .map(|(_, text)| text.as_str())
    }

    /// True when there is no entry (an empty map is never a value, M3).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The bytes of all texts together (the tags do not count).
    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.entries.iter().map(|(_, t)| t.len()).sum()
    }

    pub(super) fn set(&mut self, language: Option<Language>, text: String) {
        match self.entries.iter_mut().find(|(l, _)| *l == language) {
            Some(slot) => slot.1 = text,
            None => self.entries.push((language, text)),
        }
    }

    pub(super) fn remove(&mut self, language: Option<&Language>) -> bool {
        let before = self.entries.len();
        self.entries.retain(|(l, _)| l.as_ref() != language);
        self.entries.len() != before
    }

    /// The text object of a `line` field: every entry kept. `None` when an entry is no `Text` (cannot happen for a map this crate made).
    #[must_use]
    pub fn line(&self) -> Option<Line> {
        self.translated(|t| Text::parse(t).ok())
    }

    /// The text object of a `prose` field.
    #[must_use]
    pub fn prose(&self) -> Option<Prose> {
        self.translated(|t| MultilineText::parse(t).ok())
    }

    fn translated<V>(&self, make: impl Fn(&str) -> Option<V>) -> Option<Translated<V>> {
        let mut out = Translated::default();
        for (language, text) in &self.entries {
            out.set(language.clone(), make(text)?);
        }
        Some(out)
    }

    /// The map of a stored `line` object. The caller's language plays no part: this is the full map (M8).
    #[must_use]
    pub fn of_line(line: &Line) -> Self {
        Self::of(line, |v: &Text| v.canonical())
    }

    /// The map of a stored `prose` object.
    #[must_use]
    pub fn of_prose(prose: &Prose) -> Self {
        Self::of(prose, |v: &MultilineText| v.canonical())
    }

    fn of<V>(value: &Translated<V>, text: impl Fn(&V) -> String) -> Self {
        let mut map = Self::default();
        for language in value.languages() {
            let shown = match language {
                Some(l) => value.show(&LanguageChain::new(vec![l.clone()])),
                None => continue,
            };
            if let Some(v) = shown.value() {
                map.set(language.cloned(), text(v));
            }
        }
        if let Some(v) = value.untagged() {
            map.set(None, text(v));
        }
        map
    }

    /// The AS2 shape on the wire: the plain value (`name` / `content`) when untagged, and the FULL map (`nameMap` / `contentMap`) of
    /// the tagged ones. The host never picks a language for the caller (M8).
    #[must_use]
    pub fn as2(&self, kind: TextKind) -> Value {
        let (plain, map_key) = kind.as2();
        let mut out = Map::new();
        if let Some(text) = self.get(None) {
            out.insert(plain.into(), Value::String(text.into()));
        }
        let tagged: Map<String, Value> = self
            .entries
            .iter()
            .filter_map(|(l, t)| Some((l.as_ref()?.canonical(), Value::String(t.clone()))))
            .collect();
        if !tagged.is_empty() {
            out.insert(map_key.into(), Value::Object(tagged));
        }
        Value::Object(out)
    }
}
