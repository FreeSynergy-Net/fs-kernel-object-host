//! Open cards K2 and K3 of the host as executable rows (ignored until built; each FAILS when un-ignored).
//! Pattern: Conformance kit - asked through `ModuleRead::page` as the wrapper does.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_interfaces::module::{Actor, ModuleRead as _, PageQuery};
use support::*;

fn vault_query() -> PageQuery {
    let mut query = PageQuery::default();
    query.form = "vaults".into();
    query
}

#[test]
fn r6_a_bot_never_sees_the_value_of_a_secret_field() {
    let (rt, parts) = vault_parts();
    let page = rt
        .block_on(parts.page(&who(Actor::Bot), vault_query()))
        .expect("a page");
    let shown = page.records.iter().flat_map(|r| &r.values);
    assert!(shown.clone().all(|v| v.path != "token"));
    assert!(shown.clone().all(|v| !format!("{v:?}").contains("s3cret")));
}

#[test]
#[ignore = "CHECKLIST: K2 mark a withheld secret field as hidden (Sensitive) in the page answer"]
fn k2_a_withheld_secret_field_is_marked_hidden() {
    let (rt, parts) = vault_parts();
    let page = rt
        .block_on(parts.page(&who(Actor::Bot), vault_query()))
        .expect("a page");
    assert!(
        page.records
            .iter()
            .all(|r| r.hidden.iter().any(|h| h.path == "token"))
    );
}

#[test]
#[ignore = "CHECKLIST: K3 refuse a filter or sort on a secret field for a sender who is not a person in person"]
fn k3_a_filter_on_a_secret_field_is_refused_for_a_bot() {
    let (rt, parts) = vault_parts();
    let filter = spec(
        "field.equals",
        &[("field", "token"), ("value", "s3cret")],
        vec![],
    );
    let refused = rt.block_on(parts.page(&who(Actor::Bot), vault_query().only(filter)));
    assert!(refused.is_err(), "the order of a filter leaks the value");
}
