//! The host as a module service over a sheet on disk: the sample start builds the parts of a module that ships only a sheet.
//! Pattern: Conformance kit - what the shell asks of a service (`sample`) must work for a module with no code.
#![allow(clippy::result_large_err)]

use std::path::PathBuf;

use fs_kernel_interfaces::module::ModuleRead as _;
use fs_kernel_service_shell::{ModuleService as _, ServiceStart as _};
use fs_object_host::HostService;

fn modules() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/modules")
}

#[test]
fn the_sample_start_serves_the_kinds_of_a_sheet_only_module() {
    let service = HostService::new("recipe", modules());
    assert_eq!(service.module().as_str(), "recipe");
    let (parts, _me) = service.sample().expect("the sample starts");
    assert_eq!(parts.provider(), "recipe");
}

#[test]
fn a_module_with_no_sheet_does_not_start() {
    let service = HostService::new("no-such-module", modules());
    assert!(service.sample().is_err());
}
