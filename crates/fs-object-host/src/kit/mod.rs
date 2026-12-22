//! The generated sheet kit: `fs-object-host kit <module folder>` runs the rows a sheet's own data implies against an in-memory host.
//!
//! Pattern: Conformance kit (Template Method: load the sheet, make a world, run the derived rows, print one line per row) - the rows are
//! derived from the sheet's data (`sees`, `ai_access`, read-only fields, the declared audiences), so a data-only module repo proves
//! its own sheet without a test of its own. The kit builds its witnesses from the sheet's JSON itself (an independent reading of the
//! grammar), so it also checks the host's reading of it. Output `ok <row> <kind>.<word>` or `FAIL <row> <kind>.<word>`; exit 0 all ok,
//! 1 a row failed, 2 the sheet could not be read (usage, io, not a trusted place), 3 the sheet is no start. Deviation: none.

use std::fmt;
use std::path::Path;

use crate::HostService;

mod rows;
mod witness;
mod world;

use self::world::World;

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
            Self::Ran(lines) => lines.iter().map(|l| format!("{l}\n")).collect(),
            Self::Unreadable(why) => format!("unreadable {why}\n"),
            Self::NoStart(why) => format!("no-start {why}\n"),
        }
    }
}

/// The reasons that mean the sheet could not be READ (the rest of a refusal is a sheet that is read but no start).
const UNREADABLE: &[&str] = &[
    "host.sheet.not-trusted",
    "host.sheet.too-large",
    "host.sheet.unreadable",
    "host.sheet.missing",
    "host.sheet.forms-unreadable",
];

/// Runs the kit over the module folder `folder` (the folder that holds `catalog/commands.json`) with the places of `service`.
#[must_use]
pub fn run_with(service: &HostService) -> Outcome {
    let world = match World::of(service) {
        Ok(world) => world,
        Err(why) => {
            return if UNREADABLE.iter().any(|r| why.contains(r)) {
                Outcome::Unreadable(why)
            } else {
                Outcome::NoStart(why)
            };
        }
    };
    Outcome::Ran(rows::all(&world))
}

/// Runs the kit over `folder` with the standard system places (the binary's way).
#[must_use]
pub fn run(folder: &Path) -> Outcome {
    let (Some(name), Some(parent)) = (
        folder.file_name().and_then(|n| n.to_str()),
        folder.parent(),
    ) else {
        return Outcome::Unreadable("usage: fs-object-host kit <module folder>".into());
    };
    match HostService::new(name, parent.to_path_buf()) {
        Ok(service) => run_with(&service),
        Err(why) => Outcome::Unreadable(why.to_string()),
    }
}
