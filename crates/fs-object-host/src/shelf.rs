//! A record that has a shipped layer and an own layer, and what its reader sees.
//!
//! Pattern: Value Object (`LayeredRecord`) over the Chain of Responsibility of the layer stack (the own layer first, the shipped layer
//! behind it; "a lock is a floor" stays the settings' rule, not this one). The port that stores and lists such records (`RecordShelf`)
//! comes with the decision where a layer lives; this file is only the value and the rule of what wins, so every shelf resolves the same.
//! Deviation: none.

use fs_record_words::Fields;

/// Which layer a write goes to. A closed set of two, matched in ONE place ([`LayeredRecord::with`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// What a package ships: written only by the installation itself, never by the person.
    Shipped,
    /// What the person made or changed: wins over the shipped layer.
    Own,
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

    /// What the reader sees: every field of the shipped layer, and a field the own layer states with at least one value replaces it
    /// (an own field with no value says nothing, so the shipped one stays). A field only the own layer has is there too.
    #[must_use]
    pub fn resolve(&self) -> Fields {
        let mut seen = self.shipped.clone();
        for (name, values) in &self.own {
            if !values.is_empty() {
                seen.insert(name.clone(), values.clone());
            }
        }
        seen
    }

    /// Whether the own layer says nothing: the record is as shipped.
    #[must_use]
    pub fn is_as_shipped(&self) -> bool {
        self.own.values().all(Vec::is_empty)
    }
}
