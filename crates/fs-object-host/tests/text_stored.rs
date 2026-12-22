//! Text values (`line` / `prose`) stored in the index of the SAME object, one key per language: rows TS-1 to TS-12.
//! Pattern: Conformance kit - every row asks the handler by key as the door does and reads back through the page and the store.
#![allow(clippy::result_large_err)]

mod support;

use fs_objects::{ActivityId, By, Outcome, Store as _};
use support::runtime;
use support::texts::*;

/// TS-1 (D1, D4): a create with untagged + en + de is stored as ONE key per language in the same object; the answer carries the full map and
/// no raw key; the door's `title.<tag>` argument is the only spelling (a raw `title#de` is an unknown field).
#[test]
fn ts1_one_key_per_language_in_the_same_object() {
    let w = notes();
    let id = made_note(&w);
    assert_eq!(index_keys(&w, &id), ["title#", "title#de", "title#en"]);
    let (plain, tagged) = title(&w, &id);
    assert_eq!(plain, "Plain");
    assert_eq!(
        tagged,
        [
            ("de".into(), "Ankunft".into()),
            ("en".into(), "Arrival".into())
        ]
    );
    for v in &view(&w, &id).unwrap().values {
        assert!(!v.path.contains('#'), "{}", v.path);
    }
    let raw = run(
        &w,
        "create",
        None,
        None,
        &[("title", "X"), ("title#de", "Y")],
    );
    assert!(raw.is_err(), "a raw index key is no field");
}

/// TS-2 (M7): an update that carries `de` changes only `de`; `en` and the untagged value stay.
#[test]
fn ts2_update_de_keeps_en() {
    let w = notes();
    let id = made_note(&w);
    run(
        &w,
        "update",
        Some(&id),
        Some(&revision(&w, &id)),
        &[("title.de", "Ankunft 2")],
    )
    .expect("an update");
    let (plain, tagged) = title(&w, &id);
    assert_eq!(plain, "Plain");
    assert_eq!(
        tagged,
        [
            ("de".into(), "Ankunft 2".into()),
            ("en".into(), "Arrival".into())
        ]
    );
}

/// TS-3 (M7): a language goes only by an explicit empty value; leaving it out never removes it; a language that is not there cannot be removed.
#[test]
fn ts3_explicit_removal() {
    let w = notes();
    let id = made_note(&w);
    run(
        &w,
        "update",
        Some(&id),
        Some(&revision(&w, &id)),
        &[("slug", "s")],
    )
    .expect("an update that carries no title");
    assert_eq!(title(&w, &id).1.len(), 2, "left out is not removed");
    run(
        &w,
        "update",
        Some(&id),
        Some(&revision(&w, &id)),
        &[("title.de", "")],
    )
    .expect("a removal");
    assert_eq!(title(&w, &id).1, [("en".into(), "Arrival".into())]);
    assert_eq!(index_keys(&w, &id), ["title#", "title#en"]);
    let again = run(
        &w,
        "update",
        Some(&id),
        Some(&revision(&w, &id)),
        &[("title.fr", "")],
    );
    assert!(again.is_err(), "removing what is not there");
}

/// TS-4: a stale `expect` is refused and writes nothing (the revision of the object covers the whole map).
#[test]
fn ts4_a_stale_expect_writes_nothing() {
    let w = notes();
    let id = made_note(&w);
    let old = revision(&w, &id);
    run(
        &w,
        "update",
        Some(&id),
        Some(&old),
        &[("title.en", "Arrival 2")],
    )
    .expect("the first");
    let stale = run(
        &w,
        "update",
        Some(&id),
        Some(&old),
        &[("title.de", "Spaet")],
    );
    assert!(stale.is_err());
    let (_, tagged) = title(&w, &id);
    assert_eq!(
        tagged,
        [
            ("de".into(), "Ankunft".into()),
            ("en".into(), "Arrival 2".into())
        ]
    );
}

/// TS-5: trash, restore and purge move all languages together; a purge leaves no key behind.
#[test]
fn ts5_trash_restore_purge() {
    let w = notes();
    let id = made_note(&w);
    run(&w, "delete", Some(&id), None, &[]).expect("trash");
    assert!(view(&w, &id).is_none());
    assert_eq!(
        index_keys(&w, &id).len(),
        3,
        "the keys are in the same object, in the trash"
    );
    run(&w, "restore", Some(&id), None, &[]).expect("restore");
    assert_eq!(title(&w, &id).1.len(), 2);
    run(&w, "delete", Some(&id), None, &[]).expect("trash again");
    run(&w, "purge", Some(&id), None, &[]).expect("purge");
    assert!(w.object(&id).is_none(), "the object and its keys are gone");
}

/// TS-6: undo of a write restores the map as it was (the keys are in the object image).
#[test]
fn ts6_undo_restores_the_map() {
    let w = notes();
    let id = made_note(&w);
    let done = run(
        &w,
        "update",
        Some(&id),
        Some(&revision(&w, &id)),
        &[("title.de", ""), ("title.en", "Changed")],
    )
    .expect("an update");
    assert_eq!(title(&w, &id).1, [("en".into(), "Changed".into())]);
    let by = By::new("test", w.owner.clone());
    let activity: ActivityId = done.change.expect("a change").activity.parse().unwrap();
    let back = runtime()
        .block_on(w.store.revert_by(activity, &by))
        .unwrap();
    assert!(matches!(back, Outcome::Done(_)));
    assert_eq!(
        title(&w, &id).1,
        [
            ("de".into(), "Ankunft".into()),
            ("en".into(), "Arrival".into())
        ]
    );
}
