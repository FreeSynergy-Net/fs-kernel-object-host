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

Not testable without a change in src/: a Run-origin sender (`in_run`) on the shared words (the `Audience::not_ai()` card needs it).
