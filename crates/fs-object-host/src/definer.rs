//! The module that DEFINES `me` is never served by the standalone host program.
//!
//! Pattern: Closed list (data behind ONE function) + refusal in words. The program `fs-object-host --module <name>` takes the owner of
//! the installation from the person service (`installation_source`); the module that defines `me` IS that service, so the program
//! would wait for an answer from itself (the owner circle). That module is always started through its own program, which has no owner
//! wait. The list is kernel data and is closed (it never grows by a module's own claim): this crate holds it in one function only so
//! that the data can move to its real place (the verified package identity of the installed definer) without a change of the rule.

/// The modules named in kernel data as the definer of `me`, by the name of the package. Today exactly one.
///
/// Card (Advisor3 K1): the kernel's list also names the signer of the verified package. This stub compares the NAME given to
/// `--module` only: a renamed copy of the definer, installed under another folder name, is NOT refused here and is served. The refusal
/// by the verified identity (name and signer of what `--module` resolves to) comes with C1's sealed constant, with a row for a renamed copy.
#[must_use]
pub(crate) fn definers_of_me() -> &'static [&'static str] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_definers_is_closed_and_holds_person() {
        assert_eq!(definers_of_me(), ["person"]);
    }
}
