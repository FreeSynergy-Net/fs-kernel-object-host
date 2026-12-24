//! The module that DEFINES `me` is never served by the standalone host program.
//!
//! Pattern: Sealed closed set (the kernel constant) + refusal in words. The program `fs-object-host --module <name>` takes the owner of
//! the installation from the person service (`installation_source`); the module that defines `me` IS that service, so the program
//! would wait for an answer from itself (the owner circle). That module is always started through its own program, which has no owner
//! wait. The set is the kernel's sealed constant `fs_trusted_path::DEFINER_OF_ME` (a closed set of one, Rust code, never data a sheet or
//! a package can add to); this crate holds no list of its own. Today the constant compares the NAME given to `--module`: a renamed copy
//! of the definer, installed under another folder name, is not refused until the verified identity of what `--module` resolves to is checked (card).

/// The words the program says when `module` is the definer of `me` (`None`: any other module, served as before).
#[must_use]
pub fn program_refusal(module: &str) -> Option<String> {
    fs_trusted_path::DEFINER_OF_ME.is(module).then(|| {
        format!(
            "fs-object-host: --module {module}: this module defines `me`, it is the source of the owner of the installation and never \
             asks for one. Start it through its own program (it has no owner wait); this program would wait for an answer from itself."
        )
    })
}
