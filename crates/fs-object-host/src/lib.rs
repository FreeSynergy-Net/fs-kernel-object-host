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
mod checkers;
mod declare;
mod definer;
mod failure;
mod feed;
mod form_entries;
mod format_chars;
mod handler;
mod history_kinds;
mod host;
mod host_access;
mod host_offers;
#[cfg(feature = "test-support")]
mod host_open;
mod kit;
mod limits;
mod map;
mod native_inherit;
mod native_source;
mod page;
mod page_source;
mod part_args;
mod part_plan;
mod parts;
mod projection;
mod revert;
mod rights;
mod sample;
mod secret_args;
mod sees;
mod service;
mod service_door;
mod service_memory;
mod sheet;
mod sheet_sees;
mod sheet_words;
mod shelf;
mod start;
mod store_shelf;
mod text;
mod unit;

pub use self::admit::{Grants, HostVersion, SheetClaim, StaticGrants, admit, host_need};
pub use self::bindings::{Ancestry, Binding, BindingConflict, Bindings};
pub use self::checkers::{CheckFault, CheckOutcome, CheckerRegistry};
pub use self::declare::{
    audience_for, audience_of, declaration_of, declaration_under, facts_of, facts_under,
};
pub use self::definer::program_refusal;
pub use self::form_entries::derived_forms;
pub use self::handler::WordHandler;
pub use self::host::ObjectHost;
pub use self::host_offers::{
    BINDING_CONFLICT, HostOffers, NoLocks, SeatLocks, StaticBindings, WorkflowBindings,
};
pub use self::kit::{
    Line as KitLine, Outcome as KitOutcome, may_run_checkout, run as run_kit,
    run_checkout as run_kit_checkout, run_with as run_kit_with,
};
pub use self::limits::{
    PARTS_DEFAULT_MAX, PARTS_HARD_MAX, SAMPLE_BLOB_MAX, SAMPLES_FILE_MAX, SHEET_FILE_MAX,
    TEXT_LANGUAGES_DEFAULT, TEXT_LANGUAGES_HARD_MAX, TEXT_TOTAL_DEFAULT, TEXT_TOTAL_HARD_MAX,
    reason,
};
pub use self::native_source::{NativeParts, NativeSource, NativeWord};
pub use self::page_source::PageSource;
pub use self::parts::{Composed, PartKinds, PartLimits};
pub use self::projection::{Match, ProjectedPage, ProjectedRow, Projections};
pub use self::rights::HostRights;
pub use self::sample::confined_sample_file;
pub use self::secret_args::SecretArgs;
pub use self::sees::{
    AiAccess, AiCeilings, CeilingLowering, FixedLowering, Grant, GrantKind, GroupRights, Guard,
    Look, NoGroups, NoLowering, PERSON_ONLY_WORDS, People, Policy, Published, Reader,
    SEES_HOPS_DEFAULT, SEES_HOPS_HARD_MAX, SEES_SCAN_DEFAULT, SEES_SCAN_HARD_MAX, Seat, Sees,
    SeesLimitOverCeiling, SeesLimits, SeesSource, SelfOnly, Session, Shipped, StaticGroups, Stay,
    Through, Window,
};
pub use self::service::{HostService, MODULES_DIR};
pub use self::sheet::{JsonSheet, SheetSource};
pub use self::shelf::{
    Layer, LayeredRecord, RecordName, RecordShelf, ShelfFuture, ShippedShelf, Source, Sourced,
};
pub use self::start::{
    DeclaredParam, HostedKind, Natives, StartProblem, handlers_of, handlers_policed,
    handlers_with_parts, shipped_words, with_natives,
};
pub use self::store_shelf::StoreShelf;
pub use self::text::codec as text_codec;
pub use self::text::{
    TextEdit, TextField, TextFields, TextKind, TextLimitOverCeiling, TextLimits, TextMap, TextPlan,
    TextRefusal,
};
pub use self::unit::{Added, HostPage, HostRecord, HostUnit, LIST_PAGE_MAX, ListCursor, Trashed};
