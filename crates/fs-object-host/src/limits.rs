//! The ceilings the host holds as data, never as a literal in the code that uses them.
//!
//! Pattern: Value object (a named const with its reason; a later settings key replaces the default, the reader takes the number from
//! its holder). Deviation: the settings key is a card in `CHECKLIST.md`, so the default is a const today.

/// The most bytes of one sheet file (`catalog/commands.json`, `catalog/forms.json`) the host reads: 1 MiB. The sheets of the shipped
/// modules are a few KiB; a file far over that is a mistake or an attack on the memory of the host, so it is NO START (fail closed).
pub const SHEET_FILE_MAX: u64 = 1 << 20;

/// The most bytes of the sample file (`samples.toml` at the package root) the host reads: 1 MiB. A sample set is a few dozen records
/// of text (tens of KiB); a file far over that is a mistake or an attack on the memory of the host, so it is NO START (fail closed).
pub const SAMPLES_FILE_MAX: u64 = 1 << 20;

/// The most bytes of ONE file a sample record names in `samples/` of the package (a picture, a sound): 8 MiB. A sample is a small
/// example, never a real work; the create-with-blob ceiling of the byte store applies on top and a sample cannot lift it (the sample
/// start passes the bytes through the same limit once the byte store is there).
pub const SAMPLE_BLOB_MAX: u64 = 8 << 20;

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

    /// A `max_parts` (or `max_depth`) of the sheet is zero or above the code ceiling: the sheet is no start, never clamped.
    pub const PART_BOUND_OVER_CEILING: &str = "host.sheet.part-bound-over-ceiling";

    /// A text key (`max_languages`, `max_value_bytes`, `max_total_bytes`) of a field is zero or above the floor of the code: no start, never clamped.
    pub const TEXT_BOUND_OVER_CEILING: &str = "host.sheet.text-bound-over-ceiling";
    /// A `sees_limits` key (`hops`, `scan`) is zero or above the floor of the code: no start, never clamped.
    pub const SEES_BOUND_OVER_CEILING: &str = "host.sheet.sees-bound-over-ceiling";
    /// A count of the sheet does not fit the machine's number (never skipped silently).
    pub const BOUND_UNREADABLE: &str = "host.sheet.bound-unreadable";

    /// A `sees` rule of the sheet is not valid: an unknown source or key, a field that is missing or of the wrong type, a window time that
    /// is not a host-stamped timestamp, a `through` cycle.
    pub const SHEET_SEES: &str = "host.sheet.sees";

    /// A field says `of = "<kind>"` and the host registry has no checker of that name (the sheet is no start).
    pub const OF_UNKNOWN_KIND: &str = "host.sheet.of-unknown-kind";
    /// A field says `of = "<kind>"` but its basic word does not fit the value basic of the kind (`of` only narrows).
    pub const OF_BASIC_MISMATCH: &str = "host.sheet.of-basic-mismatch";
    /// At run time a checker of an `of` kind is missing: writes of that field refuse with this word, reads still work.
    pub const CHECK_MISSING: &str = "host.check.missing";

    /// A text field (`line` / `prose`) is marked `secret`: its values sit in the index of the record, which never holds a secret.
    pub const TEXT_SECRET: &str = "host.sheet.text-secret";

    /// Two handlers for one command key (two kinds under one key, or a native word on a shared key).
    pub const KEY_TAKEN: &str = "host.start.key-taken";
    /// A computed form named by a hosted kind or by two sources.
    pub const FORM_TAKEN: &str = "host.start.form-taken";
    /// A `projections` entry of the sheet that cannot be served.
    pub const SHEET_PROJECTION: &str = "host.sheet.projection";
    /// A kind that extends `history-entry` and cannot be served as one.
    pub const SHEET_HISTORY: &str = "host.sheet.history";
    /// A hybrid module's native handler whose word the sheet does not declare (the sheet is the one list of what the module answers).
    pub const NATIVE_UNDECLARED: &str = "host.start.native-undeclared";
    /// A native that replaces a generic word is declared wider than that word (open to an AI where the kind's ceiling bars it).
    pub const NATIVE_WEAKER: &str = "host.start.native-weaker";
    /// A native word whose declared parameters name a `secret` field (a secret value never travels as an argument; natives get ids).
    pub const NATIVE_SECRET_PARAM: &str = "host.start.native-secret-param";
    /// A sheet line asks for a caller limit this host does not know (a newer catalog): no start, never a weaker audience.
    pub const NATIVE_LIMIT_UNKNOWN: &str = "host.start.native-limit-unknown";
    /// A hosted kind whose words cannot be declared (a key or type name the contract does not accept); it is told by name, never as
    /// something else.
    pub const KIND_FACTS: &str = "host.start.kind-facts";
    /// A module WITH natives whose sheet declares a word that none of its natives serves (a half-served module does not start).
    pub const SHEET_WORD_UNSERVED: &str = "host.start.sheet-word-unserved";
    /// The answer of a word the sheet declares and nobody serves (a sheet-only module): a coded refusal, never a silent no-op.
    pub const WORD_UNSERVED: &str = "host.word-unserved";
    /// A native word declared twice by one module.
    pub const NATIVE_WORD_TWICE: &str = "host.start.native-word-twice";
    /// A native word whose key a kind of the sheet already declares (no silent winner).
    pub const NATIVE_WORD_TAKEN: &str = "host.start.native-word-taken";
    /// A native word whose key or kind name is no name.
    pub const NATIVE_WORD_BAD: &str = "host.start.native-word-bad";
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

    /// `samples.toml` or the way to it is not the system's (a link, not owned by the system, writable by others).
    pub const SAMPLE_NOT_TRUSTED: &str = "host.sample.not-trusted";
    /// `samples.toml` is bigger than [`super::SAMPLES_FILE_MAX`].
    pub const SAMPLE_TOO_LARGE: &str = "host.sample.too-large";
    /// `samples.toml` cannot be read, or is no text.
    pub const SAMPLE_UNREADABLE: &str = "host.sample.unreadable";
    /// `samples.toml` is not TOML, or has a shape the sample set does not have.
    pub const SAMPLE_SHAPE: &str = "host.sample.shape";
    /// The `source` line of `samples.toml` names another set than `<module>.sample`.
    pub const SAMPLE_SOURCE: &str = "host.sample.source-mismatch";
    /// A table of `samples.toml` is no kind of the module.
    pub const SAMPLE_UNKNOWN_KIND: &str = "host.sample.unknown-kind";
    /// A sample record has no `id` (its stable name), or two records of one kind have the same.
    pub const SAMPLE_NAME: &str = "host.sample.name";
    /// A value of a sample record has a shape no field takes (a table that is no part and no file, a list inside a part).
    pub const SAMPLE_VALUE: &str = "host.sample.value-shape";
    /// A sample record is refused by the checks every write passes (the detail says which); no start.
    pub const SAMPLE_REFUSED: &str = "host.sample.refused";
    /// A sample record names a value of a `secret` field (a secret never travels through the host).
    pub const SAMPLE_SECRET: &str = "host.sample.secret";
    /// A sample record names a person that is no sample person of its set (a real account is never named by a sample).
    pub const SAMPLE_PERSON: &str = "host.sample.person";
    /// A sample record names a file that is not INSIDE `samples/` of the package (absolute, `..`, a link that leads out).
    pub const SAMPLE_PATH: &str = "host.sample.path-escapes";
    /// A sample record names a file that is not there.
    pub const SAMPLE_FILE_MISSING: &str = "host.sample.file-missing";
    /// A file a sample record names is bigger than [`super::SAMPLE_BLOB_MAX`].
    pub const SAMPLE_FILE_TOO_LARGE: &str = "host.sample.file-too-large";
    /// A sample record carries bytes, and the byte store (create-with-blob) is not there yet: no start, never a record without its bytes.
    pub const SAMPLE_BLOB_NOT_YET: &str = "host.sample.blob-not-yet";
}

