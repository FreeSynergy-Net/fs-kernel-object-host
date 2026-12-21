//! The host as a module service over a sheet on disk: the sample start builds the parts of a module that ships only a sheet.
//! Pattern: Conformance kit - what the shell asks of a service (`sample`) must work for a module with no code.
#![allow(clippy::result_large_err)]

use std::path::{Path, PathBuf};

use fs_kernel_interfaces::module::ModuleRead as _;
use fs_kernel_service_shell::{ModuleService as _, ServiceStart as _};
use fs_object_host::{HostService, SHEET_FILE_MAX, reason};
use fs_trusted_path::SystemPlaces;

fn modules() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/modules")
}

/// The folder `root` as the system's (a test folder is never the system's: the owner of the process stands in for root).
fn trusting(root: &Path) -> SystemPlaces {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let uid = std::fs::metadata(root).expect("the test folder").uid();
        SystemPlaces::for_test_uid(vec![root.to_path_buf()], uid)
    }
    #[cfg(windows)]
    {
        SystemPlaces::for_test_as_user(vec![root.to_path_buf()])
    }
}

fn host(name: &str, root: &Path) -> HostService {
    HostService::with_places(name, root.to_path_buf(), trusting(root)).expect("a module name")
}

/// A fresh copy of the recipe module under the target folder of the tests (never `/tmp`): its files may be changed by a test.
fn copy_of_recipe(test: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("host-g-{test}"));
    let _ = std::fs::remove_dir_all(&root);
    let catalog = root.join("recipe/catalog");
    std::fs::create_dir_all(&root).expect("the folder");
    // Closed BEFORE anything is created below, so every child inherits it (as `closed_place` of fs-trusted-path's own tests).
    #[cfg(windows)]
    close_acl(&root);
    std::fs::create_dir_all(&catalog).expect("the folder");
    for file in ["commands.json", "forms.json"] {
        std::fs::copy(
            modules().join("recipe/catalog").join(file),
            catalog.join(file),
        )
        .expect("a copy");
    }
    #[cfg(unix)]
    set_mode(&root, 0o755);
    #[cfg(unix)]
    set_mode(&root.join("recipe"), 0o755);
    #[cfg(unix)]
    set_mode(&catalog, 0o755);
    root
}

/// Windows: a temp folder inherits write rights for other users, so it is no system place; only Administrators (and so the elevated
/// runner, whom `SystemPlaces::for_test_as_user` names as the system) may touch it. The same call as `places_windows.rs` of fs-trusted-path.
#[cfg(windows)]
fn close_acl(path: &Path) {
    let out = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F"])
        .output()
        .expect("icacls runs");
    assert!(out.status.success(), "icacls: {out:?}");
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("the mode");
}

fn says(service: &HostService) -> String {
    service.sample().err().expect("no start").to_string()
}

#[test]
fn the_sample_start_serves_the_kinds_of_a_sheet_only_module() {
    let service = host("recipe", &copy_of_recipe("sample"));
    assert_eq!(service.module().as_str(), "recipe");
    let (parts, _me) = service.sample().expect("the sample starts");
    assert_eq!(parts.provider(), "recipe");
}

#[test]
fn a_module_with_no_sheet_does_not_start() {
    let service = host("no-such-module", &copy_of_recipe("no-sheet"));
    assert!(service.sample().is_err());
}

/// M1 (advisors): the name goes into a path and into the identity, so only the grammar of a module name passes.
#[test]
fn a_module_name_that_is_a_path_does_not_start() {
    for name in [
        "../x",
        "a/b",
        "",
        "/etc",
        ".",
        "..",
        "Recipe",
        "recipe.d",
        "a b",
        &"a".repeat(41),
    ] {
        assert!(
            HostService::new(name, modules()).is_err(),
            "{name:?} passed"
        );
    }
}

#[test]
fn the_real_places_refuse_a_folder_the_user_chose() {
    let service = HostService::new("recipe", modules()).expect("a module name");
    assert!(says(&service).contains(reason::NOT_TRUSTED));
}

#[cfg(unix)]
#[test]
fn a_sheet_folder_others_can_write_is_no_start() {
    let root = copy_of_recipe("writable-folder");
    let service = host("recipe", &root);
    service.sample().expect("a trusted place starts");
    set_mode(&root.join("recipe"), 0o777);
    assert!(says(&service).contains(reason::NOT_TRUSTED));
    set_mode(&root.join("recipe"), 0o775);
    assert!(says(&service).contains(reason::NOT_TRUSTED));
}

#[cfg(unix)]
#[test]
fn a_sheet_file_others_can_write_is_no_start() {
    let root = copy_of_recipe("writable-file");
    set_mode(&root.join("recipe/catalog/commands.json"), 0o666);
    assert!(says(&host("recipe", &root)).contains(reason::NOT_TRUSTED));
}

#[cfg(unix)]
#[test]
fn a_sheet_file_that_is_a_link_is_no_start() {
    let root = copy_of_recipe("link");
    let file = root.join("recipe/catalog/forms.json");
    std::fs::remove_file(&file).expect("removed");
    std::os::unix::fs::symlink(modules().join("recipe/catalog/forms.json"), &file).expect("link");
    assert!(says(&host("recipe", &root)).contains(reason::NOT_TRUSTED));
}

#[test]
fn a_sheet_file_over_the_ceiling_is_no_start_and_exactly_the_ceiling_is_read() {
    let root = copy_of_recipe("cap");
    let commands = root.join("recipe/catalog/commands.json");
    let size = std::fs::metadata(&commands).expect("size").len();
    // exactly the ceiling: read (the forms file is smaller)
    host("recipe", &root)
        .with_cap(size)
        .sample()
        .expect("exactly the ceiling starts");
    // one byte more than the ceiling: no start
    let service = host("recipe", &root).with_cap(size - 1);
    assert!(says(&service).contains(reason::TOO_LARGE));
    // the default ceiling is data of the host, one MiB
    assert_eq!(SHEET_FILE_MAX, 1 << 20);
}

/// K1 (advisor): a cap only LOWERS the ceiling; a bigger one is clamped, so no caller can raise it.
#[test]
fn a_bigger_cap_is_clamped_to_the_ceiling() {
    let root = copy_of_recipe("clamp");
    let commands = root.join("recipe/catalog/commands.json");
    let big = vec![b' '; usize::try_from(SHEET_FILE_MAX).expect("fits") + 1];
    std::fs::write(&commands, big).expect("written");
    let service = host("recipe", &root).with_cap(u64::MAX);
    assert!(says(&service).contains(reason::TOO_LARGE));
}

#[test]
fn a_file_that_grows_past_the_ceiling_is_refused_by_the_bounded_read() {
    let root = copy_of_recipe("grown");
    let commands = root.join("recipe/catalog/commands.json");
    let big = vec![b' '; usize::try_from(SHEET_FILE_MAX).expect("fits") + 1];
    std::fs::write(&commands, big).expect("written");
    assert!(says(&host("recipe", &root)).contains(reason::TOO_LARGE));
}

#[test]
fn a_forms_file_that_does_not_parse_is_no_start_with_its_reason() {
    let root = copy_of_recipe("bad-forms");
    std::fs::write(root.join("recipe/catalog/forms.json"), "{ not json").expect("written");
    assert!(says(&host("recipe", &root)).contains(reason::FORMS_UNREADABLE));
}

#[test]
fn a_missing_forms_file_is_allowed() {
    let root = copy_of_recipe("no-forms");
    std::fs::remove_file(root.join("recipe/catalog/forms.json")).expect("removed");
    host("recipe", &root).sample().expect("no forms is fine");
}
