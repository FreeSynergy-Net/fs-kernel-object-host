# fs-kernel-object-host: checklist

What is left to complete this repo. Design: the object-layer cut (step 0 review first).

- [ ] Step 0: trait review of `RecordWord`, `ObjectHost`, `items@1` and the kind sheet shape (both advisors) gives YES
- [ ] Step 1: serve the recipe, workflow and person kind sheets with New / Edit / Delete / Restore from one place, no module code
- [x] 1b-S3 first slice (21.12.2026): `HostUnit`, `WordHandler`, `handlers_of` with the fail-closed start check (M1, M11), rows of order step 1 through the handlers on a real in-memory store, Windows check job
- [ ] 1b-S3 rest: `ObjectHost: Parts` (declared() from resolved sheets, rules() by name from `RightsCatalog`, page() by kind that leaves trashed records out, revert and command_of over `revert_by`)
- [ ] 1b-S3 rest: binary `fs-object-host --module <name>` (reads `catalog/types.bin` + `commands.json`, serves `default_socket(<name>)`, over `fs-kernel-service-shell` `ServiceStart`) and the kit rows against a test sheet served by it
- [ ] Remove the path dependencies (fs-record-words, fs-kernel-service-kit) once fs-record-words 0.9.x with `ResolvedKind::words`, `owned_fields` and `unknown_makers` is released; until then CI is red on the path
- [ ] Card C3 (review): the sheet side (`rights`, `rules`, `owned = true`) from slice S2 replaces the hand-built test sheet
- [ ] Gate: no kind name inside host code; old-stock list of hand-written create/update/delete handlers only shrinks
- [ ] Full test and security review before V1 (door and permission code)
