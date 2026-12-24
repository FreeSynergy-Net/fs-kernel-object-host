//! Text values (`line` / `prose`): the edge parser, the ceilings and the sheet words. Rows TX-1 to TX-10.
//! Pattern: Conformance kit - one row per must of the cut (M1 tags, M2 ceilings, M3 empty, M7 per-language writes, M8 the full map).
//! The STORED side (the `record_text` table, `expect`, trash/restore/purge, `ask` and `sees` on the whole map) is not built: the store
//! has no hook for a table of the host (CHANGELOG, report), so its rows are not here.

use fs_kernel_types::Language;
use fs_object_host::{JsonSheet, TextEdit, TextKind, TextLimits, TextMap, TextRefusal, text_codec};

fn line() -> TextLimits {
    TextLimits::of(TextKind::Line)
}

fn made(entries: &[(Option<&str>, &str)]) -> TextMap {
    TextEdit::parse(TextKind::Line, line(), entries)
        .and_then(|e| e.apply(&TextMap::default()))
        .expect("a value")
}

fn lang(tag: &str) -> Language {
    use fs_kernel_types::BasicValue as _;
    Language::parse(tag).expect("a tag")
}

/// TX-1: en + de + untagged round trip through the text object; the AS2 shape carries the full map (`name`, `nameMap`).
#[test]
fn tx1_round_trip_en_de_untagged() {
    let map = made(&[
        (Some("en"), "Arrival"),
        (Some("de"), "Ankunft"),
        (None, "Arrival (plain)"),
    ]);
    assert_eq!(map.get(Some(&lang("de"))), Some("Ankunft"));
    let line = map.line().expect("a line");
    assert_eq!(TextMap::of_line(&line), map);
    let wire = map.as2(TextKind::Line);
    assert_eq!(wire["name"], "Arrival (plain)");
    assert_eq!(wire["nameMap"]["en"], "Arrival");
    assert_eq!(wire["nameMap"]["de"], "Ankunft");
    let prose = made_prose();
    assert_eq!(prose.as2(TextKind::Prose)["contentMap"]["en"], "One\nTwo");
}

fn made_prose() -> TextMap {
    TextEdit::parse(
        TextKind::Prose,
        TextLimits::of(TextKind::Prose),
        &[(Some("en"), "One\nTwo")],
    )
    .and_then(|e| e.apply(&TextMap::default()))
    .expect("a prose")
}

/// TX-2 (M1): an invalid tag is refused and the detail names the key.
#[test]
fn tx2_an_invalid_tag_is_refused_naming_the_key() {
    let refused = TextEdit::parse(
        TextKind::Line,
        line(),
        &[(Some("en"), "A"), (Some("not a tag"), "B")],
    )
    .expect_err("refused");
    assert_eq!(refused, TextRefusal::BadLanguage("not a tag".into()));
    assert!(refused.detail().contains("not a tag"));
}

/// TX-3 (M1): two keys that are one tag once normalised are a duplicate; so is one key twice.
#[test]
fn tx3_case_variants_are_a_duplicate() {
    for entries in [
        [(Some("de-ch"), "A"), (Some("de-CH"), "B")],
        [(Some("de"), "A"), (Some("de"), "B")],
    ] {
        let refused = TextEdit::parse(TextKind::Line, line(), &entries).expect_err("refused");
        assert!(
            matches!(refused, TextRefusal::DuplicateLanguage(_)),
            "{refused:?}"
        );
    }
    let two_plain = TextEdit::parse(TextKind::Line, line(), &[(None, "A"), (None, "B")]);
    assert!(matches!(two_plain, Err(TextRefusal::DuplicateLanguage(_))));
}

/// TX-4 (M3): an empty map is refused: no entry, and a write that would leave nothing.
#[test]
fn tx4_an_empty_map_is_refused() {
    assert_eq!(
        TextEdit::parse(TextKind::Line, line(), &[]).expect_err("refused"),
        TextRefusal::Empty
    );
    let only_removal =
        TextEdit::parse(TextKind::Line, line(), &[(Some("en"), "")]).expect("parses");
    assert_eq!(
        only_removal.apply(&TextMap::default()),
        Err(TextRefusal::NotThere("en".into()))
    );
    let stored = made(&[(Some("en"), "A")]);
    assert_eq!(only_removal.apply(&stored), Err(TextRefusal::Empty));
}

