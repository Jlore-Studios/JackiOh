# State 2 (The engine's paused action), re-check for #6533

NEW CHECKED-AT:
**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `a2496319e3` (#6548, R6369000) adds `GameState.format` and `CreateGameOptions.format` (the format whose sets the random pools prefer), `a2c4f93fcb` (#5990, R5865001) a card's `crit_spent`, and `a24e8687a3` (#6130, R5718000) the prompt's `BoardPlace`, fields outside this state; `a24e8687a3` adds I24 (a captioned place has `prompt_places`), `8d6529e978` (#6355) I25, `2f491dfb7b` (#6394) I26 and `b5333f6694` (#6487) I27 and I28 (no play into, and nothing standing in, an open Black Hole's or the slashed void lane, R3554000, R3554002), and `48c994ff10` (#6207, R5653000) and `b69222c46c` (#6158, R6158000) widen I23 (Immutable text: grants judged, a restore's side let go). None touches `pending`, `work`, `work_cursor`, `mulligan`, `result` or I7 (`orphaned_work_findings`), so no row moves.

(The existing text then continues: "Checked before at `cfc78bd12f`, plus #5962's pull request. Since `fd8d5efe15` …".)

ROW EDITS:
None required. Files, Fields and What moves it still read true (`work.rs`'s `place`, `push_work`, `owe`, `park_work`, `take_work`, `drop_work`, `begin_work_cascade`, `drain_work`; `setup.rs`'s `open_mulligans`, `resolve_mulligans`; `game_over.rs`'s `end_game`; `reduce.rs`'s `answer_off_turn`; I7 unchanged at `invariants.rs:920`).

Optional clarity edit (not caused by a commit): row E4's citation `…::paused_action_states_3678::e3_e4_…` follows row E3's last path, which is `crates/cards/tests/cross/setup_and_mulligan.rs`, but the test lives in `crates/cards/tests/cross/paused_sequences.rs`. If wanted:
- old: `` `…::paused_action_states_3678::e3_e4_a_second_question_of_one_start_of_turn_clause_waits_with_the_turn_start_owed_past_the_cursor` (new; it also round-trips this state through JSON) ``
- new: `` `crates/cards/tests/cross/paused_sequences.rs::paused_action_states_3678::e3_e4_a_second_question_of_one_start_of_turn_clause_waits_with_the_turn_start_owed_past_the_cursor` (new; it also round-trips this state through JSON) ``

CITATION SCAN:
All 16 Rust citations in E1 to E12 exist in their files (`paused_sequences.rs`, `setup_and_mulligan.rs`, `crates/engine/tests/rules/{invariants,loop_cap,pauses}.rs`, `crates/cards/tests/cross/invariants.rs`), and E5′'s `i7_work_owed_behind_an_open_prompt_is_not_orphaned` is at `crates/engine/tests/rules/invariants.rs:120`. None missing or renamed (only E4's `…` reads against the wrong file, above).

TESTS RUN:
None (no row moved and no test added; the scan was `git grep`/file reads only).
