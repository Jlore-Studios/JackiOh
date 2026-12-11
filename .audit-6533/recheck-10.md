# State 10 (A live match's stored checkpoint): re-check

## NEW CHECKED-AT

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `af75482d70` (#5843, R5717000, R5717001) has Postgres's `matches_put_checkpoint` seal the body with AES-256-GCM under `ENGINE_SECRET_KEY`, its match id and column as associated data, and `matches_checkpoint` open it, so a body that does not open is a store error the rebuild fails on, not a checkpoint `verify` refuses (C19, new, below); the put's live-row guard (`for share`, C13) and the other columns are as they were, and the fake stores the body plain. `1b741d902b` (#6356, R6023000) has the log's written row move the actor's `last_action_at` beside the periodic checkpoint's queueing, which it leaves as it was, and adds `live_summary` and `Registry::summaries`, reads; `1afa8d4f1d` (#6306) folds `rebuild`'s two `fold_args` through one `stored_fold_args` (the same arguments); `11bb4cb7d1` (#6375) drops `play_telemetry_unfolded` with `timing-backfill`; `b69222c46c` (#6158) has `prepare_match` take the kept win-rate table; and `c34df78dac` (#6525), `4966bb871b` (#6410), `3f876f6b85` (#6455), `d2a0d99794` (#6396), `ca01e48ee1` (#6229), `148df33a3f` (#6121) and `adce971d7b` (#6133) change the players directory's, the blocks', the recent-games list's, the run counts' and sign-in's reads. None of these touches `Task::Checkpoint`, `write_checkpoint`, `verify` or `put_newer_checkpoint`, so no other row moves.

## ROW EDITS

1. Files. Old (verbatim): `` `crates/server/src/db/pg.rs` and `crates/server/src/db/fake.rs` `` + newline + `` (`matches_put_checkpoint`, `matches_finish`, `put_newer_checkpoint`). `` → new: `` `crates/server/src/db/pg.rs` and `crates/server/src/db/fake.rs` `` + newline + `` (`matches_put_checkpoint`, `matches_checkpoint`, `matches_finish`, `put_newer_checkpoint`; since #5843 Postgres's put seals the body and its read opens it, `crates/server/src/seal.rs`, R5717000). ``

2. The rows line in What moves it. Old: `Its rows are C1 to C18 and` + newline + `C10′ (C for checkpoint), never `R<n>`; K is state 9's.` → new: `Its rows are C1 to C19 and` + newline + `C10′ (C for checkpoint), never `R<n>`; K is state 9's.`

3. New row, after C18:

   `| C19 | a stored checkpoint whose sealed body does not open (Postgres) | Unreachable: every put seals the body under the current key with its match id and column as associated data, and a boot refuses while a stored value names a key it does not hold, else re-seals it under the current one (R5717000, R5717001). **Representable when serialized**: a body edited in place, or copied from another match's row | **Unspecified**: `matches_checkpoint` answers a store error ("does not open"), where a checkpoint `verify` refuses is passed over and the whole log folded (C7), so the rebuild fails as state 8's A6 (1011) on every socket, and the row stays, for no later seq is written while no actor runs | `crates/server/tests/store/postgres.rs::r5717000_sealed_at_rest::r5717000_the_raw_rows_hold_no_seed_or_checkpoint_in_the_clear_and_a_moved_value_does_not_open` (its moved seed, which `open_text` refuses as it refuses a body; Postgres only, `sh crates/server/tests/db/run.sh`) |`

   (Why it moves no reachable row: C7's poisons run on the fake, which stores the body plain, and an edited `seq` column still opens on Postgres, for the associated data is the column and the match id only, so C7's "seq" poison is refused by `verify` as before. C14, a put the store fails, now also covers a seal that fails, which needs a missing current key that the boot refuses outside `E2E=1`.)

## MISMATCH

None (C19 is unspecified and unreachable; for a person: R5717000 says what is sealed, not what a rebuild does with a sealed body that does not open).

## CITATION SCAN

Every Rust test cited in C1 to C18 and the co-op paragraph was checked for its `fn` in the named file (`…` resolved to the last file named) and its modules: all present. No vitest is cited.

## TESTS RUN

See the end of this file (filled in once the server suite has built).
