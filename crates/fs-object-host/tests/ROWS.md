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

Not testable without a change in src/: a Run-origin sender (`in_run`) on the shared words (the `Audience::not_ai()` card needs it).
