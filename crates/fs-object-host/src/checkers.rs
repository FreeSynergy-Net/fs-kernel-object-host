//! The checker registry: the kind NAME a field says (`of = "email-address"`) -> the check of that kind.
//!
//! Pattern: Registry (a closed, compiled-in table; no plugin loading) over `BasicValue::check`, the one entry point of every
//! checker. The names are the name table of the value kinds (`.scratch/c15/PAPER-value-kind-names-2026-12-24.md`, accepted by pair 1
//! 24.12.2026); the host owns no name of its own. Today every entry is backed by the checker in `fs-kernel-types`; moving the code
//! later (the format children) changes the one `use` and the `crate_of` words of this file, never a sheet. Deviation: none.
//!
//! The kind checker runs IN ADDITION to the basic check of the field, never instead. A name that is not here is no checker: the
//! caller refuses the sheet (`host.sheet.of-unknown-kind`) or, at run time, the write (`host.check.missing`); "unchecked" is never
//! "accepted". The answer of a failed check is a stable RULE code (the code of the first rule broken) and never the value.

use fs_kernel_types::{
    BasicType, BasicValue, DateTime, EmailAddress, Gtin, Language, MediaTypeName, PhoneNumber,
    TimeZoneName,
};

/// Why a value is no value of the kind: the stable rule code (the first rule broken). Never the text that was checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckFault {
    rule: &'static str,
}

impl CheckFault {
    /// The stable code of the rule (a translation-key suffix, never shown as it is).
    #[must_use]
    pub const fn rule(&self) -> &'static str {
        self.rule
    }
}

/// The answer of a check, three-valued on purpose: "no checker" is its OWN word, so it can never be mistaken for "accepted" (an
/// `Option<Result<..>>` invites `unwrap_or(Ok(()))`). Only [`CheckOutcome::Accepted`] says yes; the caller refuses on the other two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "an unread check outcome accepts nothing"]
pub enum CheckOutcome {
    /// A checker of that kind exists and the value passed.
    Accepted,
    /// A checker of that kind exists and the value broke a rule.
    Refused(CheckFault),
    /// No checker of that name: the caller refuses the sheet (`host.sheet.of-unknown-kind`) or the write (`host.check.missing`).
    NoChecker,
}

impl CheckOutcome {
    /// Whether the value may be written: true ONLY for [`CheckOutcome::Accepted`].
    #[must_use]
    pub const fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// One entry: the kind name, the value basic it narrows, the crate that backs it (for the wasm list), the check.
struct Entry {
    name: &'static str,
    basic: BasicType,
    crate_of: &'static str,
    check: fn(&str) -> Result<(), fs_kernel_types::TypeProblem>,
}

macro_rules! entry {
    ($name:literal, $ty:ty) => {
        Entry {
            name: $name,
            basic: <$ty as BasicValue>::KIND,
            crate_of: "fs-kernel-types",
            check: <$ty as BasicValue>::check,
        }
    };
}

/// The kinds with a checker today (11 are named in the table; the four whose code has no `BasicValue` entry yet - `geo-point`,
/// `quantity`, `currency-code`, `decimal-number` - are NOT here, so a sheet naming one is refused, never accepted unchecked).
const TABLE: [Entry; 7] = [
    entry!("email-address", EmailAddress),
    entry!("phone-number", PhoneNumber),
    entry!("date-time", DateTime),
    entry!("time-zone", TimeZoneName),
    entry!("language-tag", Language),
    entry!("media-type", MediaTypeName),
    entry!("gtin", Gtin),
];

fn entry(kind: &str) -> Option<&'static Entry> {
    TABLE.iter().find(|e| e.name == kind)
}

/// The registry the host holds (one value, built once; cheap to copy around).
#[derive(Clone, Copy, Debug, Default)]
pub struct CheckerRegistry;

impl CheckerRegistry {
    /// The registry of the checkers compiled into this host.
    #[must_use]
    pub const fn standard() -> Self {
        Self
    }

