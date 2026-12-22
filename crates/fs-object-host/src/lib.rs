//! The one host that serves any object kind described as data.
//!
//! Pattern: Adapter (word object -> handler per command key) over a Ports-and-Adapters store: the five shared write words live in
//! `fs-record-words` once; this crate puts them behind the door of a module process (`Handler<HostUnit>`, one per
//! `<kind>.<word>`) and the object store behind their port ([`HostUnit`]). Deviation: none.
//!
//! A kind NAME or a command KEY never stands in this code: both are data of the sheet (the resolved kind and the declared kind).
//! Rights are not here: the door asked before. What this crate decides at start is only whether it can serve at all (fail closed).

mod admit;
mod bindings;
mod by;
mod changes;
mod declare;
mod failure;
mod feed;
mod format_chars;
mod handler;
mod host;
mod host_offers;
mod limits;
mod map;
mod page;
mod part_args;
mod part_plan;
mod parts;
mod revert;
mod rights;
mod sample;
mod secret_args;
mod service;
mod sheet;
mod shelf;
mod start;
mod store_shelf;
mod text;
mod unit;

pub use self::admit::{Grants, HostVersion, SheetClaim, StaticGrants, admit, host_need};
pub use self::bindings::{Ancestry, Binding, BindingConflict, Bindings};
pub use self::declare::{audience_of, declaration_of, facts_of};
pub use self::handler::WordHandler;
pub use self::host::ObjectHost;
pub use self::host_offers::{
    BINDING_CONFLICT, HostOffers, NoLocks, SeatLocks, StaticBindings, WorkflowBindings,
};
pub use self::limits::{
    PARTS_DEFAULT_MAX, PARTS_HARD_MAX, SAMPLE_BLOB_MAX, SAMPLES_FILE_MAX, SHEET_FILE_MAX,
    TEXT_LANGUAGES_DEFAULT, TEXT_LANGUAGES_HARD_MAX, TEXT_TOTAL_DEFAULT, TEXT_TOTAL_HARD_MAX,
    reason,
};
pub use self::parts::{Composed, PartKinds, PartLimits};
pub use self::rights::HostRights;
pub use self::sample::confined_sample_file;
pub use self::secret_args::SecretArgs;
pub use self::service::{HostService, MODULES_DIR};
pub use self::sheet::{JsonSheet, SheetSource};
pub use self::shelf::{
    Layer, LayeredRecord, RecordName, RecordShelf, ShelfFuture, ShippedShelf, Source, Sourced,
};
pub use self::start::{
    DeclaredParam, HostedKind, Natives, StartProblem, handlers_of, handlers_with_parts,
    shipped_words, with_natives,
};
pub use self::store_shelf::StoreShelf;
pub use self::text::codec as text_codec;
pub use self::text::{
    TextEdit, TextField, TextFields, TextKind, TextLimits, TextMap, TextPlan, TextRefusal,
};
pub use self::unit::{Added, HostUnit};