/// TX-5 (M2): too many languages, a value over the ceiling of bytes, a map over the total; the sheet lowers them, never past the floor.
#[test]
fn tx5_ceilings_are_data_with_a_floor() {
    let two = line().asking(TextKind::Line, Some(2), None, None).unwrap();
    let three = [(Some("en"), "A"), (Some("de"), "B"), (Some("fr"), "C")];
    let edit = TextEdit::parse(TextKind::Line, two, &three).expect("parses");
    assert_eq!(
        edit.apply(&TextMap::default()),
        Err(TextRefusal::TooManyLanguages)
    );
    let small = line().asking(TextKind::Line, None, Some(3), None).unwrap();
    let big = TextEdit::parse(TextKind::Line, small, &[(Some("en"), "four")]);
    assert_eq!(big, Err(TextRefusal::ValueTooLarge("en".into())));
    let total = line().asking(TextKind::Line, None, None, Some(5)).unwrap();
    let edit = TextEdit::parse(
        TextKind::Line,
        total,
        &[(Some("en"), "abc"), (Some("de"), "def")],
    )
    .expect("parses");
    assert_eq!(edit.apply(&TextMap::default()), Err(TextRefusal::TooLarge));
    // a sheet that asks for more than the floor, or for zero, is REFUSED naming the key, never clamped; the floor itself is allowed
    let over = |l, v, t| line().asking(TextKind::Line, l, v, t).unwrap_err().0;
    assert_eq!(
        over(
            Some(fs_object_host::TEXT_LANGUAGES_HARD_MAX + 1),
            None,
            None
        ),
        "max_languages"
    );
    assert_eq!(over(Some(0), None, None), "max_languages");
    assert_eq!(
        over(
            None,
            Some(TextLimits::of(TextKind::Line).value_bytes + 1),
            None
        ),
        "max_value_bytes"
    );
    assert_eq!(over(None, Some(0), None), "max_value_bytes");
    assert_eq!(
        over(None, None, Some(fs_object_host::TEXT_TOTAL_HARD_MAX + 1)),
        "max_total_bytes"
    );
    assert_eq!(over(None, None, Some(usize::MAX)), "max_total_bytes");
    let at_floor = line()
        .asking(
            TextKind::Line,
            Some(fs_object_host::TEXT_LANGUAGES_HARD_MAX),
            Some(TextLimits::of(TextKind::Line).value_bytes),
            Some(fs_object_host::TEXT_TOTAL_HARD_MAX),
        )
        .expect("the floor itself is allowed");
    assert_eq!(at_floor.total_bytes, fs_object_host::TEXT_TOTAL_HARD_MAX);
    // the type's own rule applies per language: a line break in a line
    let bad = TextEdit::parse(TextKind::Line, line(), &[(Some("en"), "a\nb")]);
    assert_eq!(bad, Err(TextRefusal::BadValue("en".into())));
}

/// TX-6: the TOML table `{ en = "..", de = ".." }` goes through the same parser; a value that is no string is refused.
#[test]
fn tx6_a_table_is_parsed_once_at_the_edge() {
    let table: toml::Table = "en = \"Arrival\"\nde = \"Ankunft\"\n"
        .parse()
        .expect("toml");
    let map = TextEdit::of_table(TextKind::Line, line(), &table)
        .and_then(|e| e.apply(&TextMap::default()))
        .expect("a value");
    assert_eq!(map.entries().len(), 2);
    let odd: toml::Table = "en = 3\n".parse().expect("toml");
    assert_eq!(
        TextEdit::of_table(TextKind::Line, line(), &odd),
        Err(TextRefusal::BadValue("en".into()))
    );
    let bad_tag: toml::Table = "\"x y\" = \"A\"\n".parse().expect("toml");
    assert!(matches!(
        TextEdit::of_table(TextKind::Line, line(), &bad_tag),
        Err(TextRefusal::BadLanguage(_))
    ));
}

/// TX-7 (M7): an update that carries `de` changes only `de`; `en` and the untagged value stay.
#[test]
fn tx7_an_update_changes_only_the_languages_it_carries() {
    let stored = made(&[(Some("en"), "A"), (Some("de"), "B"), (None, "P")]);
    let edit = TextEdit::parse(TextKind::Line, line(), &[(Some("de"), "B2")]).expect("parses");
    let after = edit.apply(&stored).expect("applies");
    assert_eq!(after.get(Some(&lang("en"))), Some("A"));
    assert_eq!(after.get(Some(&lang("de"))), Some("B2"));
    assert_eq!(after.get(None), Some("P"));
}

/// TX-8 (M7): a language goes away only by an explicit empty value; one that is not there cannot be removed.
#[test]
fn tx8_a_language_is_removed_only_explicitly() {
    let stored = made(&[(Some("en"), "A"), (Some("de"), "B")]);
    let remove = TextEdit::parse(TextKind::Line, line(), &[(Some("de"), "")]).expect("parses");
    let after = remove.apply(&stored).expect("applies");
    assert_eq!(after.entries().len(), 1);
    assert_eq!(after.get(Some(&lang("en"))), Some("A"));
    let absent = TextEdit::parse(TextKind::Line, line(), &[(Some("fr"), "")]).expect("parses");
    assert_eq!(
        absent.apply(&stored),
        Err(TextRefusal::NotThere("fr".into()))
    );
}

