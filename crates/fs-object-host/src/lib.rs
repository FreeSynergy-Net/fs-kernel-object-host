//! The one host that serves any object kind described as data.
//!
//! Pattern: Adapter (word object -> handler per command key) over a Ports-and-Adapters store: the five shared write words live in
//! `fs-record-words` once; this crate puts them behind the door of a module process (`Handler<HostUnit>`, one per
//! `<kind>.<word>`) and the object store behind their port ([`HostUnit`]). Deviation: none.
//!
//! A kind NAME or a command KEY never stands in this code: both are data of the sheet (the resolved kind and the declared kind).
//! Rights are not here: the door asked before. What this crate decides at start is only whether it can serve at all (fail closed).

mod failure;
mod handler;
mod map;
mod start;
mod unit;

pub use self::handler::WordHandler;
pub use self::start::{HostedKind, StartProblem, handlers_of, shipped_words};
pub use self::unit::HostUnit;
