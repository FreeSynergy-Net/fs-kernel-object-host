//! A record that has a shipped layer and an own layer, and what its reader sees.
//!
//! Pattern: Value Object (`LayeredRecord`) over the Chain of Responsibility of the layer stack (the own layer first, the shipped layer
//! behind it; "a lock is a floor" stays the settings' rule, not this one). The port that stores and lists such records (`RecordShelf`)
//! comes with the decision where a layer lives; this file is only the value and the rule of what wins, so every shelf resolves the same.
//! Deviation: none.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::KindName;
use fs_record_words::Fields;

/// Which layer a write goes to. A closed set of two, matched in ONE place ([`LayeredRecord::with`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// What a package ships: written only by the installation itself, never by the person.
    Shipped,
    /// What the person made or changed: wins over the shipped layer.
    Own,
}

/// Where a field a reader sees comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The own layer does not state it: the shipped value shows.
    Inherited,
    /// The own layer states it with values.
    Own,
    /// The own layer states it with no value: explicitly empty, whatever the shipped layer says.
    Cleared,
}

/// A field as a reader sees it: its values and where they come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sourced {
    values: Vec<String>,
    source: Source,
}

impl Sourced {
    fn new(values: Vec<String>, source: Source) -> Self {
        Self { values, source }
    }

    /// The values the reader sees (none when cleared).
    #[must_use]
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Where they come from.
    #[must_use]
    pub fn source(&self) -> Source {
        self.source
    }
}

/// A record with its two layers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayeredRecord {
    shipped: Fields,
    own: Fields,
}

impl LayeredRecord {
    /// A record with nothing in either layer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same record with `fields` as the whole content of `layer`.
    #[must_use]
    pub fn with(mut self, layer: Layer, fields: Fields) -> Self {
        match layer {
            Layer::Shipped => self.shipped = fields,
            Layer::Own => self.own = fields,
        }
        self
    }

    /// The fields of one layer as written.
    #[must_use]
    pub fn layer(&self, layer: Layer) -> &Fields {
        match layer {
            Layer::Shipped => &self.shipped,
            Layer::Own => &self.own,
        }
    }

    /// What the reader sees, field by field, each WITH its source: a field the own layer does not state is INHERITED from the shipped
    /// layer (absent = inherit); a field the own layer states with values is OWN; a field the own layer states with NO value is CLEARED
    /// (explicitly empty, which is not the same as inherit). A field only the own layer has is OWN.
    #[must_use]
    pub fn resolve(&self) -> BTreeMap<String, Sourced> {
        let mut seen: BTreeMap<String, Sourced> = self
            .shipped
            .iter()
            .map(|(name, values)| {
                (
                    name.clone(),
                    Sourced::new(values.clone(), Source::Inherited),
                )
            })
            .collect();
        for (name, values) in &self.own {
            let source = if values.is_empty() {
                Source::Cleared
            } else {
                Source::Own
            };
            seen.insert(name.clone(), Sourced::new(values.clone(), source));
        }
        seen
    }

    /// Whether the own layer states nothing at all: the record is as shipped.
    #[must_use]
    pub fn is_as_shipped(&self) -> bool {
        self.own.is_empty()
    }
}

/// What a shelf call answers (the local futures of the contract: no `Send`, like a `Handler`).
pub type ShelfFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, Refusal>> + 'a>>;

/// Pattern: Port (Repository) - the records of the kinds a sheet says are LAYERED, as the host's own composition reaches them. It is
/// NOT a way around the door: every read or write by a person, a run, a bot or an AI goes through the door's words; this port is for
/// the install path (writes the shipped layer from a package's files, as the install identity) and for resolution reads.
///
/// Rules every shelf keeps (kit rows follow): the layer is written ONLY here and never by a word of the door (read-only like
/// `describes`); `(kind, name, layer)` is unique; a `put` replaces ONE layer of ONE record atomically; `names` answers in a stable
/// sorted order; the shipped layer keeps the shipped version as an ordinary field named by the sheet; a shipped layer that goes away
/// while an own layer is left leaves the own layer as a record that shows as an orphan (shown, never dropped silently).
pub trait RecordShelf {
    /// The record `name` of `kind` with both layers; `None`: neither layer exists.
    fn get<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a str,
    ) -> ShelfFuture<'a, Option<LayeredRecord>>;

    /// `fields` become the whole content of `layer` of the record `name` of `kind` (one atomic replace of that layer).
    fn put<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a str,
        layer: Layer,
        fields: Fields,
    ) -> ShelfFuture<'a, ()>;

    /// The names of every record of `kind` that has a layer, stable sorted.
    fn names<'a>(&'a self, kind: &'a KindName) -> ShelfFuture<'a, Vec<String>>;
}
