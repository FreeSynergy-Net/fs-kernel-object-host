//! The flat record store seen as the two ports of the shelf.
//!
//! Pattern: Adapter - `StoreShelf` makes the flat objects of the store the two ports `RecordShelf` and `ShippedShelf`. A layered
//! record is two flat objects of the kind, told apart by the index field [`LAYER_FIELD`]; `(kind, name, layer)` is unique because a
//! write finds the row of that triple first and replaces it. The layer is an index field and never content, so no word of the door
//! can read it as a value or set it; the door refuses a record that names it (see `HostUnit`).
//! Deviation: none. Limit: find-then-write is not one transaction; the host composition is the only writer of its store.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_objects::{By, Envelope, Query, Store, StoredObject, Write as StoreWrite};
use fs_record_words::Fields;

use crate::failure::of_error;
use crate::map::{content_of, fields_of};
use crate::sample::SAMPLE_LAYER;
use crate::shelf::{Layer, LayeredRecord, RecordName, RecordShelf, ShelfFuture, ShippedShelf};

/// The index field that says which layer a flat record is. Its name is no `PartName`, so no field of a kind can be called so.
pub(crate) const LAYER_FIELD: &str = "shelf.layer";
/// The index field that holds the record name of a layered row.
const NAME_FIELD: &str = "shelf.name";

/// Pattern: Adapter - the shelf over the flat store of the host; `by` is the origin its writes are recorded with.
#[derive(Clone)]
pub struct StoreShelf {
    store: Arc<dyn Store>,
    by: By,
}

impl StoreShelf {
    /// The shelf over `store`; its writes are made `by` (the host composition or the install identity).
    #[must_use]
    pub fn new(store: Arc<dyn Store>, by: By) -> Self {
        Self { store, by }
    }

    async fn row(
        &self,
        kind: &KindName,
        name: &RecordName,
        layer: Layer,
    ) -> Result<Option<StoredObject>, Refusal> {
        let query = Query::new()
            .of_type(kind.as_str())
            .with_index(NAME_FIELD, name.as_str())
            .with_index(LAYER_FIELD, layer.index_value());
        let mut rows = self.store.query(&query).await.map_err(|e| of_error(&e))?;
        Ok(if rows.is_empty() {
            None
        } else {
            Some(rows.swap_remove(0))
        })
    }

    async fn replace(
        &self,
        kind: &KindName,
        name: &RecordName,
        layer: Layer,
        fields: &Fields,
    ) -> Result<(), Refusal> {
        let mut object = match self.row(kind, name, layer).await? {
            Some(found) => found,
            None => Self::fresh(kind, name, layer),
        };
        object.content = content_of(fields);
        self.written(StoreWrite::Put {
            object,
            expect: None,
        })
        .await
    }

    /// A new row of the triple `(kind, name, layer)`, empty.
    fn fresh(kind: &KindName, name: &RecordName, layer: Layer) -> StoredObject {
        let envelope = Envelope::new(kind.as_str(), name.as_str());
        let mut row = StoredObject::new(envelope, kind.as_str(), content_of(&Fields::new()));
        row.index
            .insert(NAME_FIELD.into(), vec![name.as_str().to_owned()]);
        row.index
            .insert(LAYER_FIELD.into(), vec![layer.index_value().to_owned()]);
        row
    }

    async fn written(&self, write: StoreWrite) -> Result<(), Refusal> {
        self.store
            .write_by(&self.by, vec![write])
            .await
            .map(|_| ())
            .map_err(|e| of_error(&e))
    }

    async fn dropped(&self, row: Option<StoredObject>) -> Result<(), Refusal> {
        match row {
            Some(object) => {
                self.written(StoreWrite::Delete {
                    id: object.envelope.id,
                    expect: None,
                })
                .await
            }
            None => Ok(()),
        }
    }
}

impl RecordShelf for StoreShelf {
    fn get<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
    ) -> ShelfFuture<'a, Option<LayeredRecord>> {
        Box::pin(async move {
            let shipped = self.row(kind, name, Layer::Shipped).await?;
            let own = self.row(kind, name, Layer::Own).await?;
            if shipped.is_none() && own.is_none() {
                return Ok(None);
            }
            let mut record = LayeredRecord::new();
            for (layer, row) in [(Layer::Shipped, shipped), (Layer::Own, own)] {
                if let Some(object) = row {
                    record = record.with(layer, fields_of(&object.content));
                }
            }
            Ok(Some(record))
        })
    }

    fn put_own<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
        fields: Fields,
    ) -> ShelfFuture<'a, ()> {
        Box::pin(async move {
            if fields.is_empty() {
                let row = self.row(kind, name, Layer::Own).await?;
                return self.dropped(row).await;
            }
            self.replace(kind, name, Layer::Own, &fields).await
        })
    }

    fn names<'a>(&'a self, kind: &'a KindName) -> ShelfFuture<'a, Vec<RecordName>> {
        Box::pin(async move {
            let query = Query::new().of_type(kind.as_str());
            let rows = self.store.query(&query).await.map_err(|e| of_error(&e))?;
            let names: BTreeSet<RecordName> = rows
                .iter()
                .filter(|row| row.index.contains_key(LAYER_FIELD))
                .filter_map(|row| row.index.get(NAME_FIELD)?.first())
                .filter_map(|text| RecordName::parse(text).ok())
                .collect();
            Ok(names.into_iter().collect())
        })
    }
}

impl ShippedShelf for StoreShelf {
    fn put_shipped<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
        fields: Fields,
    ) -> ShelfFuture<'a, ()> {
        Box::pin(async move { self.replace(kind, name, Layer::Shipped, &fields).await })
    }

    fn remove_shipped<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
    ) -> ShelfFuture<'a, ()> {
        Box::pin(async move {
            match self.row(kind, name, Layer::Shipped).await? {
                Some(object) => self.dropped(Some(object)).await,
                None => Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "not-shipped")),
            }
        })
    }
}

/// The door never sets or changes the layer: a record that names the layer field is refused.
pub(crate) fn refuse_layer_named(fields: &Fields) -> Result<(), Refusal> {
    if fields.contains_key(LAYER_FIELD) {
        return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "layer-read-only"));
    }
    Ok(())
}

/// The door never writes the shipped layer: only the install path does, through [`ShippedShelf`]. A SAMPLE row (the fixed sample set
/// of the sample start) is read-only the same way: nobody writes it, the door refuses with the same word.
pub(crate) fn refuse_shipped_row(object: &StoredObject) -> Result<(), Refusal> {
    let shipped = object.index.get(LAYER_FIELD).is_some_and(|values| {
        values
            .iter()
            .any(|v| v == Layer::Shipped.index_value() || v == SAMPLE_LAYER)
    });
    if shipped {
        return Err(Refusal::saying(&kinds::FORBIDDEN, "shipped-layer"));
    }
    Ok(())
}
