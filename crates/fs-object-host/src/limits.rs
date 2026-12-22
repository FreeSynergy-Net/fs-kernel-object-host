//! The ceilings the host holds as data, never as a literal in the code that uses them.
//!
//! Pattern: Value object (a named const with its reason; a later settings key replaces the default, the reader takes the number from
//! its holder). Deviation: the settings key is a card in `CHECKLIST.md`, so the default is a const today.

/// The most bytes of one sheet file (`catalog/commands.json`, `catalog/forms.json`) the host reads: 1 MiB. The sheets of the shipped
/// modules are a few KiB; a file far over that is a mistake or an attack on the memory of the host, so it is NO START (fail closed).
pub const SHEET_FILE_MAX: u64 = 1 << 20;

/// The reason words (names of text objects) of a sheet file that is not read. The text files of the host are a card; the names are
/// fixed here until then.
pub mod reason {
    /// The file or the way to it is not the system's (a link, not owned by the system, writable by others, outside the system places).
    pub const NOT_TRUSTED: &str = "host.sheet.not-trusted";
    /// The file is bigger than [`super::SHEET_FILE_MAX`].
    pub const TOO_LARGE: &str = "host.sheet.too-large";
    /// The file cannot be read, or is no text.
    pub const UNREADABLE: &str = "host.sheet.unreadable";
    /// `commands.json` is not there (a module with no sheet is no start).
    pub const MISSING: &str = "host.sheet.missing";
    /// `forms.json` is there but does not parse (a missing one is allowed).
    pub const FORMS_UNREADABLE: &str = "host.sheet.forms-unreadable";

    /// Two handlers for one command key (two kinds under one key, or a native word on a shared key).
    pub const KEY_TAKEN: &str = "host.start.key-taken";
    /// A hybrid module's native handler whose word the sheet does not declare (the sheet is the one list of what the module answers).
    pub const NATIVE_UNDECLARED: &str = "host.start.native-undeclared";
    /// A native word whose declared parameters name a `secret` field (a secret value never travels as an argument; natives get ids).
    pub const NATIVE_SECRET_PARAM: &str = "host.start.native-secret-param";
    /// A word the sheet declares that no handler answers (neither a shared word nor a native one).
    pub const DECLARED_WITHOUT_HANDLER: &str = "host.start.declared-without-handler";
    /// The sheet's `host` line is not `>= x[.y[.z]]`.
    pub const HOST_LINE: &str = "host.sheet.host-line";
    /// The sheet needs a newer host than this binary.
    pub const HOST_TOO_OLD: &str = "host.sheet.host-too-old";
    /// The sheet's `module` differs from the name the signed catalog entry grants (or the name asked at the start).
    pub const NAME_MISMATCH: &str = "host.sheet.name-mismatch";
    /// The module name is reserved (vault, account, person, every native module).
    pub const RESERVED_NAME: &str = "host.sheet.reserved-name";
    /// The module name is claimed by more than one package.
    pub const DUPLICATE_CLAIM: &str = "host.sheet.duplicate-claim";
    /// The sheet's file does not belong to the package that was granted the name.
    pub const NOT_THE_OWNER: &str = "host.sheet.not-the-owner";
}

/// The most parts one owned field of a record holds when its sheet names no `max_parts` of its own. A default as data; a sheet may
/// ask for more or fewer, never beyond [`PARTS_HARD_MAX`].
pub const PARTS_DEFAULT_MAX: usize = 200;

/// The floor no sheet lifts: the most parts of one owned field, whatever `max_parts` says (a sheet that asks for more gets this).
pub const PARTS_HARD_MAX: usize = 1_000;
