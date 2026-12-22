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

/// Whether the kit may run over a checkout for this user: never as the system owner (root), so a tool run by an administrator or by
/// an AI under root never reads a user's folder with the user's own trust. Windows: the process token is not asked here (card).
#[must_use]
pub fn may_run_checkout(is_system_owner: bool) -> bool {
    !is_system_owner
}

#[cfg(unix)]
fn is_system_owner() -> bool {
    rustix::process::geteuid().is_root()
}

#[cfg(not(unix))]
fn is_system_owner() -> bool {
    false
}

/// Runs the kit over the checkout `folder` of the user's own module (`fs-object-host kit --checkout`): the folder is the only place,
/// the user of the process the only owner besides the system. Refused as root. Read-only: the kit uses an in-memory store.
#[must_use]
pub fn run_checkout(folder: &Path) -> Outcome {
    if !may_run_checkout(is_system_owner()) {
        return Outcome::Unreadable("kit --checkout never runs as root".into());
    }
    let Ok(folder) = std::fs::canonicalize(folder) else {
        return Outcome::Unreadable("host.sheet.missing: the module folder is not there".into());
    };
    let (Some(name), Some(parent)) = (folder.file_name().and_then(|n| n.to_str()), folder.parent())
    else {
        return Outcome::Unreadable("usage: fs-object-host kit --checkout <module folder>".into());
    };
    match HostService::for_checkout(name, parent.to_path_buf()) {
        Ok(service) => run_with(&service),
        Err(why) => Outcome::Unreadable(why.to_string()),
    }
}