    /// Whether a checker of this name exists.
    #[must_use]
    pub fn knows(self, kind: &str) -> bool {
        entry(kind).is_some()
    }

    /// The value basic the kind narrows: a field's basic word must fit it, or the sheet is refused (`of` only narrows).
    #[must_use]
    pub fn value_basic(self, kind: &str) -> Option<BasicType> {
        entry(kind).map(|e| e.basic)
    }

    /// Check `text` as a value of `kind`: [`CheckOutcome::NoChecker`] when no such checker exists (the caller refuses; never accepts),
    /// [`CheckOutcome::Refused`] with the rule broken, or [`CheckOutcome::Accepted`].
    pub fn check(self, kind: &str, text: &str) -> CheckOutcome {
        let Some(e) = entry(kind) else {
            return CheckOutcome::NoChecker;
        };
        match (e.check)(text) {
            Ok(()) => CheckOutcome::Accepted,
            Err(problem) => CheckOutcome::Refused(CheckFault {
                rule: problem.code(),
            }),
        }
    }

    /// The names of the kinds that have a checker, in table order.
    pub fn names(self) -> impl Iterator<Item = &'static str> {
        TABLE.iter().map(|e| e.name)
    }

    /// The crates that back a checker (for the test that holds them equal to `data/wasm-crates.toml`).
    pub fn backing_crates(self) -> impl Iterator<Item = &'static str> {
        TABLE.iter().map(|e| e.crate_of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_kind_checks_in_addition_to_nothing_else() {
        let r = CheckerRegistry::standard();
        assert!(r.check("email-address", "a@example.org").is_accepted());
        assert!(matches!(
            r.check("email-address", "not an address"),
            CheckOutcome::Refused(_)
        ));
    }

    #[test]
    fn an_unknown_kind_is_no_checker_never_unchecked_accepted() {
        let r = CheckerRegistry::standard();
        assert_eq!(r.check("no-such-kind", "x"), CheckOutcome::NoChecker);
        assert!(
            !r.check("no-such-kind", "x").is_accepted(),
            "no checker is never accepted"
        );
        assert!(
            !r.knows("quantity"),
            "named in the table, no BasicValue entry yet"
        );
    }

    #[test]
    fn a_fault_names_the_rule_and_never_the_value() {
        let r = CheckerRegistry::standard();
        let CheckOutcome::Refused(fault) = r.check("gtin", "4006381333932") else {
            panic!("a wrong check digit is refused");
        };
        assert!(!fault.rule().contains("4006381333932"));
        assert_ne!(fault.rule(), "");
        assert!(
            r.check("gtin", "4006381333931").is_accepted(),
            "a right check digit"
        );
    }

    #[test]
    fn every_kind_has_a_value_basic_and_every_entry_is_named_once() {
        let r = CheckerRegistry::standard();
        let names: Vec<_> = r.names().collect();
        for n in &names {
            assert!(r.value_basic(n).is_some());
            assert_eq!(names.iter().filter(|m| *m == n).count(), 1, "{n} twice");
        }
    }

    #[test]
    fn a_valid_and_an_invalid_value_of_each_kind() {
        let r = CheckerRegistry::standard();
        for (kind, good, bad) in [
            ("email-address", "a@example.org", "nope"),
            ("phone-number", "+4930123456", "abc"),
            ("date-time", "2026-11-10T09:30:00+01:00", "yesterday"),
            ("time-zone", "Europe/Berlin", "/ x"),
            ("language-tag", "de-DE", "not a tag!"),
            ("media-type", "image/png", "png"),
            ("gtin", "4006381333931", "4006381333932"),
        ] {
            assert!(r.check(kind, good).is_accepted(), "{kind} good");
            assert!(
                matches!(r.check(kind, bad), CheckOutcome::Refused(_)),
                "{kind} bad"
            );
        }
    }
}
