//! The secret floor of the text code: a text value sits in the index of the record, and the index never holds a secret.
//!
//! Pattern: Guard (a check at the sheet, once; the codec itself knows no secret). A field of the sheet that is a text object (`line` /
//! `prose`) and is marked `secret` is no start; a field of the basic type `secret` is never a text field (one basic word per field), so
//! the codec is never asked to index it. Deviation: none.

use fs_kernel_module::CatalogField;

use super::sheet_words::kind_of_word;

/// Whether this field of the sheet is a text object that asks to be secret (refused at start, `host.sheet.text-secret`).
pub(crate) fn is_secret_text(field: &CatalogField) -> bool {
    kind_of_word(field.basic.word()).is_some() && field.secret.is_some()
}

/// Whether this field of the sheet is secret by EITHER mark (the basic type `secret`, or `"secret": true` on any field): one
/// test for everything that LISTS fields (the derived form entries); such a field is never named, never a column, never in `fields`.
pub(crate) fn is_secret_field(field: &CatalogField) -> bool {
    field.basic.word() == "secret" || field.secret.is_some()
}
