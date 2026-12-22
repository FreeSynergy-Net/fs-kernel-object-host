//! What the kit answers: the lines, the exit code and the text to print.
//!
//! Pattern: Value Object (`Outcome`, `Line`) - the exit codes 0/1/2/3 are written in ONE place, [`Outcome::code`]. Deviation: none.

use std::fmt::{self, Write as _};

/// One line of the kit's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Whether the row held.
    pub ok: bool,
    /// The row's name (`sees.stranger`).
    pub row: &'static str,
    /// What it was about: `<kind key>.<word>`.
    pub about: String,
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = if self.ok { "ok" } else { "FAIL" };
        write!(f, "{word} {} {}", self.row, self.about)
    }
}

/// What the kit ended with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The rows ran: every line, ok or not.
    Ran(Vec<Line>),
    /// The sheet could not be read (usage, io, not a trusted place).
    Unreadable(String),
    /// The sheet is read but the host would not start on it (the reason word).
    NoStart(String),
}

impl Outcome {
    /// The exit code: 0 all ok, 1 a row failed, 2 unreadable, 3 no start.
    #[must_use]
    pub fn code(&self) -> u8 {
        match self {
            Self::Ran(lines) if lines.iter().all(|l| l.ok) => 0,
            Self::Ran(_) => 1,
            Self::Unreadable(_) => 2,
            Self::NoStart(_) => 3,
        }
    }

    /// The lines to print: one per row, or the one reason line.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Ran(lines) => lines.iter().fold(String::new(), |mut out, l| {
                let _ = writeln!(out, "{l}");
                out
            }),
            Self::Unreadable(why) => format!("unreadable {why}\n"),
            Self::NoStart(why) => format!("no-start {why}\n"),
        }
    }
}
