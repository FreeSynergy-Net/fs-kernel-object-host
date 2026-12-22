//! What a write does to the text values of a record: the maps, ready to go into the SAME object as the record.
//!
//! Pattern: Plan (built and checked before the write runs, so a bad text writes nothing; applied to the object that goes into the one
//! batch). Deviation: none.

use fs_objects::StoredObject;

use super::{TextMap, codec};

/// The new maps of the text fields one write sets, by field.
#[derive(Clone, Debug, Default)]
pub struct TextPlan {
    maps: Vec<(String, TextMap)>,
}

impl TextPlan {
    /// This map for `field`.
    #[must_use]
    pub fn with(mut self, field: &str, map: TextMap) -> Self {
        self.maps.retain(|(f, _)| f != field);
        self.maps.push((field.to_owned(), map));
        self
    }

    /// The map the plan holds for `field`.
    #[must_use]
    pub fn map_of(&self, field: &str) -> Option<&TextMap> {
        self.maps.iter().find(|(f, _)| f == field).map(|(_, m)| m)
    }

    /// True when the write sets no text field.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.maps.is_empty()
    }

    /// The index keys of the fields into `object`.
    pub(crate) fn apply(&self, object: &mut StoredObject) {
        for (field, map) in &self.maps {
            codec::write(&mut object.index, field, map);
        }
    }
}
