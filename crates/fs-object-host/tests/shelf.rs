//! What a layered record shows: the own layer wins field by field, an empty own field leaves the shipped one.
//! Pattern: Conformance kit - one rule, asked the same way for every shelf.

use fs_object_host::{Layer, LayeredRecord};
use fs_record_words::Fields;

fn fields(pairs: &[(&str, &[&str])]) -> Fields {
    pairs
        .iter()
        .map(|(name, values)| {
            (
                (*name).to_owned(),
                values.iter().map(|v| (*v).to_owned()).collect(),
            )
        })
        .collect()
}

#[test]
fn the_own_layer_wins_per_field() {
    let record = LayeredRecord::new()
        .with(
            Layer::Shipped,
            fields(&[("title", &["Shipped"]), ("note", &["kept"])]),
        )
        .with(Layer::Own, fields(&[("title", &["Mine"])]));
    let seen = record.resolve();
    assert_eq!(seen["title"], ["Mine"]);
    assert_eq!(seen["note"], ["kept"]);
}

#[test]
fn an_empty_own_field_leaves_the_shipped_one() {
    let record = LayeredRecord::new()
        .with(Layer::Shipped, fields(&[("title", &["Shipped"])]))
        .with(Layer::Own, fields(&[("title", &[])]));
    assert_eq!(record.resolve()["title"], ["Shipped"]);
    assert!(record.is_as_shipped());
}

#[test]
fn a_field_only_the_own_layer_has_is_shown() {
    let record = LayeredRecord::new().with(Layer::Own, fields(&[("extra", &["x"])]));
    assert_eq!(record.resolve()["extra"], ["x"]);
    assert!(!record.is_as_shipped());
}

#[test]
fn each_layer_is_kept_as_written() {
    let record = LayeredRecord::new()
        .with(Layer::Shipped, fields(&[("a", &["1"])]))
        .with(Layer::Own, fields(&[("a", &["2"])]));
    assert_eq!(record.layer(Layer::Shipped)["a"], ["1"]);
    assert_eq!(record.layer(Layer::Own)["a"], ["2"]);
}
