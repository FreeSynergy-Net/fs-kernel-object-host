//! The fixed sample set of a module: the records its package ships as `samples.toml`, served read-only by the sample start.
//!
//! Pattern: Template Method (the sample start of [`crate::HostService`] keeps its steps and gains one: the sample step) over a Port (the
//! sample file is a read-only IMPORT source, TOML, read once at start) - each record goes through the ordinary unit of work, with the
//! checks every write passes, and is marked as a SAMPLE row (`shelf.layer = sample`, like a shipped row: read-only, never in a real
//! store). Deviation: none.
//!
//! The file lives at the package root beside the sheet (`<module>/samples.toml`); bytes a record names live in `<module>/samples/`.
//! No file is a sample start as before (empty), never an error. A bad file or a bad record is NO START with a named reason, and the
//! half-filled store is dropped with the start (fail closed). `open()` never reads the file.

mod confine;
mod ids;
mod read;
mod seed;

pub use self::confine::confined_sample_file;
pub(crate) use self::ids::Sampling;
pub(crate) use self::read::SampleSet;

/// The value of the layer index field of a sample row (the other two, `shipped` and `own`, are [`crate::Layer`]'s). Written ONCE here.
pub(crate) const SAMPLE_LAYER: &str = "sample";

/// Marks every row of `writes` as a sample row (a part is one too): told apart by the index field the door never lets a caller set.
pub(crate) fn mark_sample(writes: &mut [fs_objects::Write]) {
    for write in writes {
        if let fs_objects::Write::Put { object, .. } = write {
            object.index.insert(
                crate::store_shelf::LAYER_FIELD.into(),
                vec![SAMPLE_LAYER.into()],
            );
        }
    }
}
