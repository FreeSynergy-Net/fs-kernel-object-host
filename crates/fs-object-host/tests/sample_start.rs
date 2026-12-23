//! The sample start serves the fixed sample set a module ships (`samples.toml`), and refuses a bad one.
//! Pattern: Conformance kit - one row per way the sample set starts, does not start, or is not there.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_service_shell::ServiceStart as _;
use fs_object_host::{SAMPLES_FILE_MAX, reason};
use fs_rpc::PrivateDataDir;
use support::samples::*;
use support::{person_of, runtime};

/// S-1: a valid set serves its records through the host: three movies, the parent with its two parts in order.
#[test]
fn s1_a_valid_set_serves_its_records() {
    let root = film_root("s1", Some(&shipped_set()));
    let parts = started(&root);
    let mut titles: Vec<String> = movies(&parts)
        .iter()
        .map(|m| m.plain("title")[0].clone())
        .collect();
    titles.sort();
    assert_eq!(titles, ["Arrival", "Solaris", "Stalker"]);
    let arrival = movie(&parts, "Arrival");
    assert_eq!(arrival.plain("year"), ["2016"]);
    let credits = arrival.parts("credits");
    assert_eq!(credits.len(), 2);
    assert_eq!(credits[0]["role"], ["director"]);
    assert_eq!(credits[1]["character"], ["Louise"]);
}

/// S-2: no `samples.toml` is the sample start as before: it starts, empty.
#[test]
fn s2_no_sample_file_is_an_empty_start() {
    let parts = started(&film_root("s2", None));
    assert!(movies(&parts).is_empty());
}

/// S-3: a record the checks of a write refuse is NO START, with the reason and the record; nothing half-filled is served.
#[test]
fn s3_an_invalid_record_refuses_the_start_with_the_reason() {
    for (bad, why) in [
        ("[[movies]]\nid = \"a\"\nyear = 1999\n", "required"), // title is required
        (
            "[[movies]]\nid = \"a\"\ntitle = \"T\"\nyear = \"soon\"\n",
            "refuses",
        ), // not an integer
        (
            "[[movies]]\nid = \"a\"\ntitle = \"T\"\nnope = \"x\"\n",
            "unknown field",
        ),
        (
            "[[movies]]\nid = \"a\"\ntitle = \"T\"\ncredits = [{ role = \"actor\" }]\n",
            "required",
        ), // the part lacks `person`
        ("[[movies]]\ntitle = \"T\"\n", "no id"),
        (
            "[[movies]]\nid = \"a\"\ntitle = \"T\"\n[[movies]]\nid = \"a\"\ntitle = \"U\"\n",
            "a",
        ),
        ("[[ghosts]]\nid = \"a\"\n", "a"),
    ] {
        let said = says(&film_root("s3", Some(bad)));
        assert!(said.contains("host.sample."), "{bad}: {said}");
        assert!(said.contains(why), "{bad}: {said}");
    }
    let good_then_bad = format!("{}\n[[movies]]\nid = \"z\"\nyear = 1\n", shipped_set());
    assert!(says(&film_root("s3-half", Some(&good_then_bad))).contains(reason::SAMPLE_REFUSED));
}

/// S-3b: a secret value, a table that is no part and no file, a source line of another set, and text that is no TOML are each named.
#[test]
fn s3b_shapes_the_set_does_not_have_are_named() {
    for (bad, reason) in [
        (
            "[[movies]]\nid = \"a\"\ntitle = { en = \"A\", de = \"B\" }\n",
            reason::SAMPLE_VALUE,
        ),
        ("source = \"other.sample\"\n", reason::SAMPLE_SOURCE),
        ("movies = \"no list\"\n", reason::SAMPLE_SHAPE),
        ("this is = not [ toml\n", reason::SAMPLE_SHAPE),
        (
            "[[movies]]\nid = \"a\"\ntitle = \"T\"\ncredits = [[1, 2]]\n",
            reason::SAMPLE_VALUE,
        ),
    ] {
        assert!(says(&film_root("s3b", Some(bad))).contains(reason), "{bad}");
    }
}

/// S-4: two starts give the same ids, for the records and for their parts.
#[test]
fn s4_two_starts_give_the_same_ids() {
    let root = film_root("s4", Some(&shipped_set()));
    let ids = |parts: &fs_object_host::ObjectHost| {
        let mut all: Vec<String> = Vec::new();
        for m in movies(parts) {
            all.push(m.id.clone());
            all.extend(m.parts("credits").iter().flat_map(|p| p["id"].clone()));
        }
        all.sort();
        all
    };
    let (first, second) = (ids(&started(&root)), ids(&started(&root)));
    assert_eq!(first.len(), 5, "3 records and 2 parts");
    assert_eq!(first, second);
    // and a module of another name would give other ids: the name is part of the derivation (the file is the same)
    let mut again = first.clone();
    again.dedup();
    assert_eq!(again, first, "every id is its own");
}

