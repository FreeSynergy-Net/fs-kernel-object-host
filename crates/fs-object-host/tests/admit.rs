//! The host admits a sheet only when its `host` line fits this host and the name it serves is the name granted to its package
//! (joint cut, CUT-installer-catalog §10). Pattern: Conformance kit - one row per refusal, against a fake grant list.
use fs_object_host::{HostVersion, SheetClaim, StaticGrants, admit, host_need, reason};

fn host() -> HostVersion {
    HostVersion::parse("0.2.0").expect("a version")
}

fn claim<'a>(
    module: &'a str,
    host_line: &'a str,
    asked: &'a str,
    package: &'a str,
) -> SheetClaim<'a> {
    SheetClaim {
        module,
        host_line,
        asked,
        package,
    }
}

fn says(result: Result<(), fs_object_host::StartProblem>) -> Option<&'static str> {
    result.err().map(|p| p.says)
}

fn granted() -> StaticGrants {
    StaticGrants::none()
        .reserving("vault")
        .granting("recipe", "pkg-recipe")
}

#[test]
fn a_sheet_that_fits_is_admitted() {
    assert_eq!(
        says(admit(
            &claim("recipe", ">= 0.2", "recipe", "pkg-recipe"),
            host(),
            &granted()
        )),
        None
    );
    assert_eq!(
        says(admit(
            &claim("recipe", "", "recipe", "pkg-recipe"),
            host(),
            &granted()
        )),
        None
    );
}

#[test]
fn a_sheet_that_needs_a_newer_host_is_refused() {
    let ask = |line| {
        says(admit(
            &claim("recipe", line, "recipe", "pkg-recipe"),
            host(),
            &granted(),
        ))
    };
    assert_eq!(ask(">= 0.3"), Some(reason::HOST_TOO_OLD));
    assert_eq!(ask(">= 0.2.1"), Some(reason::HOST_TOO_OLD));
    assert_eq!(ask(">= 1"), Some(reason::HOST_TOO_OLD));
    assert_eq!(ask(">= 0.2.0"), None);
    assert_eq!(ask("> 0.2"), Some(reason::HOST_LINE));
    assert_eq!(ask(">= x"), Some(reason::HOST_LINE));
    assert!(host_need("recipe", ">= 0.2").is_ok());
}

#[test]
fn the_name_the_sheet_states_must_be_the_name_asked() {
    let r = admit(
        &claim("recipe", ">= 0.2", "memo", "pkg-recipe"),
        host(),
        &granted(),
    );
    assert_eq!(says(r), Some(reason::NAME_MISMATCH));
}

#[test]
fn a_reserved_name_is_refused() {
    let r = admit(&claim("vault", "", "vault", "pkg-x"), host(), &granted());
    assert_eq!(says(r), Some(reason::RESERVED_NAME));
}

#[test]
fn a_name_claimed_by_two_packages_is_refused() {
    let grants = granted().claimed("recipe", "pkg-other");
    let r = admit(
        &claim("recipe", "", "recipe", "pkg-recipe"),
        host(),
        &grants,
    );
    assert_eq!(says(r), Some(reason::DUPLICATE_CLAIM));
}

#[test]
fn the_sheet_file_must_belong_to_the_package_granted_the_name() {
    let r = admit(
        &claim("recipe", "", "recipe", "pkg-impostor"),
        host(),
        &granted(),
    );
    assert_eq!(says(r), Some(reason::NOT_THE_OWNER));
    let none = admit(&claim("memo", "", "memo", "pkg-memo"), host(), &granted());
    assert_eq!(says(none), Some(reason::NAME_MISMATCH));
}
