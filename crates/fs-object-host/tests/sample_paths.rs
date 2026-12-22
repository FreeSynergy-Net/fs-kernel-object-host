//! A file a sample record names stays inside `samples/` of the package; a record with bytes is refused until the byte store is there.
//! Pattern: Conformance kit - one row per way a name can leave the folder, and one per way a blob sample is (not yet) served.
#![allow(clippy::result_large_err)]

mod support;

use std::path::{Path, PathBuf};

use fs_object_host::{SAMPLE_BLOB_MAX, confined_sample_file, reason};
use support::samples::*;

/// A closed folder of the tests with `samples/` holding `poster.txt` and, one level up, `outside.txt`.
fn folder(test: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("host-sample-paths-{test}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("samples/more")).expect("the folder");
    std::fs::write(root.join("samples/poster.txt"), "poster").expect("a file");
    std::fs::write(root.join("samples/more/deep.txt"), "deep").expect("a file");
    std::fs::write(root.join("outside.txt"), "secret").expect("a file");
    root
}

fn refused_as(samples: &Path, name: &str, ceiling: u64) -> String {
    confined_sample_file(samples, name, ceiling)
        .expect_err("refused")
        .says
        .to_owned()
}

/// P-1: a plain name, and a name in a sub folder, inside `samples/` are fine; the answer is the canonical path.
#[test]
fn p1_a_name_inside_the_folder_passes() {
    let root = folder("inside");
    let samples = root.join("samples");
    let file = confined_sample_file(&samples, "poster.txt", 100).expect("inside");
    assert_eq!(file, samples.canonicalize().unwrap().join("poster.txt"));
    confined_sample_file(&samples, "more/deep.txt", 100).expect("a sub folder is inside");
}

/// P-2: an absolute name, a `..` part, a `.` part, an empty name and a back slash leave or confuse the folder.
#[test]
fn p2_absolute_and_dotdot_names_are_refused() {
    let root = folder("escape");
    let samples = root.join("samples");
    let absolute = root.join("outside.txt");
    for name in [
        absolute.to_str().unwrap(),
        "/etc/passwd",
        "../outside.txt",
        "more/../../outside.txt",
        "./poster.txt",
        "",
        "more\\deep.txt",
    ] {
        assert_eq!(
            refused_as(&samples, name, 100),
            reason::SAMPLE_PATH,
            "{name:?}"
        );
    }
}

/// P-3: a link inside the folder that leads out is refused (the canonical path is checked); a link that stays inside is fine.
#[cfg(unix)]
#[test]
fn p3_a_link_that_leads_out_is_refused() {
    let root = folder("link");
    let samples = root.join("samples");
    std::os::unix::fs::symlink(root.join("outside.txt"), samples.join("out.txt")).unwrap();
    std::os::unix::fs::symlink(root, samples.join("up")).unwrap();
    std::os::unix::fs::symlink(samples.join("poster.txt"), samples.join("same.txt")).unwrap();
    assert_eq!(refused_as(&samples, "out.txt", 100), reason::SAMPLE_PATH);
    assert_eq!(
        refused_as(&samples, "up/outside.txt", 100),
        reason::SAMPLE_PATH
    );
    confined_sample_file(&samples, "same.txt", 100).expect("a link that stays inside");
}

/// P-4: a missing file, a folder instead of a file, and a file over the byte ceiling (exactly the ceiling passes).
#[test]
fn p4_missing_folder_and_too_big_are_refused() {
    let root = folder("size");
    let samples = root.join("samples");
    assert_eq!(
        refused_as(&samples, "none.txt", 100),
        reason::SAMPLE_FILE_MISSING
    );
    assert_eq!(
        refused_as(&samples, "more", 100),
        reason::SAMPLE_FILE_MISSING
    );
    assert_eq!(
        refused_as(&root.join("no-folder"), "a", 100),
        reason::SAMPLE_FILE_MISSING
    );
    confined_sample_file(&samples, "poster.txt", 6).expect("exactly the ceiling");
    assert_eq!(
        refused_as(&samples, "poster.txt", 5),
        reason::SAMPLE_FILE_TOO_LARGE
    );
    assert_eq!(SAMPLE_BLOB_MAX, 8 << 20);
}

fn with_file(test: &str, name: &str) -> String {
    let set = format!("[[movies]]\nid = \"a\"\ntitle = \"T\"\nposter = {{ file = \"{name}\" }}\n");
    let root = film_root(test, Some(&set));
    std::fs::create_dir_all(root.join("film/samples")).unwrap();
    std::fs::write(root.join("film/samples/poster.txt"), "poster").unwrap();
    says(&root)
}

/// P-5: a blob sample whose file is fine is refused `sample.blob-not-yet` (the byte store is not there), never a record without its bytes.
#[test]
fn p5_a_blob_sample_is_not_yet_served() {
    let said = with_file("blob", "poster.txt");
    assert!(said.contains(reason::SAMPLE_BLOB_NOT_YET), "{said}");
    assert!(said.contains("sample.blob-not-yet"));
}

/// P-6: the path checks come first, also through the start: a name outside the folder is `path-escapes`, a missing one `file-missing`.
#[test]
fn p6_the_start_checks_the_path_before_the_blob_word() {
    assert!(with_file("blob-up", "../samples.toml").contains(reason::SAMPLE_PATH));
    assert!(with_file("blob-none", "none.png").contains(reason::SAMPLE_FILE_MISSING));
}

/// H-1: the package root is where the sheet is read (`<modules>/<module>/`, for a data-only and a hybrid module alike: a hybrid's
/// `sheet/` folder IS that root once installed). Its `samples.toml` is served; a `samples.toml` beside it (the repo root, the folder
/// of the modules) is never read, even a broken one.
#[test]
fn h1_the_package_root_is_served_and_a_file_beside_it_is_not_read() {
    let root = film_root("hybrid", Some(&shipped_set()));
    std::fs::write(root.join("samples.toml"), "this is = not [ toml\n").unwrap();
    let repo = root.parent().unwrap().join("host-g-film-hybrid-decoy.toml");
    std::fs::write(&repo, "broken [").ok();
    let parts = started(&root);
    assert_eq!(movies(&parts).len(), 3);
    let _ = std::fs::remove_file(repo);
}
