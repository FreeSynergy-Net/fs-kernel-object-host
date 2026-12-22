//! A field value that IS the text object: one text in every language (`line` / `prose`), parsed once at the edge.
//!
//! Pattern: Parse, don't validate (one edge parser, [`TextEdit`], for a door write and a sample) over a Value Object
//! (`fs_types::Translated<V>`, AS2 `nameMap` / `contentMap`; no type of its own, no parts per language, never one picked language).
//! Deviation: none. INTERIM: the stored side (one `record_text` table) is NOT built here, the store has no hook for a table of the host
//! (see `CHANGELOG.md`); until it is, a `line` or `prose` field is read as a plain text field by the sheet reader.
//!
//! The host never picks a language for the caller and never applies a fallback chain (M8): every answer carries the FULL map; which
//! language a person reads is the text object's job ([`fs_types::Translated::show`]), told the viewer's chain by the form host.

pub(crate) mod args;
pub mod codec;
mod edit;
pub(crate) mod floor;
pub(crate) mod interim;
mod kind;
mod map;
mod plan;
mod registry;

pub use self::edit::{TextEdit, TextRefusal};
pub use self::kind::{TextKind, TextLimits};
pub use self::map::TextMap;
pub use self::plan::TextPlan;
pub use self::registry::{TextField, TextFields};
