//! The AI access ceiling of a kind (`ai_access`): `no`, `read` or `write`, and the ONE place that turns it into a decision.
//!
//! Pattern: Specification (the ceiling is one small ordered object, `No < Read < Write`; nothing branches per level) + Strategy
//! (`CeilingLowering` is the port of a stricter instance setting, A-3). The ceiling is the MOST a kind allows, never a grant (A-1): the
//! rights and the permit of the door still decide. Deviation: none.

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_interfaces::module::Initiator;

/// Pattern: Value Object - how far an AI may go with the records of a kind. Ordered, so "at least read" is one comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AiAccess {
    /// An AI sees none and writes none (the default of a sheet that says nothing).
    #[default]
    No,
    /// An AI reads (get, list, find, feed), never writes.
    Read,
    /// An AI reads and writes the reversible words.
    Write,
}

/// The words an AI never sends under ANY ceiling: they cannot be undone, so every AI write stays reversible by the person (A-4).
/// A security floor, not a setting: stricter yes, weaker never.
pub const PERSON_ONLY_WORDS: &[&str] = &["purge"];

impl AiAccess {
    /// The ceiling a sheet word names; `None` for any other word (a bool, another case, nothing).
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        match word {
            "no" => Some(Self::No),
            "read" => Some(Self::Read),
            "write" => Some(Self::Write),
            _ => None,
        }
    }

    /// The word of the sheet.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Read => "read",
            Self::Write => "write",
        }
    }

    /// Whether an AI may read.
    #[must_use]
    pub fn reads(self) -> bool {
        self >= Self::Read
    }

    /// Whether an AI may write (the words of [`PERSON_ONLY_WORDS`] excepted, see [`AiCeilings::admits_write`]).
    #[must_use]
    pub fn writes(self) -> bool {
        self >= Self::Write
    }
}

/// Pattern: Strategy (port) - a person's or an admin's setting that LOWERS the ceiling of a kind for their data or instance. It can
/// never raise it: [`AiCeilings`] takes the lower of the two (A-3).
pub trait CeilingLowering: Send + Sync {
    /// The ceiling this instance allows for the kind of type `kind`, given the sheet's `sheet`. A value above `sheet` is ignored.
    fn lowered(&self, kind: &str, sheet: AiAccess) -> AiAccess;
}

/// The instance setting that lowers nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLowering;

impl CeilingLowering for NoLowering {
    fn lowered(&self, _kind: &str, sheet: AiAccess) -> AiAccess {
        sheet
    }
}

/// A fixed lowering for every kind (the fake of the rows and of the kit).
#[derive(Clone, Copy, Debug)]
pub struct FixedLowering(pub AiAccess);

impl CeilingLowering for FixedLowering {
    fn lowered(&self, _kind: &str, _sheet: AiAccess) -> AiAccess {
        self.0
    }
}

/// Pattern: Registry - the ceiling of every hosted kind, by type name, under the instance's lowering.
#[derive(Clone)]
pub struct AiCeilings {
    by_type: BTreeMap<String, AiAccess>,
    lowering: Arc<dyn CeilingLowering>,
}

impl Default for AiCeilings {
    fn default() -> Self {
        Self::of(BTreeMap::new())
    }
}

impl AiCeilings {
    /// The ceilings of the sheet (type name -> ceiling); a kind not named is `no`.
    #[must_use]
    pub fn of(by_type: BTreeMap<String, AiAccess>) -> Self {
        Self {
            by_type,
            lowering: Arc::new(NoLowering),
        }
    }

    /// The same ceilings under the instance's lowering.
    #[must_use]
    pub fn lowered_by(mut self, lowering: Arc<dyn CeilingLowering>) -> Self {
        self.lowering = lowering;
        self
    }

    /// The ceiling in force for the kind of type `kind`: the sheet's, never above it, lowered by the instance (A-3).
    #[must_use]
    pub fn effective(&self, kind: &str) -> AiAccess {
        let sheet = self.by_type.get(kind).copied().unwrap_or_default();
        sheet.min(self.lowering.lowered(kind, sheet))
    }

    /// Whether a sender started by `who` may READ the records of `kind`: a person always (the rights decide), an AI under `read`
    /// and `write`, nobody else (a module seat, a bot and what the door could not tell are never asked here as readers).
    #[must_use]
    pub fn admits_read(&self, kind: &str, who: Initiator) -> bool {
        match who {
            Initiator::Person => true,
            Initiator::Ai => self.effective(kind).reads(),
            _ => false,
        }
    }

    /// Whether a sender started by `who` may send the write word `word` for `kind`. The ONE place of the sentence: a person yes
    /// (the door's rights follow), an AI only under `write` and never a [`PERSON_ONLY_WORDS`] word, bots, module seats and
    /// unplaceable senders under no value.
    #[must_use]
    pub fn admits_write(&self, kind: &str, word: &str, who: Initiator) -> bool {
        match who {
            Initiator::Person => true,
            Initiator::Ai => self.effective(kind).writes() && !PERSON_ONLY_WORDS.contains(&word),
            _ => false,
        }
    }

    /// Whether an AI may send `word` for `kind` at all (what the declaration says: open to an AI or barred).
    #[must_use]
    pub fn opens_word(&self, kind: &str, word: &str) -> bool {
        self.admits_write(kind, word, Initiator::Ai)
    }
}
