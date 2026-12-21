# fs-kernel-object-host: checklist

What is left to complete this repo. Design: the object-layer cut (step 0 review first).

- [ ] Step 0: trait review of `RecordWord`, `ObjectHost`, `items@1` and the kind sheet shape (both advisors) gives YES
- [ ] Step 1: serve the recipe, workflow and person kind sheets with New / Edit / Delete / Restore from one place, no module code
- [x] 1b-S3 first slice (21.12.2026): `HostUnit`, `WordHandler`, `handlers_of` with the fail-closed start check (M1, M11), rows of order step 1 through the handlers on a real in-memory store, Windows check job
- [x] 1b-S3 round 2 (21.12.2026): `ObjectHost: Parts` (declared from a `Declaration`, rules by NAME through `HostRights` over `RightsCatalog`, page() by form leaving the trash out, revert over `revert_by`, feed); the record name field comes from the kind (`ResolvedKind::naming`); a purge only of what the unit just removed; no handlers without a rights name
- [ ] Card (checked 21.12.2026): the naming field is a `PartName` (lower camel, at most 64 bytes). No shipped sheet has a snake_case or kebab-case one (found: name, title, step). A kind that names one later is refused at build and the host does not start (fail closed)
- [ ] Card: `command_of` answers `None` (a revert is refused, never guessed) until the command of a unit is noted in the log; then undo works through the door
- [x] (21.12.2026, C4: `changes()` = `Store::changes_by` newest first in pages, src/changes.rs, tests/changes.rs) Card: `changes()` and `blob()` are `unsupported`; the trash view of `page()` and `may` of the rows; the `page()` query pushed into the store (today it filters in memory)
- [ ] `blob()` stays `unsupported`: the host stores fields as texts and `BasicType` has no binary type; a card at fs-kernel-types for a binary basic type (the blob store behind it is the wave-3 base module of PLAN-integration-core-modules).
- [ ] `changes()`: push the newest-first order into the store (today the whole list of the program or run is read and cut); `scope` and `form` are refused as `unsupported` until the host keeps a form per change; `command_of` stays `None`, so a change reads by its kind.
- [ ] 1b-S3 rest: binary `fs-object-host --module <name>` (reads `catalog/types.bin` + `commands.json`, serves `default_socket(<name>)`, over `fs-kernel-service-shell` `ServiceStart`) and the kit rows against a test sheet served by it
- [ ] Remove the path dependencies (fs-record-words, fs-kernel-service-kit) once fs-record-words 0.9.x with `ResolvedKind::words`, `owned_fields` and `unknown_makers` is released; until then CI is red on the path
- [ ] Card C3 (review): the sheet side (`rights`, `rules`, `owned = true`) from slice S2 replaces the hand-built test sheet
- [ ] Gate: no kind name inside host code; old-stock list of hand-written create/update/delete handlers only shrinks
- [ ] Full test and security review before V1 (door and permission code)
- [ ] Audience of the generated shared words (advisors 21.12.): `facts_of(kind)` gives every generated word `PeopleInPerson` (fail closed, ONE line, hand-declared natives keep their own Audience; a `secret` field is never AI-visible). BEFORE the workflow runner is wired to the host (S4) the line switches to `Audience::not_ai()` (needs the fs-kernel-interfaces card of the same name; the run is judged by its ORIGIN, the actor that started it, stamped by the door)
- [ ] Security must before any module ships `old_keys` (kind sheet, fs-tool-release c1-sheet-old-keys): the primary key is always `<kind>.<word>`; one handler registered under both names from the declaration; the host resolves an old key to its primary BEFORE the door check; test that an old name never bypasses a right, a rule or a human-only flag; a deprecation note per use may be logged
- [ ] `ResolvedKind::offers()`: the resolved kind answers word -> workflow name, minus the words it declares absent, locked with the reason, resolved once (CUT-object-layer §5a/§6); the pure data type `Offers` goes in fs-kernel-interfaces and `WorkflowName` in fs-kernel-types (advisors 22.12.), the host fills it from the resolved kind; consumed by fs-workflow-run and the components (1d)
- [ ] K2 (advisor 2): mark a withheld secret field as hidden (Sensitive) in the page answer, the way the AI seat does, instead of leaving it out silently
- [ ] K3 (advisor 2): refuse a filter or sort on a secret field for a sender who is not a person in person (order and filter leak the value)
- [ ] K4 (advisors 22.12.): the activity of a word is data of the word in `fs-record-words`, not the table in `declare.rs`; an unknown word is refused, never silently Update; the advisors differ on restore (Update, as trash is reversible, or the AS2 Undo of the Delete): settle when it is built
- [ ] Conformance rows: `crates/fs-object-host/tests/ROWS.md` lists covered rows and the open cards as ignored tests (K2, K3, old_keys); un-ignore each with its card
