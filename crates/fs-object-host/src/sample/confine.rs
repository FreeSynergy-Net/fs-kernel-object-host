//! A file a sample record names stays INSIDE the package's `samples/` folder, and under a byte ceiling.
//!
//! Pattern: Guard (parse, don't validate) - the name a file carries in `samples.toml` is untrusted text; only the canonical path that
//! lies under the canonical folder leaves this function. No absolute name, no `..` or `.` part, no link that leads out.
//! Deviation: this checks the path at one moment; the reader that opens the bytes later must open exactly the returned path with a
//! bounded read (card with the byte store).

use std::path::{Component, Path, PathBuf};

use crate::StartProblem;
use crate::limits::reason;
use crate::start::problem;

/// The canonical path of the file `name` in the folder `samples`, when it is inside and at most `ceiling` bytes.
///
/// # Errors
/// [`StartProblem`] `host.sample.path-escapes` (empty, absolute, `..`, a drive, a link out), `host.sample.file-missing` (no such file,
/// or not a plain file), `host.sample.file-too-large` (more than `ceiling` bytes).
pub fn confined_sample_file(
    samples: &Path,
    name: &str,
    ceiling: u64,
) -> Result<PathBuf, StartProblem> {
    let escapes = || problem(reason::SAMPLE_PATH, "", name);
    let missing = || problem(reason::SAMPLE_FILE_MISSING, "", name);
    let relative = Path::new(name);
    let plain = !name.is_empty()
        && !name.contains('\\')
        && relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if !plain {
        return Err(escapes());
    }
    let root = samples.canonicalize().map_err(|_| missing())?;
    let file = root.join(relative).canonicalize().map_err(|_| missing())?;
    if !file.starts_with(&root) {
        return Err(escapes());
    }
    let meta = std::fs::metadata(&file).map_err(|_| missing())?;
    if !meta.is_file() {
        return Err(missing());
    }
    if meta.len() > ceiling {
        return Err(problem(reason::SAMPLE_FILE_TOO_LARGE, "", name));
    }
    Ok(file)
}
