//! The text values of a unit: the maps of a record read from, and written to, the index of the SAME object.
//!
//! Pattern: Adapter over the codec (`text::codec`): the unit holds the text fields of the hosted kinds and an optional plan of the write
//! that runs. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::sync::Arc;

use fs_kernel_interfaces::module::Refusal;
use fs_objects::StoredObject;
use fs_record_words::Stored;

use super::HostUnit;
use crate::map::fields_of;
use crate::text::{TextFields, TextMap, TextPlan, codec};

impl HostUnit {
    /// The same unit over the text fields of the hosted kinds.
    #[must_use]
    pub fn with_texts(mut self, texts: Arc<TextFields>) -> Self {
        self.texts = texts;
        self
    }

    /// The same unit that writes these text maps with the record, in the SAME object (one revision, one undo unit).
    #[must_use]
    pub fn texted(&self, plan: TextPlan) -> Self {
        Self {
            text_plan: Some(Arc::new(plan)),
            ..self.clone()
        }
    }

    /// The map of the text field `field` of `record` as stored (empty: the record has none, or is not this scope's).
    pub(crate) async fn text_of(&self, record: &str, field: &str) -> Result<TextMap, Refusal> {
        let Some(object) = self.object(record).await? else {
            return Ok(TextMap::default());
        };
        Ok(text_map_of(&object, field))
    }
}

fn text_map_of(object: &StoredObject, field: &str) -> TextMap {
    let content = fields_of(&object.content);
    let held = content
        .get(field)
        .and_then(|v| v.first())
        .map(String::as_str);
    codec::read(&object.index, held, field)
}

impl HostUnit {
    /// What a rule or a condition sees of a text field is the WHOLE map (the untagged text, then every language), read through the codec;
    /// the content's representative value is only what the shared words check.
    pub(super) fn see_whole_texts(&self, object: &StoredObject, stored: &mut Stored) {
        for field in self.texts.of_type(&object.content_type) {
            let map = text_map_of(object, &field.field);
            if !map.is_empty() {
                stored.fields.insert(
                    field.field.clone(),
                    map.entries().iter().map(|(_, text)| text.clone()).collect(),
                );
            }
        }
    }
}
