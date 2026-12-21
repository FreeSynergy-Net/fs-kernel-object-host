# Changelog

Version = tag.

## Unreleased

- Additive (AI help, Claude Sonnet 5.5): `LayeredRecord`, `Layer`, `Source`/`Sourced` (what a reader of a shipped plus own record sees, each field with its source: inherited, own or cleared), `RecordName` (a checked record name) and the ports `RecordShelf` (get, names, put_own) and `ShippedShelf` (put_shipped, handed only to the install path). The store adapter and the kit rows follow.
- Security (object layer item G): the sheet is trusted input only from a trusted place. `HostService` reads `catalog/commands.json` and `forms.json` through `fs-trusted-path` (`SystemPlaces::read`: the way is owned by the system, no link, not writable by others, the open handle is the very file). The program uses the real system places, so a `--modules` folder outside them (or one the user can write) is no start (`host.sheet.not-trusted`); tests name their own place with `HostService::with_places`. Limit: Windows is checked by the same crate, but only the Unix rows are tested here.
- A sheet file is read with a ceiling (`SHEET_FILE_MAX`, 1 MiB, a named const with its reason in `limits`; a bounded read, so a file that grows after the check is refused too). Over the ceiling is no start (`host.sheet.too-large`); `HostService::with_cap` sets another one.
- A `forms.json` that is there but does not parse is no start (`host.sheet.forms-unreadable`, printed by the shell); a missing one is still allowed. Changed (behaviour): it used to give no forms silently.
- New public names: `SHEET_FILE_MAX`, `reason` (the names of the text objects of these reasons), `HostService::with_places`, `HostService::with_cap`.

## 0.1.0

- Working version, only lightly tested, may change (written with AI help, Claude Sonnet 5.5). First release of `fs-object-host`, the one host that serves any kind a module describes as a sheet, with no module code (object layer step 1, order 1b, S3):
  - `ObjectHost` (the parts of a module over the object store), `HostUnit` and `WordHandler` (the five shared write words `create`, `update`, `delete`, `restore`, `purge` behind the door), the fail-closed start check, pages by form, `changes()` (C4) and the revert path.
  - `declare` (`facts_of`, `declaration_of`, `audience_of`): every generated shared word is for a person at their own connection only (fail closed, until `Audience::not_ai()`).
  - Read floor: a field of the basic type `secret` is never shown to a sender that is not a person at their own connection (`SecretFloor` hides it as sensitive; the page leaves the value out).
  - `SheetSource` and `JsonSheet`: the kinds, words, rules, owned parts and forms of a module's emitted `catalog/commands.json` and `forms.json`.
  - `HostService` and the program `fs-object-host --module <name> [--modules DIR]` on the shell of every module service; a module name outside 1 to 40 bytes of `a-z`, `0-9`, `-` is no start.
  - Not yet: `command_of` answers `None` (a revert is refused), `blob()` is unsupported, old-key aliases are not resolved, the sheet is trusted from the folder it is read from (cards in `CHECKLIST.md`).
