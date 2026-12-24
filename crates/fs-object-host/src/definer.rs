//! The module that DEFINES `me` is never served by the standalone host program.
//!
//! Pattern: Closed list (data behind ONE function) + refusal in words. The program `fs-object-host --module <name>` takes the owner of
//! the installation from the person service (`installation_source`); the module that defines `me` IS that service, so the program
//! would wait for an answer from itself (the owner circle). That module is always started through its own program, which has no owner
//! wait. The list is kernel data and is closed (it never grows by a module's own claim): this crate holds it in one function only so
//! that the data can move to its real place (the verified package identity of the installed definer) without a change of the rule.

/// The modules named in kernel data as the definer of `me`, by the name of the package. Today exactly one.
///
/// Card: the kernel's list also names the signer of the verified package; this stub compares the name only, which is enough for a
/// REFUSAL (a look-alike package is refused too, never admitted).
#[must_use]
pub fn definers_of_me() -> &'static [&'static str] {
    &["person"]
}

/// The words the program says when `module` is the definer of `me` (`None`: any other module, served as before).
#[must_use]
pub fn program_refusal(module: &str) -> Option<String> {
    definers_of_me().contains(&module).then(|| {
        format!(
            "fs-object-host: --module {module}: this module defines `me`, it is the source of the owner of the installation and never \
             asks for one. Start it through its own program (it has no owner wait); this program would wait for an answer from itself."
        )
    })
}
