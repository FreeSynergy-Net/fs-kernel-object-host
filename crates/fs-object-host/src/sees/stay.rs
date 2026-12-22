//! `by = "<join kind>"`: a person is seen through the join records that point AT this record (or at the record its `on` field names),
//! optionally inside a time window (a Conversation's Memberships; a Message from the join time on).
//!
//! Pattern: Strategy object of [`SeesSource`]. It is a REVERSE reference: the join record's `of` field holds the target, its `who` field the
//! person. T-2: a person can join, leave and rejoin, so the answer is the UNION of ALL their join records for the target, never the last.
//! T-1: the three times of a window are host-stamped (checked read-only at start), so no client sets them. The lookup reads the join
//! kind once per request and is bounded by the scan ceiling (S7). Deviation: none.

use async_trait::async_trait;
use fs_objects::{StoredObject, Timestamp};

use super::source::{Grant, GrantKind, Look, SeesSource};
use crate::map::{fields_of, record_id};

/// The window of a join: which of the record's times the stay covers.
pub struct Window {
    /// The timestamp field of THIS record that is compared (a message's `sent`).
    pub at: String,
    /// The timestamp field of the join record where the stay begins (`joinedAt`).
    pub from: String,
    /// The timestamp field of the join record where a closed stay ended (`leftAt`); an open stay has none.
    pub until: Option<String>,
    /// The boolean field of the join record that lifts the beginning (`sharedHistory`): the history before the join is seen too.
    pub unless: Option<String>,
}

/// What the join kind and the rule name.
pub struct Stay {
    pub(crate) join: String,
    pub(crate) of: String,
    pub(crate) who: String,
    pub(crate) on: Option<String>,
    pub(crate) window: Option<Window>,
}

fn time(texts: Option<&Vec<String>>) -> Option<Timestamp> {
    texts?.first()?.parse().ok()
}

impl Stay {
    fn covers(window: &Window, at: Timestamp, join: &StoredObject) -> bool {
        let fields = fields_of(&join.content);
        let Some(from) = time(fields.get(&window.from)) else {
            return false;
        };
        let until = window.until.as_ref().map(|f| fields.get(f));
        // A closed stay names its end; a value that is there but unreadable is no stay (fail closed).
        let ended = match until {
            Some(Some(texts)) if !texts.is_empty() => match time(Some(texts)) {
                Some(end) => Some(end),
                None => return false,
            },
            _ => None,
        };
        let shared = window.unless.as_ref().is_some_and(|f| {
            fields
                .get(f)
                .is_some_and(|v| v.first().is_some_and(|t| t == "true"))
        });
        (at >= from || shared) && ended.is_none_or(|end| at < end)
    }
}

#[async_trait(?Send)]
impl SeesSource for Stay {
    async fn admits(&self, look: Look<'_>, record: &StoredObject) -> bool {
        let Some(person) = look.reader.named() else {
            return false;
        };
        let fields = fields_of(&record.content);
        let targets = match &self.on {
            Some(field) => fields.get(field).cloned().unwrap_or_default(),
            None => vec![record_id(record.envelope.id)],
        };
        let at = match &self.window {
            Some(window) => match time(fields.get(&window.at)) {
                Some(at) => Some(at),
                None => return false,
            },
            None => None,
        };
        let Some(joins) = look
            .session
            .scan(look.store, &self.join, look.sees.limits().scan())
            .await
        else {
            return false;
        };
        joins.iter().any(|join| {
            let of = fields_of(&join.content);
            let points = of
                .get(&self.of)
                .is_some_and(|v| v.iter().any(|t| targets.contains(t)));
            let theirs = of
                .get(&self.who)
                .is_some_and(|v| v.iter().any(|t| t == person));
            points
                && theirs
                && match (&self.window, at) {
                    (Some(window), Some(at)) => Self::covers(window, at, join),
                    _ => true,
                }
        })
    }

    async fn names_others(&self, look: Look<'_>, record: &StoredObject, owner: &str) -> bool {
        let fields = fields_of(&record.content);
        let targets = match &self.on {
            Some(field) => fields.get(field).cloned().unwrap_or_default(),
            None => vec![record_id(record.envelope.id)],
        };
        let Some(joins) = look
            .session
            .scan(look.store, &self.join, look.sees.limits().scan())
            .await
        else {
            return true;
        };
        joins.iter().any(|join| {
            let of = fields_of(&join.content);
            of.get(&self.of)
                .is_some_and(|v| v.iter().any(|t| targets.contains(t)))
                && of
                    .get(&self.who)
                    .is_some_and(|v| v.iter().any(|t| t != owner))
        })
    }

    fn grants(&self) -> Vec<Grant> {
        self.on
            .iter()
            .map(|field| Grant::new(field, GrantKind::Record))
            .collect()
    }
}
