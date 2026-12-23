# Conformance rows of the shared object host

Which behaviour is locked by which test. `rows.rs`, `hosted.rs`, `declare.rs`, `secret.rs`, `start.rs` were there first;
`kit_rows.rs` and `kit_secret_rows.rs` add what was missing. IGNORED = an open card as an executable row (fails when un-ignored).

| Row | Behaviour | Test | State |
|---|---|---|---|
| R1 | create/update/delete/restore/purge, kind without module code | rows.rs `a_sheet_only_kind_goes_through_the_whole_life`, `what_the_description_refuses_is_refused`, `a_kind_without_restore_deletes_for_good` | covered |
| R2 | trash: out of page(), restore back, purge for good | hosted.rs `a_page_leaves_out_the_trash` (delete only); kit_rows.rs `r2_restore_brings_...` | covered (restore, purge added) |
| R3 | a rule by NAME refuses a word with its reason | rows.rs `a_rule_of_the_sheet_protects_the_anchor` (403); kit_rows.rs `r3_a_refused_word_names_its_reason...` | covered (reason added) |
| R4 | owned part goes with owner (delete/restore/purge, M9) | rows.rs `owned_parts_go_with_their_owner_in_one_unit` | covered |
| R5 | start fails closed: no word object, unknown maker (M1, M11), key taken, unknown rights | start.rs (5 tests) | covered |
| R6 | secret field hidden from a non-person | secret.rs `a_secret_field_is_shown_to_a_person_only`; kit_secret_rows.rs `r6_a_bot_never_sees_...` (also the value text) | covered |
| R6/K2 | withheld secret field marked hidden in the answer | kit_secret_rows.rs `k2_...` | IGNORED (card K2) |
| R6/K3 | filter/sort on a secret field refused for a non-person | kit_secret_rows.rs `k3_...` | IGNORED (card K3) |
| R7 | every generated word PeopleInPerson | declare.rs `every_generated_word_is_for_a_person_in_person_only`; kit_rows.rs `r7_no_bot_is_admitted_on_any_generated_word` (`Declaration::admit`, all five words) | covered. The reads (page) carry no audience of their own; the secret floor (R6) is their only gate |
| R8 | revert of an unknown change is refused (`admit_revert`, 404, also for a real change until `command_of` is built) | kit_rows.rs `r8_...` | covered (today's behaviour; the `command_of` card changes the real-change case) |
| R9 | naming field names the envelope; `trashed` is an index field, not content | kit_rows.rs `r9_...` | covered |
| R10 | an old key is not served today | kit_rows.rs `r10_an_old_key_is_not_served_today` | covered |
| R10 | old key resolves to its primary BEFORE the door check, never bypasses a right | kit_rows.rs `r10_an_old_key_resolves_...` | IGNORED (security must `old_keys`) |
| R-O1 | create a parent with 3 parts: three distinct ids, in order (Movie credits, ShownText languages) | owned_parts.rs `r_o1_...` | covered (built) |
| R-O2 | read the parent: parts nested in order, no flat id list | owned_parts.rs `r_o2_...` | covered (built) |
| R-O3 | a part is not readable alone: its form is an unknown form; update/delete/restore/purge on a part id answer like an id that is not there | owned_parts.rs `r_o3_...` | covered (built; fails without the gate in `HostUnit::object`) |
| R-O4 | update: one changed, one added, one dropped: list equals the sent list, unchanged ids stay, the dropped part is gone | owned_parts.rs `r_o4_...` | covered (built) |
| R-O5 | a bad part (missing required, wrong choice) refuses the whole write, nothing stored (create and update) | owned_parts_rules.rs `r_o5_...` | covered (built) |
| R-O6 | stale `expect` of the parent writes nothing | owned_parts_rules.rs `r_o6_...` | covered (built) |
| R-O7 | trash/restore/purge move parent and parts together; the parts are gone after purge | owned_parts_rules.rs `r_o7_...`; owned_parts_native.rs `trash_restore_purge_carry_parts_...` | covered (words already did it; proven for composed parts) |
| R-O8 | the parts follow the parent's rights through the door; a person who sees no parent sees no part; changes name the parent only | owned_parts_door.rs `r_o8_...` | covered (built) |
| R-O9 | the secret floor through the parent (`context[0].pin`) | owned_parts_limits.rs `r_o9_...`; kit_secret_rows.rs, secret_through_host.rs | covered (already worked) |
| R-O10 | a part id is valid only together with its parent (another parent's part id, an id on a create) | owned_parts_limits.rs `r_o10_...` | covered (built) |
| R-O11 | `max_parts` is data under a floor (`PARTS_HARD_MAX`), default `PARTS_DEFAULT_MAX` | owned_parts_limits.rs `r_o11_...`; owned_parts_native.rs `the_most_parts_hold_for_the_helpers_too` | covered (built) |
| R-O12 | a one-value owned field takes one part (help-context-like) | owned_parts_limits.rs `r_o12_...` | covered (built) |
| R-O13 | route B: a plain create/update carrying a `read_only` owned field is refused; natives write parts in one unit (`create_with_parts`, `add_part`, `set_part`), a read-only part field is set at create and refused on update | owned_parts_native.rs | covered (built) |
| R-O14 | undo of an update brings the dropped part back with the parent; a purged unit is not revertible | owned_parts_native.rs `undoing_an_update_...` | covered (built) |
| R-O15 | a purge of the parent purges every part an update dropped before (no object and no old image with `part_of` = parent remains); undo of a drop works before the purge | owned_parts_fix.rs `m2_...` | covered (built) |
| R-O16 | a parent list that names a foreign id (a part of another parent, another kind) deletes nothing foreign; the update is refused `unknown-record` | owned_parts_fix.rs `m3_...` | covered (built) |
| R-O17 | the re-stamp of a composed create/update (`Stamped::with_args`) keeps `who` and `at`; only the arguments differ (the part values become the ids); every proof of the sent command is dropped after the re-argue | owned_parts_restamp.rs `the_restamp_...` | covered (built) |
| R-O18 | a purge of the parent never purges a listed dropped id that was not a part of this parent (kind and `part_of` checked from its last image first) | owned_parts_fix.rs `a_purge_never_purges_...` | covered (built) |
| R-O19 | a poisoned `dropped` lock refuses the purge (fail closed) | src/unit/tests.rs unit test `a_poisoned_dropped_lock_refuses_the_purge` (needs the private state) | covered (built) |
| R-O20 | a generic create that names a read-only field of the PARENT kind is refused under the strict lock (`ReadOnly::Refused`), never the once-stored lock of a new part | owned_parts_ids.rs `r_o20_...` | covered (built) |
| R-O21 | the id the store makes is refused by name under every lock (new part and stored part): the host answers it as an unknown field | owned_parts_ids.rs `r_o21_...` | covered (built) |
| S-1 | a valid `samples.toml` serves its records through the host (three movies; the parent with two owned parts, in order) | sample_start.rs `s1_...` | covered (built) |
| S-2 | no `samples.toml` is the sample start as before: it starts, empty | sample_start.rs `s2_...` | covered (built) |
| S-3 | a record the checks of a write refuse (required, type, unknown field, a part without its required field, no `id`, a name twice, an unknown kind, a good set followed by a bad record) is no start, with `host.sample.*` and the record | sample_start.rs `s3_...` | covered (built) |
| TS-13 | a plain content write of a text field drops the stale keys in the same write; the page shows the new value | text_stored_rules.rs `ts13_...` | covered |
| TS-14 | a part's text field written through `set_part` shows on the parent's page | `ts14_...` | covered |
| TS-15 | a text field marked secret is no start; the index holds only text keys | `ts15_...` | covered |
| TS-16 | a 64 KiB prose value in an index value comes back whole (the store takes it) | `ts16_...` | covered |
| TX-11 | codec level: update de keeps en, the keys are replaced not added | text_values.rs `tx11_...` | covered |
| S-3b | a value of no shape (a table that is no part and no file, a list in a list), a `source` of another set, text that is no TOML, a table that is no list | sample_start.rs `s3b_...` | covered (built) |
| S-4 | two starts give the same ids, for the records and for their parts, each its own | sample_start.rs `s4_...` | covered (built) |
| S-5 | `open()` never contains samples and never reads the file (a broken `samples.toml` does not stop a real start) | sample_start.rs `s5_...` | covered (built) |
| S-6 | a sample file over the ceiling is no start; exactly the ceiling is read; a cap only lowers; a file over `SAMPLES_FILE_MAX` is refused whatever cap is asked | sample_start.rs `s6_...` | covered (built) |
| S-7 | update and delete of a sample row are refused `shipped-layer`; restore and purge are refused; a sample part by its own id is as good as not there; the record is unchanged after | sample_readonly.rs `s7_...` | covered (built) |
| S-8 | the own layer is free beside the samples: an own record is made, edited and deleted, the samples stay | sample_readonly.rs `s8_...` | covered (built) |
| P-1 | a name inside `samples/` (also in a sub folder) passes, as its canonical path | sample_paths.rs `p1_...` | covered (built) |
| P-2 | an absolute name, `..`, `.`, an empty name and a back slash are `path-escapes` | sample_paths.rs `p2_...` | covered (built) |
| P-3 | a link inside the folder that leads out (to a file, to the folder above) is `path-escapes`; a link that stays inside passes | sample_paths.rs `p3_...` | covered (built, unix) |
| P-4 | a missing file, a folder, a missing `samples/` folder are `file-missing`; over the byte ceiling is `file-too-large`; exactly the ceiling passes | sample_paths.rs `p4_...` | covered (built) |
| P-5 | a blob sample with a good file is `host.sample.blob-not-yet` (the byte store is not there) | sample_paths.rs `p5_...` | covered (built) |
| P-6 | the path checks come before the blob word, also through the start | sample_paths.rs `p6_...` | covered (built) |
| S-9 | a sample value for a `secret` field is refused `host.sample.secret`; without it the record starts | sample_secret.rs `s9_...`, fixture `modules/keys` | covered (built) |
| H-1 | the package root (`<modules>/<module>/`, the same for data-only and hybrid: a hybrid's `sheet/` is that root once installed) is where `samples.toml` is read; a broken `samples.toml` beside the package folder is never read | sample_paths.rs `h1_...` | covered (built) |
| S-a0 | read-only AND required link fields (`author`, `context`, `sent`) of a sample row are set once by the sample start and shown | sample_links.rs `s_a0_...`, fixture `modules/chat` | covered (built) |
| S-a | a reference to a Person in a sample row may only name a sample person (`people = [..]`) of the SAME set: a real id, an unknown name, no `people` are refused `host.sample.person` | sample_links.rs `s_a_...` | covered (built) |
| S-b | a door create naming the read-only fields is refused; also on the SAME host object after a sample start, each read-only field alone (the once-stored lock never leaks out of the start) | sample_links.rs `s_b_...` | covered (built) |
| S-c | the rows stay sample rows (update refused `shipped-layer`), an own record lives on the own layer, no `samples.toml` = no rows | sample_links.rs `s_c_...` | covered (built) |

Not testable without a change in src/: a Run-origin sender (`in_run`) on the shared words (the `Audience::not_ai()` card needs it).

## Text values (`line` / `prose`), edge side only

| Row | What it proves | Test | State |
|---|---|---|---|
| TX-1 | en + de + untagged round trip through `Translated`; AS2 out is `name` + `nameMap` (`content` + `contentMap` for prose) | text_values.rs `tx1_...` | covered |
| TX-2 | an invalid tag is refused, the detail names the key (M1) | `tx2_...` | covered |
| TX-3 | case variants of one tag, and one key twice, are a duplicate (M1) | `tx3_...` | covered |
| TX-4 | an empty map is refused (M3) | `tx4_...` | covered |
| TX-5 | languages / bytes per value / total bytes are data with a floor (M2); the type's own rule per language | `tx5_...` | covered |
| TX-6 | a TOML table is parsed by the same parser; a non-string value and a bad tag are refused | `tx6_...` | covered |
| TX-7 | an update that carries `de` keeps `en` and the untagged value (M7) | `tx7_...` | covered |
| TX-8 | a language is removed only by an explicit empty value; an absent one cannot be removed (M7) | `tx8_...` | covered |
| TX-9 | the full map whatever the viewer, no language parameter, order kept (M8) | `tx9_...` | covered |
| TX-10 | the sheet words `line` / `prose` and the ceilings on the field are read (interim) | `tx10_...` | covered |
| TS-1 | create with untagged + en + de: one index key per language in the SAME object (`title#`, `title#de`, `title#en`), the answer carries the full map, no `#` on the wire, a raw `title#de` argument is refused | text_stored.rs `ts1_...` | covered |
| TS-2 | update `title.de` keeps `en` and the untagged value (M7) | `ts2_...` | covered |
| TS-3 | removal only by an explicit empty value; left out keeps; removing what is not there is refused | `ts3_...` | covered |
| TS-4 | a stale `expect` is refused and writes nothing | `ts4_...` | covered |
| TS-5 | trash / restore / purge move all languages together; a purge leaves no key | `ts5_...` | covered |
| TS-6 | undo restores the map | `ts6_...` | covered |
| TS-7 | the tag is canonical before the key (`de-de` = `de-DE`, one key; together a duplicate) | `ts7_...` | covered |
| TS-8 | `max_languages` bounds the keys; bad tag, empty map refused; nothing written | `ts8_...` | covered |
| TS-9 | the unit (rules, `ask`, `sees`) reads the WHOLE map | `ts9_...` | covered |
| TS-10 | a field name with the separator is no start (refused by the typed catalog at the field name) | `ts10_...` | covered |
| TS-11 | the full map whatever the viewer (M8) | `ts11_...` | covered |
| TS-12 | the shipped sample shape `title = { en, de }` loads on a `line` field; a plain string is untagged; a bad tag is no start | sample_start.rs `ts12_...` | covered |
| S-3b | a table on a field that is not a text object is still refused `host.sample.value-shape` | sample_start.rs `s3b_...` | covered (text field today) |

## sees and ai_access (22.12., c5/sees)

| Row | Behaviour | Test |
|---|---|---|
| SRC-1..8 | owner, via, through, group (an AI is never a member), stay window (before join, closed stay, rejoin = union, sharedHistory lifts the start not the end), self, shipped, no key = owner only | sees_sources.rs |
| W-1 | `via = "seats.player"` one level into an owned part | sees_sources.rs `w1_...` |
| S1, S2a-c | write on an unseen record = NotFound (no oracle); a reader cannot write themselves into participants; a `through` target must be seen by the writer; a `self` field names the writer | sees_writes.rs |
| T-1 | a client-sent window time is refused (read-only); a window time that is not host-stamped is no start | sees_writes.rs, kit_sheet.rs |
| S3 | a data cycle and a chain over the hop floor are UNSEEN, a sheet cannot lift the floor | src/sees/tests.rs |
| S5 | a feed follows who sees now | sees_writes.rs |
| S7 | the scan ceiling bounds a list, the count is over what is seen | sees_writes.rs |
| W-2 | an unseen record leaves no trace in counts or cursors | sees_writes.rs |
| W-3 | a context reads as one actor (person, AI, nobody) | sees_writes.rs |
| start | unknown field / word / key, wrong type, a cycle, a bad ceiling word, old format = `no` | sees_start.rs, kit_sheet.rs |
| A-1..A-4, S6 | ceiling never a grant; AI write stamped as the AI, owner = initiator; instance lowering only lowers; purge person-only; bots and module seats refused under every value; secret floor | ai_access.rs |
| kit | derived rows on messaging, tasks, games; exits 0/1/2/3 | kit_sheet.rs |
