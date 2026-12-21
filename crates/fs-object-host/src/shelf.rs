//! A record that has a shipped layer and an own layer, and what its reader sees.
//!
//! Pattern: Value Object (`LayeredRecord`) over the Chain of Responsibility of the layer stack (the own layer first, the shipped layer
//! behind it; "a lock is a floor" stays the settings' rule, not this one). The port that stores and lists such records (`RecordShelf`)
//! comes with the decision where a layer lives; this file is only the value and the rule of what wins, so every shelf resolves the same.
//! Deviation: none.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::KindName;
use fs_record_words::Fields;

use crate::format_chars::is_format;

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

impl Layer {
    /// The value of the layer index field in the store (a fact of the store format, written ONCE here).
    pub(crate) fn index_value(self) -> &'static str {
        match self {
            Layer::Shipped => "shipped",
            Layer::Own => "own",
        }
    }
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

/// The name of one record of a layered kind: checked once at the edge, then only this type travels (parse, don't validate).
/// A format character (Unicode category Cf: bidi controls, zero width, byte order mark) is refused like in a vault label: such a
/// name looks like another one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecordName(String);

impl RecordName {
    /// The longest a record name may be, in bytes (a ceiling of the code, not a choice of a kind).
    pub const MAX: usize = 128;

    /// The name `text`: 1 to [`RecordName::MAX`] bytes, no control or format character, no space at either end.
    ///
    /// # Errors
    /// `bad-arguments`: the text is none of that.
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        let whole = !text.is_empty()
            && text.len() <= Self::MAX
            && text.trim() == text
            && !text.chars().any(|c| c.is_control() || is_format(c));
        if whole {
            Ok(Self(text.to_owned()))
        } else {
            Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "record-name"))
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pattern: Port (Repository) - the records of the kinds a sheet says are LAYERED, as the host's own composition reaches them. It is
/// NOT a way around the door: every read or write by a person, a run, a bot or an AI goes through the door's words; this port is for
/// resolution reads and for the OWN layer a person wrote in person. The shipped layer has its own port ([`ShippedShelf`]), so a piece
/// of code that is only handed this one cannot write it.
///
/// Rules every shelf keeps (kit rows in `tests/shelf_kit.rs`, run against the store adapter `StoreShelf`): the layer is written ONLY through these ports and never by a word
/// of the door (read-only like `describes`); `(kind, name, layer)` is unique; a write replaces ONE layer of ONE record atomically;
/// `names` answers in a stable sorted order; the shipped layer keeps the shipped version as an ordinary field named by the sheet; a
/// shipped layer that goes away while an own layer is left leaves the own layer as a record that shows as an orphan (shown, never
/// dropped silently).
pub trait RecordShelf {
    /// The record `name` of `kind` with both layers; `None`: neither layer exists.
    fn get<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
    ) -> ShelfFuture<'a, Option<LayeredRecord>>;

    /// `fields` become the whole content of the OWN layer of the record `name` of `kind` (one atomic replace). An empty `fields`
    /// removes the own row: the record is back to what is shipped.
    fn put_own<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
        fields: Fields,
    ) -> ShelfFuture<'a, ()>;

    /// The names of every record of `kind` that has a layer, stable sorted.
    fn names<'a>(&'a self, kind: &'a KindName) -> ShelfFuture<'a, Vec<RecordName>>;
}

/// Pattern: Port - the way into the SHIPPED layer, handed only to the install path (the install identity writes what a package ships,
/// from the package's own files). A door word's handler is never given this port, so the type system keeps it off the shipped layer.
pub trait ShippedShelf {
    /// `fields` become the whole content of the SHIPPED layer of the record `name` of `kind` (one atomic replace); the own layer stays.
    fn put_shipped<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
        fields: Fields,
    ) -> ShelfFuture<'a, ()>;

    /// Removes the SHIPPED layer of the record `name` of `kind` (an uninstall, or a package update that drops the record). The own
    /// layer stays and shows as an orphan: the record lives on as the person's own, never dropped silently.
    ///
    /// # Errors
    /// `unknown-record` (detail `not-shipped`): the record has no shipped layer; nothing is silently skipped.
    fn remove_shipped<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
    ) -> ShelfFuture<'a, ()>;
}
