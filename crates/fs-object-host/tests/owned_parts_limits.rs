//! Owned parts: identity, limits, the secret floor and a single part (R-O9 .. R-O12).
//! Pattern: Conformance kit - every row asks the handler by key as the door does, and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use support::parts::*;

#[test]
fn r_o10_a_part_id_is_valid_only_together_with_its_parent() {
    let spec = &MOVIE;
    let world = world(spec);
    let (_, one) = made(&world, spec, 1);
    let (other, two) = made(&world, spec, 1);
    let foreign = one.ids(spec.field)[0].clone();
    let list = [kept(&foreign, vec![])];
    let refused = world
        .word(
            spec,
            "update",
            Some(&other),
            Some(&two.revision),
            &args(&[], spec.field, &list),
        )
        .expect_err("not a part of this parent");
    assert_eq!(refused.status().code(), 404);
    let none = [kept(
        "urn:uuid:01900000-0000-7000-8000-0000000000ff",
        vec![],
    )];
    assert_eq!(
        world
            .word(
                spec,
                "create",
                None,
                None,
                &args(spec.base, spec.field, &none)
            )
            .expect_err("a new record's part has no id yet")
            .status()
            .code(),
        404
    );
    assert_eq!(world.count(spec.part_type), 2);
}

#[test]
fn r_o11_the_most_parts_are_data_with_a_floor() {
    let spec = &MOVIE;
    let world = world(spec);
    let four: Vec<Sent> = (0..4).map(|i| fresh((spec.good)(i))).collect();
    let refused = world
        .word(
            spec,
            "create",
            None,
            None,
            &args(spec.base, spec.field, &four),
        )
        .expect_err("the sheet says max_parts 3");
    assert_eq!(refused.status().code(), 400);
    assert_eq!(world.count(spec.part_type), 0);
    // above the hard cap (or zero) is REFUSED, never clamped; a sheet that names none gets the default
    let limits = fs_object_host::PartLimits::default();
    assert!(
        limits
            .clone()
            .limiting("Movie", "credits", 100_000)
            .is_err()
    );
    assert!(
        limits
            .clone()
            .limiting("Movie", "credits", fs_object_host::PARTS_HARD_MAX + 1)
            .is_err()
    );
    assert!(limits.clone().limiting("Movie", "credits", 0).is_err());
    let limits = limits
        .limiting("Movie", "credits", fs_object_host::PARTS_HARD_MAX)
        .unwrap();
    assert_eq!(
        limits.max("Movie", "credits"),
        fs_object_host::PARTS_HARD_MAX
    );
    assert_eq!(
        limits.max("Movie", "other"),
        fs_object_host::PARTS_DEFAULT_MAX
    );
}

#[test]
fn r_o9_the_secret_floor_holds_through_the_parent() {
    let world = world_of("help", "Ticket", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    });
    let sent = [
        ("subject", "Broken"),
        ("context[0].page", "home"),
        ("context[0].pin", "1234"),
    ];
    let args: Vec<(String, String)> = sent
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    let refused = world
        .run("tickets.create", "Ticket", None, None, &args)
        .expect_err("a secret never goes through the host");
    assert_eq!(refused.status().code(), 400);
    assert_eq!(world.count("HelpContext"), 0);
    assert_eq!(world.count("Ticket"), 1, "only the anchor");
    // the same command without the secret goes through: the refusal is the floor's, not another one
    let plain: Vec<(String, String)> = sent[..2]
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    world
        .run("tickets.create", "Ticket", None, None, &plain)
        .expect("without the secret it is written");
}

#[test]
fn r_o12_a_one_value_field_takes_one_part() {
    let world = world_of("help", "Ticket", |_| {
        (fs_object_host::Natives::none(), Vec::new())
    });
    let one = |n: &str| {
        vec![
            ("subject".to_owned(), "Broken".to_owned()),
            (format!("context[{n}].page"), "home".to_owned()),
        ]
    };
    let mut two = one("0");
    two.extend(one("1").into_iter().skip(1));
    assert_eq!(
        world
            .run("tickets.create", "Ticket", None, None, &two)
            .expect_err("two")
            .status()
            .code(),
        400
    );
    let made = world
        .run("tickets.create", "Ticket", None, None, &one("0"))
        .expect("one part");
    let seen = world.record("tickets", &made.record);
    assert_eq!(seen.parts("context").len(), 1);
    let kept_id = seen.ids("context")[0].clone();
    let update = vec![
        ("context[0].id".to_owned(), kept_id.clone()),
        ("context[0].note".to_owned(), "later".to_owned()),
    ];
    world
        .run(
            "tickets.update",
            "Ticket",
            Some(&made.record),
            Some(&seen.revision),
            &update,
        )
        .expect("an update of the one part");
    let after = world.record("tickets", &made.record);
    assert_eq!(after.ids("context"), [kept_id]);
    assert_eq!(after.parts("context")[0]["note"], ["later"]);
    assert_eq!(after.parts("context")[0]["page"], ["home"]);
}

#[test]
fn a_sheet_with_max_parts_over_the_ceiling_or_zero_is_refused_never_clamped() {
    let path = format!(
        "{}/tests/fixtures/parts/movie.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).expect("the fixture");
    for asked in ["1001", "100000", "0"] {
        let changed = text.replacen("\"max_parts\": 3", &format!("\"max_parts\": {asked}"), 1);
        assert_ne!(changed, text, "the fixture says max_parts 3");
        let parsed = fs_object_host::JsonSheet::parse("movie", &changed, "");
        if asked == "0" {
            // the typed reader (a count is a whole number from 1) refuses zero earlier: also no start
            assert!(parsed.is_err(), "max_parts 0 must be no start");
            continue;
        }
        let sheet =
            parsed.unwrap_or_else(|e| panic!("the typed reader accepts max_parts {asked}: {e}"));
        let problem = sheet
            .part_limits()
            .expect_err("a bound off the ceiling is no start");
        let said = problem.to_string();
        assert!(
            said.contains("host.sheet.part-bound-over-ceiling"),
            "{said}"
        );
        assert!(
            said.contains("credits") && said.contains("max_parts"),
            "{said}"
        );
    }
    let ok = text.replacen("\"max_parts\": 3", "\"max_parts\": 1000", 1);
    fs_object_host::JsonSheet::parse("movie", &ok, "")
        .unwrap()
        .part_limits()
        .expect("1000 is the ceiling itself");
}
