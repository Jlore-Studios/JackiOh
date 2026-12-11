# State 3 (The dungeon run's position), re-check for #6533

NEW CHECKED-AT:
**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `94678b265c` (#6360, R711000) has the store's verbs answer a refusal as a `StatusLine` worded when the screen draws it, and keep the patch notice as a key (`"patchEndedRun"`) rather than a sentence, so `loadCore` now tells an applied held report from a refused one by `"say" in` rather than `typeof … === "string"` (the same branches: applied once and cleared, or dropped, D10 and D12), and the fight screen re-renders on a language switch; `148df33a3f` (#6121, R6027000) has a settled run report itself to the server's run counts (`reportFinishedRun`), after H is already cleared as before; `32ff6bb803` (#6350) formats the Embers cost with `formatNumber`; `5b6a7c2bbc` (#6092) and `6ced5a2001` (#5814) change `crates/run/src/lib.rs`'s comments only. None touches `row`, `col`, `phase`, HP or H's writes, so no row moves.

(The existing text then continues: "Checked before at `cfc78bd12f`, plus #5962's pull request. Since `fd8d5efe15` …".)

ROW EDITS:
None. Files, Fields and What moves it still read true: `holdFightReport`/`holdReport`, `loadCore` (row-and-column check, apply once through `step`/`runReduce` and clear, or drop), `step`, `startRun`, `abandonRun` (H cleared in the same tick) and `reloadCore` keep their H writes; `crates/run/src/lib.rs`'s `RunState`, `run_create`, `apply`, `fight_won`, `with_max_hp`, `run_node`, `run_enemy` changed in comments only (`6ced5a2001`'s and `5b6a7c2bbc`'s diffs have no non-comment line in this file). `fight_won`'s `expect("a fight stands on a node")` (D3's note) is still there (`lib.rs:1729`).

CITATION SCAN:
All 9 Rust citations (D1 to D9) exist in `crates/run/src/tests.rs`, `walk_tests.rs` and `map_fuzz_tests.rs`; D8's `walk_hp_zero_while_alive_fails` and `walk_hp_past_the_max_fails` (`walk_tests.rs:369`, `:377`) and `invariants.rs`'s `check_run_invariants` and `check_run_step` exist. All 8 vitest titles in D10 to D12 exist in `apps/web/src/dungeon/store.test.ts` and `apps/web/src/dungeon/fight/FightScreen.test.tsx` (D11's and D12's bare `store.test.ts` / `FightScreen.test.tsx` mean the dungeon's, beside same-named files under `apps/web/src/assault/`). None missing or renamed.

TESTS RUN:
None (no row moved and no test added). D12's test (`store.test.ts:715`) still has `runReduce` answer `{ error }` once, which `step` now wraps as a `StatusLine`, and `loadCore`'s `"say" in applied` then drops it, as the row says.
