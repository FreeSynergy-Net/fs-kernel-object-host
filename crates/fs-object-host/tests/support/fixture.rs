//! Pattern: Object Mother (the closed copy of a fixture module folder: one implementation for every test that starts a `HostService`).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use fs_trusted_path::SystemPlaces;

pub fn modules() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/modules")
}

pub fn trusting(root: &Path) -> SystemPlaces {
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

/// A fresh copy of the recipe module under the target folder of the tests (never `/tmp`): its files may be changed by a test.
pub fn copy_of_module(module: &str, test: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("host-g-{module}-{test}"));
    let _ = std::fs::remove_dir_all(&root);
    let catalog = root.join(module).join("catalog");
    std::fs::create_dir_all(&root).expect("the folder");
    // Closed BEFORE anything is created below, so every child inherits it (as `closed_place` of fs-trusted-path's own tests).
    #[cfg(windows)]
    close_acl(&root);
    std::fs::create_dir_all(&catalog).expect("the folder");
    for file in ["commands.json", "forms.json"] {
        let from = modules().join(module).join("catalog").join(file);
        // A module may ship no `forms.json` (allowed): only a file that exists is copied.
        if from.exists() {
            std::fs::copy(from, catalog.join(file)).expect("a copy");
        }
    }
    #[cfg(unix)]
    set_mode(&root, 0o755);
    #[cfg(unix)]
    set_mode(&root.join(module), 0o755);
    #[cfg(unix)]
    set_mode(&catalog, 0o755);
    root
}

/// Windows: a temp folder inherits write rights for other users, so it is no system place; only Administrators (and so the elevated
/// runner, whom `SystemPlaces::for_test_as_user` names as the system) may touch it. The same call as `places_windows.rs` of fs-trusted-path.
#[cfg(windows)]
pub fn close_acl(path: &Path) {
    let out = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F"])
        .output()
        .expect("icacls runs");
    assert!(out.status.success(), "icacls: {out:?}");
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("the mode");
}
