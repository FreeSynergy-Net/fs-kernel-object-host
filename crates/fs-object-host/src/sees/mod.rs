//! Who sees which record, and how far an AI may go: the per-record `sees` rules and the `ai_access` ceiling.
//!
//! Pattern: Specification (one rule per kind, built from `SeesSource` objects; one ceiling per kind) behind ONE decision function,
//! [`Sees::allows`], that every read path, every write and every native asks. Deviation: the group membership comes through a port
//! ([`GroupRights`]) whose real adapter is the group module's, not released yet; the live feed has no reader at this layer (see
//! the CHANGELOG).

mod access;
mod allows;
mod groups;
mod guard;
mod limits;
mod parse;
mod people;
mod policy;
mod reader;
mod reading;
mod source;
mod sources;
mod stay;
#[cfg(test)]
mod tests;
mod through;
mod writes;

pub use self::access::{
    AiAccess, AiCeilings, CeilingLowering, FixedLowering, NoLowering, PERSON_ONLY_WORDS,
};
pub use self::allows::Sees;
pub use self::groups::{GroupRights, NoGroups, StaticGroups};
pub use self::guard::Guard;
pub use self::limits::{
    SEES_HOPS_DEFAULT, SEES_HOPS_HARD_MAX, SEES_SCAN_DEFAULT, SEES_SCAN_HARD_MAX,
    SeesLimitOverCeiling, SeesLimits,
};
pub(crate) use self::parse::rules_of;
pub use self::people::People;
pub use self::policy::Policy;
pub(crate) use self::reader::neighbour_seat;
pub use self::reader::{Reader, Seat};
pub(crate) use self::reading::Reading;
pub use self::source::{Grant, GrantKind, Look, SeesSource, Session};
pub use self::sources::{Published, SelfOnly, Shipped};
pub use self::stay::{Stay, Window};
pub use self::through::Through;
