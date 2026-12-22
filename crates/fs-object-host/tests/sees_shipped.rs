//! The source `shipped` shows ONLY records of the shipped or sample layer (Advisor3 card): a record a person made stays owner only.
//! Pattern: Conformance row over a sheet module started in memory (tasks).
#![allow(
    clippy::map_unwrap_or,
    clippy::doc_markdown,
    clippy::semicolon_if_nothing_returned,
    clippy::too_many_lines,
    clippy::similar_names
)]

mod support;

use support::sees::*;

/// SRC-7b (Advisor3): `shipped = true` lets everyone see ONLY records of the shipped or sample layer; a record a person made
/// (no layer, or a layer that is not shipped) stays owner only, even on a kind that names the source.
#[test]
fn src7b_shipped_never_shows_a_record_that_is_not_shipped() {
    let w = world("tasks", "src7b");
    let plain = w.put(&rec("CatalogEntry", &w.me, &[("title", &["p"])]));
    let mut own_layer = rec("CatalogEntry", &w.me, &[("title", &["o"])]);
    own_layer
        .index
        .insert("shelf.layer".into(), vec!["own".into()]);
    let own = w.put(&own_layer);
    for id in [&plain, &own] {
        assert!(
            !w.sees(&cx(&w.alice), "catalog-entries", id)
                && !w.sees(&cx(&w.bob), "catalog-entries", id),
            "a record that is not shipped is not seen through `shipped`"
        );
    }
}