/// TX-9 (M8): the map is the same whoever asks: no language parameter exists on the way out, and the order of the entries is kept.
#[test]
fn tx9_the_full_map_whatever_the_viewer() {
    let map = made(&[(Some("de"), "B"), (Some("en"), "A")]);
    let order: Vec<_> = map
        .entries()
        .iter()
        .map(|(l, _)| l.as_ref().map(fs_kernel_types::BasicValue::canonical))
        .collect();
    assert_eq!(order, [Some("de".to_string()), Some("en".to_string())]);
    assert_eq!(
        map.as2(TextKind::Line)["nameMap"]
            .as_object()
            .map(serde_json::Map::len),
        Some(2)
    );
}

const SHEET: &str = r#"{"catalog_version":"1.0.0","module":"text-sheet","commands":[],"contract":"text-sheet","contract_version":"0.1.0","form_source_level":2,"generated":"t","kinds":[
 {"kind":"notes","object":"Note","standard":"s","label":"x.note","sets":[],"fields":[
  {"basic":"line","name":"title","label":"x.title","required":true,"max_languages":3},
  {"basic":"prose","name":"body","label":"x.body"},
  {"basic":"text","name":"slug","label":"x.slug"}]}]}"#;

/// TX-10: the sheet words `line` / `prose` are read (INTERIM, inside the host) and the ceilings on the field are data.
#[test]
fn tx10_the_sheet_words_are_read_with_their_ceilings() {
    let sheet = JsonSheet::parse("t", SHEET, "").unwrap();
    let fields = sheet.text_fields().expect("the limits");
    assert_eq!(fields.len(), 2, "slug is a plain text field");
    assert_eq!(
        (fields[0].field.as_str(), fields[0].kind),
        ("title", TextKind::Line)
    );
    assert_eq!(fields[0].limits.languages, 3);
    assert_eq!(
        (fields[1].field.as_str(), fields[1].kind),
        ("body", TextKind::Prose)
    );
    assert_eq!(fields[1].limits, TextLimits::of(TextKind::Prose));
    let unknown = SHEET.replace("\"line\"", "\"lines\"");
    assert!(
        JsonSheet::parse("t", &unknown, "").is_err(),
        "an unknown word is still no start"
    );
}

/// TX-11 (K3): at the CODEC level an update that carries `de` keeps `en`: the merge is in the edge plan (`TextEdit::apply` over the stored
/// map), the codec only replaces the keys of the field.
#[test]
fn tx11_codec_update_de_keeps_en() {
    let mut index = fs_objects::IndexFields::new();
    text_codec::write(
        &mut index,
        "title",
        &made(&[(Some("en"), "A"), (Some("de"), "B")]),
    );
    let stored = text_codec::read(&index, None, "title");
    let edit = TextEdit::parse(TextKind::Line, line(), &[(Some("de"), "B2")]).expect("parses");
    text_codec::write(&mut index, "title", &edit.apply(&stored).expect("applies"));
    let after = text_codec::read(&index, None, "title");
    assert_eq!(after.get(Some(&lang("en"))), Some("A"));
    assert_eq!(after.get(Some(&lang("de"))), Some("B2"));
    assert_eq!(index.len(), 2, "the old keys were replaced, not added to");
}

/// A sheet whose text key is over the floor (or zero) is no start: the sheet is refused with kind, field and key named.
#[test]
fn tx11_a_sheet_text_key_over_the_floor_is_refused_never_clamped() {
    for (key, value) in [
        ("max_languages", "65"),
        ("max_languages", "0"),
        ("max_value_bytes", "16385"),
        ("max_total_bytes", "4194305"),
    ] {
        let changed = SHEET.replacen("\"max_languages\":3", &format!("\"{key}\":{value}"), 1);
        assert_ne!(changed, SHEET);
        let parsed = JsonSheet::parse("t", &changed, "");
        if value == "0" {
            // the typed reader (a count is a whole number from 1) refuses zero earlier: also no start
            assert!(parsed.is_err(), "{key} 0 must be no start");
            continue;
        }
        let sheet =
            parsed.unwrap_or_else(|e| panic!("the typed reader accepts {key} {value}: {e}"));
        let said = sheet.text_fields().expect_err("over the floor").to_string();
        assert!(
            said.contains("host.sheet.text-bound-over-ceiling"),
            "{said}"
        );
        assert!(said.contains("title") && said.contains(key), "{said}");
    }
}