/// S-5: `open()` never reads or contains samples, even where the package ships a set.
#[test]
fn s5_open_never_contains_samples() {
    let root = film_root("s5", Some(&shipped_set()));
    let data = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("host-sample-open");
    let _ = std::fs::remove_dir_all(&data);
    let dir = PrivateDataDir::prepare(&data).expect("a private folder");
    let me = person_of(fs_objects::ObjectId::new());
    let parts = runtime()
        .block_on(service(&root).open(&dir, &me))
        .expect("the real start");
    assert!(movies(&parts).is_empty());
    // even a sample file that is NOT valid does not stop a real start: it is never read
    let broken = film_root("s5-broken", Some("this is = not [ toml\n"));
    let data = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("host-sample-open-2");
    let _ = std::fs::remove_dir_all(&data);
    let dir = PrivateDataDir::prepare(&data).expect("a private folder");
    runtime()
        .block_on(service(&broken).open(&dir, &me))
        .expect("a real start never reads the sample file");
}

/// S-6: a sample file over the ceiling is no start; exactly the ceiling is read; the ceiling is data and only lowered.
#[test]
fn s6_a_sample_file_over_the_ceiling_is_no_start() {
    let root = film_root("s6", Some(&shipped_set()));
    let size = std::fs::metadata(root.join("film/samples.toml"))
        .unwrap()
        .len();
    service(&root)
        .with_samples_cap(size)
        .sample()
        .expect("exactly the ceiling starts");
    let said = service(&root)
        .with_samples_cap(size - 1)
        .sample()
        .err()
        .expect("no start")
        .to_string();
    assert!(said.contains(reason::SAMPLE_TOO_LARGE), "{said}");
    assert_eq!(SAMPLES_FILE_MAX, 1 << 20);
    // a bigger cap is clamped: a file over the ceiling stays refused
    let big = format!(
        "{}\n# {}\n",
        shipped_set(),
        "x".repeat(usize::try_from(SAMPLES_FILE_MAX).unwrap())
    );
    let root = film_root("s6-big", Some(&big));
    let said = service(&root)
        .with_samples_cap(u64::MAX)
        .sample()
        .err()
        .expect("no start")
        .to_string();
    assert!(said.contains(reason::SAMPLE_TOO_LARGE), "{said}");
}

/// TS-12: the shipped sample shape `title = { en = "..", de = ".." }` LOADS on a `line` field (the same edge parser as a door write); a plain
/// string is untagged; a table on a field that is no text object is still refused; a bad tag in the table is no start.
#[test]
fn ts12_a_sample_table_loads_on_a_line_field() {
    let line = |root: &std::path::Path| {
        let sheet = root.join("film/catalog/commands.json");
        let text = std::fs::read_to_string(&sheet).expect("the sheet");
        std::fs::write(
            &sheet,
            text.replacen("\"basic\": \"text\"", "\"basic\": \"line\"", 1),
        )
        .expect("the sheet");
    };
    let set = "[[movies]]\nid = \"a\"\ntitle = { en = \"Arrival\", de = \"Ankunft\" }\n[[movies]]\nid = \"b\"\ntitle = \"Plain\"\n";
    let root = film_root("ts12", Some(set));
    line(&root);
    let parts = started(&root);
    let query = || {
        let mut q = fs_kernel_interfaces::module::PageQuery::default();
        q.form = "rows@1.0.0".into();
        q
    };
    let page = runtime()
        .block_on(fs_kernel_interfaces::module::ModuleRead::page(
            &parts,
            &support::who(fs_kernel_interfaces::module::Actor::Person),
            query(),
        ))
        .expect("a page");
    let titles: Vec<_> = page
        .records
        .iter()
        .filter_map(|r| r.values.iter().find(|v| v.path == "title"))
        .collect();
    let both = titles
        .iter()
        .find(|v| v.text == "Arrival")
        .expect("the table's record");
    assert_eq!(
        fs_object_host::TextMap::of_line(&both.text_map)
            .entries()
            .len(),
        2
    );
    assert!(
        titles
            .iter()
            .any(|v| v.text == "Plain" && v.text_map.is_empty())
    );
    // a bad tag in the table is no start; a table on a non-text field still is (S-3b)
    let bad = "[[movies]]\nid = \"a\"\ntitle = { \"not a tag\" = \"A\" }\n";
    let root = film_root("ts12-bad", Some(bad));
    line(&root);
    assert!(says(&root).contains(reason::SAMPLE_REFUSED));
}
