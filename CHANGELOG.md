# Changelog

Version = tag.

## Unreleased

- Added: `ObjectHost::start_with` (a hybrid module hands in the handlers of its own words) and `with_natives`; reason words `NATIVE_UNDECLARED`, `DECLARED_WITHOUT_HANDLER`, `KEY_TAKEN` in `limits::reason`; rows in `tests/hybrid.rs`.
- Changed (behaviour): a word the sheet declares that no handler answers refuses the start (`host.start.declared-without-handler`), also for a host of sheets only. The next release is 0.3.0, not a patch.

## 0.2.0

- Additive: the binding walk (`Bindings`, `Binding`, `Ancestry`, `BindingConflict`): which workflow a word starts for a kind, nearest binding up the extends graph, two nearest different workflows refused (cut §5a). Not yet wired to an `OffersSource` (follow-up).
- Additive (AI help, Claude Sonnet 5.5): `LayeredRecord`, `Layer`, `Source`/`Sourced` (what a reader of a shipped plus own record sees, each field with its source: inherited, own or cleared), `RecordName` (a checked record name) and the ports `RecordShelf` (get, names, put_own) and `ShippedShelf` (put_shipped, handed only to the install path).
- Additive: `StoreShelf` (the flat store as `RecordShelf` and `ShippedShelf`; index fields `shelf.name` and `shelf.layer`; (kind, name, layer) unique), `ShippedShelf::remove_shipped`; ten kit rows in `tests/shelf_kit.rs`.
- Changed (behaviour): `RecordName` refuses Unicode format characters (Cf). The door refuses a record that names `shelf.layer` (`layer-read-only`, 400) and any change to a shipped row (`shipped-layer`, 403); removing a row that is not shipped is `not-shipped` (404).
- Changed (behaviour): a generated shared word is declared `not_for_ai` (`audience_of`; before: for a person at their own connection only). With rpc 0.12.0 the door stamps the initiator: an AI seat, a run an AI started, a module seat and a seat nobody can place are refused (`ai-not-allowed`); a person in person and a run a person started pass; a system bot is not placed and is refused. Rows: `tests/initiator.rs`. Pins: `fs-kernel-interfaces` and `fs-kernel-module` 0.7.17, the rpc family 0.12.0, `fs-types` 0.1.21.
- A kind is resolved with `ResolvedKind::try_new`: a standard dimension registry that does not build is no start (`host.sheet.dimensions`), so measure fields (`4 ucum:{serving}`) are checked against it.
- Security (object layer item G): the sheet is trusted input only from a trusted place. `HostService` reads `catalog/commands.json` and `forms.json` through `fs-trusted-path` (`SystemPlaces::read`: the way is owned by the system, no link, not writable by others, the open handle is the very file). The program uses the real system places, so a `--modules` folder outside them (or one the user can write) is no start (`host.sheet.not-trusted`); tests name their own place with `HostService::with_places`, which exists only with the `test-support` feature (K1: no composition can hand the host a permissive place policy). The mode-bit rows are Unix only; the other rows run on Windows too, in a folder closed to Administrators like the tests of `fs-trusted-path`.
- A sheet file is read with a ceiling (`SHEET_FILE_MAX`, 1 MiB, a named const with its reason in `limits`; a bounded read, so a file that grows after the check is refused too). Over the ceiling is no start (`host.sheet.too-large`); `HostService::with_cap` sets a LOWER one (K1: a bigger cap is clamped to `SHEET_FILE_MAX`, never raised).
- A `forms.json` that is there but does not parse is no start (`host.sheet.forms-unreadable`, printed by the shell); a missing one is still allowed. Changed (behaviour): it used to give no forms silently.
- Fixed, Changed (behaviour): the real start (`HostService::sample` and `open`) now gives the store its OWNER (`OpenOptions::with_owner` of the stamped installation owner, the person the shell passes; never an argument of a client). Before, the store had no owner and refused every write with `not-accepted` (`bad-arguments`; the store says `store has no owner`). The owner is set once and idempotent: a second start brings the same person, a start for another person is refused by the store. No record is born (the owner's own record belongs to the person module); the rights rule still decides at the door (a foreign person, a bot seat and an unknown connection still cannot write). Row: `tests/anchor.rs`, sheet-only fixture `tests/fixtures/modules/memo`.
- New public names: `SHEET_FILE_MAX`, `reason` (the names of the text objects of these reasons), `HostService::with_places` (`test-support` only), `HostService::with_cap`, the feature `test-support`. Next release: 0.2.0 candidate (behaviour change above).

## 0.1.0

- Working version, only lightly tested, may change (written with AI help, Claude Sonnet 5.5). First release of `fs-object-host`, the one host that serves any kind a module describes as a sheet, with no module code (object layer step 1, order 1b, S3):
  - `ObjectHost` (the parts of a module over the object store), `HostUnit` and `WordHandler` (the five shared write words `create`, `update`, `delete`, `restore`, `purge` behind the door), the fail-closed start check, pages by form, `changes()` (C4) and the revert path.
  - `declare` (`facts_of`, `declaration_of`, `audience_of`): every generated shared word is for a person at their own connection only (fail closed, until `Audience::not_ai()`).
  - Read floor: a field of the basic type `secret` is never shown to a sender that is not a person at their own connection (`SecretFloor` hides it as sensitive; the page leaves the value out).
  - `SheetSource` and `JsonSheet`: the kinds, words, rules, owned parts and forms of a module's emitted `catalog/commands.json` and `forms.json`.
  - `HostService` and the program `fs-object-host --module <name> [--modules DIR]` on the shell of every module service; a module name outside 1 to 40 bytes of `a-z`, `0-9`, `-` is no start.
  - Not yet: `command_of` answers `None` (a revert is refused), `blob()` is unsupported, old-key aliases are not resolved, the sheet is trusted from the folder it is read from (cards in `CHECKLIST.md`).
