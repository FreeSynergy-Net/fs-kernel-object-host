//! What a layered record shows: the own layer wins field by field, an empty own field leaves the shipped one.
//! Pattern: Conformance kit - one rule, asked the same way for every shelf.

use fs_object_host::{Layer, LayeredRecord, RecordName, Source};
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
fn the_own_layer_wins_per_field_and_the_rest_is_inherited() {
    let record = LayeredRecord::new()
        .with(
            Layer::Shipped,
            fields(&[("title", &["Shipped"]), ("note", &["kept"])]),
        )
        .with(Layer::Own, fields(&[("title", &["Mine"])]));
    let seen = record.resolve();
    assert_eq!(seen["title"].values(), ["Mine"]);
    assert_eq!(seen["title"].source(), Source::Own);
    assert_eq!(seen["note"].values(), ["kept"]);
    assert_eq!(seen["note"].source(), Source::Inherited);
}

#[test]
fn an_empty_own_field_is_cleared_and_not_inherited() {
    let record = LayeredRecord::new()
        .with(Layer::Shipped, fields(&[("title", &["Shipped"])]))
        .with(Layer::Own, fields(&[("title", &[])]));
    let seen = record.resolve();
    assert_eq!(seen["title"].values(), [] as [String; 0]);
    assert_eq!(seen["title"].source(), Source::Cleared);
    assert!(!record.is_as_shipped());
}

#[test]
fn a_field_only_the_own_layer_has_is_own() {
    let record = LayeredRecord::new().with(Layer::Own, fields(&[("extra", &["x"])]));
    assert_eq!(record.resolve()["extra"].source(), Source::Own);
}

#[test]
fn a_record_with_no_own_layer_is_as_shipped() {
    let record = LayeredRecord::new().with(Layer::Shipped, fields(&[("a", &["1"])]));
    assert!(record.is_as_shipped());
    assert_eq!(record.resolve()["a"].source(), Source::Inherited);
}

#[test]
fn each_layer_is_kept_as_written() {
    let record = LayeredRecord::new()
        .with(Layer::Shipped, fields(&[("a", &["1"])]))
        .with(Layer::Own, fields(&[("a", &["2"])]));
    assert_eq!(record.layer(Layer::Shipped)["a"], ["1"]);
    assert_eq!(record.layer(Layer::Own)["a"], ["2"]);
}

#[test]
fn a_record_name_is_checked_once() {
    assert!(RecordName::parse("install-package").is_ok());
    for bad in ["", " lead", "trail ", "line\nbreak", &"a".repeat(129)] {
        assert!(RecordName::parse(bad).is_err(), "{bad:?} passed");
    }
}
