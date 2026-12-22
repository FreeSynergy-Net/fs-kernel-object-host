//! Who reads: the person a request acts for and the seat it sits in.
//!
//! Pattern: Value Object (made ONCE from the context of the connection, in this one place) - a person-started run reads as that
//! person, an AI seat or an AI-started run reads as the AI actor (it must itself pass `sees` AND `ai_access`), a run never reads as the
//! union of both (W-3). An AI passes `owner` only for records its initiator owns and every other source only where the AI ACTOR itself is
//! named (invited): it never rides on the initiating person's grants. A module seat, a bot and a sender the door could not place read as nobody. Deviation: none.

use fs_kernel_interfaces::module::{Context, Initiator};
use fs_kernel_types::BasicValue as _;

/// The seat a reader sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Seat {
    /// A person, themselves or through a run a person started.
    Person,
    /// An AI seat, or a run an AI started: it acts for a person but is never that person's group member (S4).
    Ai,
    /// Nobody the host can place: a module seat, a bot, what the door could not tell. It sees nothing.
    Unplaced,
    /// The read link of a neighbour module (the door-made seat, `fs_rpc::NeighbourMark`): no person, so no source matches it by name; only a
    /// `published` source admits it, and only for reading.
    Neighbour,
}

/// Pattern: Value Object - who reads, as the host asks `sees` about them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reader {
    person: String,
    /// The name the sources match: the person for a person, the AI ACTOR for an AI (never the initiating person).
    named: String,
    seat: Seat,
}

impl Reader {
    /// The reader of a connection: the person from the connection (never from an argument) and the seat the initiator says.
    #[must_use]
    pub fn of(cx: &Context) -> Self {
        let seat = if neighbour_seat(cx) {
            Seat::Neighbour
        } else {
            match cx.initiator() {
                Initiator::Person => Seat::Person,
                Initiator::Ai => Seat::Ai,
                _ => Seat::Unplaced,
            }
        };
        let person = cx.person().id.canonical();
        let named = if seat == Seat::Ai {
            crate::by::actor_of(cx)
        } else {
            person.clone()
        };
        Self {
            person,
            named,
            seat,
        }
    }

    /// A person (the rows and the kit make readers by name).
    #[must_use]
    pub fn person_named(person: &str) -> Self {
        Self::new(person, Seat::Person)
    }

    /// An AI acting for `person`, named `actor` (the AI actor id a record can invite).
    #[must_use]
    pub fn ai_for(person: &str, actor: &str) -> Self {
        Self {
            person: person.into(),
            named: actor.into(),
            seat: Seat::Ai,
        }
    }

    /// A reader of `person` in `seat`.
    #[must_use]
    pub fn new(person: &str, seat: Seat) -> Self {
        Self {
            person: person.into(),
            named: person.into(),
            seat,
        }
    }

    /// The person this reader acts for; `None` for a reader nobody can place (it never matches a field).
    #[must_use]
    pub fn person(&self) -> Option<&str> {
        self.placed().then_some(self.person.as_str())
    }

    /// The name the field-matching sources compare: the person for a person, the AI actor for an AI; `None` for a reader nobody can place.
    #[must_use]
    pub fn named(&self) -> Option<&str> {
        self.placed().then_some(self.named.as_str())
    }

    /// Whether the reader is a person or an AI for a person (a neighbour seat and an unplaced sender are nobody).
    fn placed(&self) -> bool {
        matches!(self.seat, Seat::Person | Seat::Ai)
    }

    /// The seat.
    #[must_use]
    pub fn seat(&self) -> Seat {
        self.seat
    }

    /// The `Initiator` this reader stands for (what the AI ceiling asks).
    #[must_use]
    pub fn initiator(&self) -> Initiator {
        match self.seat {
            Seat::Person => Initiator::Person,
            Seat::Ai => Initiator::Ai,
            Seat::Unplaced | Seat::Neighbour => Initiator::Unknown,
        }
    }
}

/// Whether `cx` is the seat of a read link between modules on a LIVING connection: the mark the door makes (`fs_rpc::NeighbourMark`) and a
/// link that has not ended. The ONE place both the reader and the rights rule ask; a dead link is nobody.
pub(crate) fn neighbour_seat(cx: &Context) -> bool {
    fs_rpc::NeighbourMark::of(cx) && cx.link().living()
}