/// The most parts one owned field of a record holds when its sheet names no `max_parts` of its own. A default as data; a sheet may
/// ask for more or fewer, never beyond [`PARTS_HARD_MAX`] (above it the sheet is refused).
pub const PARTS_DEFAULT_MAX: usize = 200;

/// The floor no sheet lifts: the most parts of one owned field, (a sheet whose `max_parts` is 0 or above it is refused at start, never clamped).
pub const PARTS_HARD_MAX: usize = 1_000;

/// How deep parts may nest (a part of a part is depth 2; a top-level part is depth 1) when the sheet names no depth of its own. A default as
/// data; never beyond [`PART_DEPTH_HARD_MAX`]. A depth above the ceiling is REFUSED where it is asked for, never clamped.
pub const PART_DEPTH_DEFAULT: usize = 4;

/// The code ceiling of the nesting depth of parts (8; the DATA default stays [`PART_DEPTH_DEFAULT`] = 4 for every kind, a sheet key `max_depth` may ask for more, up to this ceiling, and a sheet above it is refused; the count bound `max_parts` stays the real limit; a raise of the ceiling is a reviewed code release).
pub const PART_DEPTH_HARD_MAX: usize = 8;

/// The most languages one `line` or `prose` value holds when its field names no `max_languages` (the untagged value counts). Data a
/// sheet may change, never beyond [`TEXT_LANGUAGES_HARD_MAX`].
pub const TEXT_LANGUAGES_DEFAULT: usize = 16;

/// The floor no sheet lifts: the most languages of one text value.
pub const TEXT_LANGUAGES_HARD_MAX: usize = 64;

/// The most bytes of ONE language of a `line` (the type's own ceiling, 4096 characters of at most four bytes). A sheet may only lower it.
pub const TEXT_LINE_BYTES: usize = 16_384;

/// The most bytes of ONE language of a `prose` (the type's own ceiling, 65 536 characters of at most four bytes). A sheet may only lower it.
pub const TEXT_PROSE_BYTES: usize = 262_144;

/// The most bytes of the whole map of one text value when its field names no `max_total_bytes`.
pub const TEXT_TOTAL_DEFAULT: usize = 1 << 20;

/// The floor no sheet lifts: the most bytes of the whole map of one text value (4 MiB).
pub const TEXT_TOTAL_HARD_MAX: usize = 4 << 20;

/// The character that joins a text field's name and a language tag into ONE index key of the record (`title#de`; the untagged value is
/// `title#`). Fixed by the field-name rule: a field name is `[a-z][A-Za-z0-9]*` (`PartName`), so `#` can never be part of one, and the
/// typed catalog reader refuses (`catalog-bad-value` at the field name) any field name that contains it, so a field name can never pose as `field#tag`.
pub const TEXT_KEY_SEP: char = '#';
