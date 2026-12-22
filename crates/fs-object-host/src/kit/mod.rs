//! The generated sheet kit: `fs-object-host kit <module folder>` runs the rows a sheet's own data implies against an in-memory host.
//!
//! Pattern: Conformance kit (Template Method: load the sheet, make a world, run the derived rows, print one line per row) - the rows are
//! derived from the sheet's data (`sees`, `ai_access`, read-only fields, the declared audiences), so a data-only module repo proves
//! its own sheet without a test of its own. The kit builds its witnesses from the sheet's JSON itself (an independent reading of the
//! grammar), so it also checks the host's reading of it. Output `ok <row> <kind>.<word>` or `FAIL <row> <kind>.<word>`; exit 0 all ok,
//! 1 a row failed, 2 the sheet could not be read (usage, io, not a trusted place), 3 the sheet is no start. Deviation: none.

mod outcome;
mod part_rows;
mod rows;
mod run;
mod witness;
mod word_rows;
mod world;

pub use self::outcome::{Line, Outcome};
pub use self::run::{may_run_checkout, run, run_checkout, run_with};
