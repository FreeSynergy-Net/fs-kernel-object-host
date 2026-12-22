//! Runs the kit: make the world of a sheet, run every derived row.
//!
//! Pattern: Template Method (read the sheet, make the world, run the rows; the reason of a refusal decides exit 2 or 3). Deviation: none.

use std::path::Path;

use super::outcome::Outcome;
use super::rows;
use super::world::World;
use crate::HostService;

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
    let (Some(name), Some(parent)) = (folder.file_name().and_then(|n| n.to_str()), folder.parent())
    else {
        return Outcome::Unreadable("usage: fs-object-host kit <module folder>".into());
    };
    match HostService::new(name, parent.to_path_buf()) {
        Ok(service) => run_with(&service),
        Err(why) => Outcome::Unreadable(why.to_string()),
    }
}
