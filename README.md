# fs-kernel-object-host

The one shared host that serves any object kind described as data. Every kind gets create, edit, delete, restore and list from here, written once, with no module code. Rights stay in the shared door.

## What is here (working version, only lightly tested, may change)

Crate `fs-object-host`:

- `HostUnit`: the unit of work of one request, the port of the shared write words (`fs-record-words`) over the object store (`write_by`). The trash is the index field `trashed`; a purge is the store's delete plus `purge_object`; a record of another kind is unknown to a word.
- `WordHandler`: one handler per `<kind>.<word>` (a word object plus a resolved kind), registered in `Handlers`.
- `handlers_of`: builds the handlers from the kinds the sheets name and does not start (a `StartProblem`) when a joined word has no word object, a rule names an unknown maker, or a command key is taken twice.

No kind name and no command key stands in the code: both are data of the sheet.

- `ObjectHost` (`Parts`): the declaration of the sheets, the rights rule found by name (`HostRights`, no handlers without one), `page()` by form without the trash, revert, feed.

## Owned parts

An `owned` field of a kind whose target is another hosted kind with no word of its own (`sets = []`) holds PARTS of the record: the credits of a movie, the languages of a text. A part is not a record of its own:

- It is written through the parent's `create` and `update`. The arguments are `credits[0].role`, `credits[0].character`, ... one list entry per index; `credits[0].id` keeps a part that is there (the host gives every new part its id), `credits[]` empties the list. An `update` REPLACES the list: a part not in it is removed, the order is the order sent. A bad part refuses the whole write; the parent's `expect` covers all parts.
- It is read only through the parent: `page` shows the parts nested as `credits[0].id`, `credits[0].role` ... in order. The page of the part kind is answered as a form nobody has, a word of the parent kind on a part id as an id that is not there (a part id counts only together with its parent).
- Trash, restore, purge and undo take the parent and its parts as ONE unit. The rights and the secret floor are the parent's; the unit's activity is the parent's.
- `max_parts` on the owned field in the sheet sets the most parts (default 200, never above 1000). If the owned field is `read_only`, the shared words refuse it and only the native words of a hybrid module write the parts: `HostUnit::create_with_parts`, `add_part`, `set_part`.

The sheet is trusted input only from a trusted place: `HostService` reads it through `fs-trusted-path` (system-owned way, no link, not writable by others), with a size ceiling of 1 MiB (`SHEET_FILE_MAX`). So the program serves only modules below the system places; a `--modules` folder elsewhere is no start. A `forms.json` that does not parse is no start (a missing one is fine).

## Who sees which record (`sees`) and how far an AI may go (`ai_access`)

Both are keys of a kind entry in `catalog/commands.json`; the host reads them at start (a fault is no start) and applies them on every read path, every write and every native on the unit.

```json
{ "kind": "messages", "object": "Message", "ai_access": "write",
  "sees": [
    { "owner": true },
    { "via": "participants" },
    { "via": "seats.player" },
    { "through": "context" },
    { "group": "team" },
    { "by": "memberships", "of": "conversation", "who": "person", "on": "context",
      "at": "sent", "from": "joinedAt", "until": "leftAt", "unless": "sharedHistory" },
    { "by": "self", "who": "reader" },
    { "shipped": true } ] }
```

- `ai_access`: `"no"`, `"read"` or `"write"` (any other word, a bool or another case is no start `host.sheet.ai-access`; a sheet with no `ai_access` in any kind is the old format and reads as `no`; in the new format every kind says it). It is the MOST a kind allows, never a grant: the rights and the permit of the door still decide. `purge` is person-only under every value; bots, module seats and senders the door could not place are refused under every value; an AI write is stamped with the AI actor; the owner of an AI-made record is the person the AI acts for.
- `sees` is one source or a list of sources, OR-combined; none = OWNER ONLY. The owner (the record's `attributedTo`, else the owner of the store) always sees. `via` names people or groups by a reference field (`"<owned field>.<part field>"` goes one level into an owned part); `group` names groups only; `through` is "whoever sees the record my field points at"; `by = "<join kind>"` is a REVERSE reference (the join record's `of` field points at this record, or at the record `on` names; its `who` is the person) with an optional window (`at` of this record, `from` / `until` of the join, `unless` a flag that lifts `from`), the UNION of all a person's join records; `by = "self"` is the person a field names; `shipped` is the sample and shipped layer, seen by every person. Every named field must exist with a fitting type; the three times of a window must be host-stamped (`read_only`) timestamps; a `through` chain must not circle (`host.sheet.sees`). A root key `"sees_limits": {"hops": n, "scan": n}` lowers the hop and scan bounds (the code keeps a floor).
- A record a reader does not see is not there: NotFound in `get`, absent in lists, counts, cursors and the change list, the same answer as a record that does not exist.

## The generated sheet kit

`fs-object-host kit <module folder>` loads the sheet (trusted-path read) and runs the rows its data implies against an in-memory host: `ok <row> <kind>.<word>` or `FAIL <row> <kind>.<word>` per line. Exit 0 all ok, 1 a row failed, 2 the sheet could not be read (usage, io, not a trusted place), 3 the sheet is no start.

Not here yet: `command_of` (undo through the door), `changes()`, the binary `fs-object-host --module <name>`, and the sheet keys (`rights`, `rules`, `owned`) from the emitter. See `CHECKLIST.md`.

This repository is built with AI assistance (Claude), reviewed by the FreeSynergy sessions.

License: MIT OR Apache-2.0.
