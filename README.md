# fs-kernel-object-host

The one shared host that serves any object kind described as data. Every kind gets create, edit, delete, restore and list from here, written once, with no module code. Rights stay in the shared door.

## What is here (working version, only lightly tested, may change)

Crate `fs-object-host`:

- `HostUnit`: the unit of work of one request, the port of the shared write words (`fs-record-words`) over the object store (`write_by`). The trash is the index field `trashed`; a purge is the store's delete plus `purge_object`; a record of another kind is unknown to a word.
- `WordHandler`: one handler per `<kind>.<word>` (a word object plus a resolved kind), registered in `Handlers`.
- `handlers_of`: builds the handlers from the kinds the sheets name and does not start (a `StartProblem`) when a joined word has no word object, a rule names an unknown maker, or a command key is taken twice.

No kind name and no command key stands in the code: both are data of the sheet.

- `ObjectHost` (`Parts`): the declaration of the sheets, the rights rule found by name (`HostRights`, no handlers without one), `page()` by form without the trash, revert, feed.

Not here yet: `command_of` (undo through the door), `changes()`, the binary `fs-object-host --module <name>`, and the sheet keys (`rights`, `rules`, `owned`) from the emitter. See `CHECKLIST.md`.

This repository is built with AI assistance (Claude), reviewed by the FreeSynergy sessions.

License: MIT OR Apache-2.0.
