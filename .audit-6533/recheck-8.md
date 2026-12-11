# State 8 (A match's registry entry): re-check

## NEW CHECKED-AT

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `c491df77cc` (#6257, R6244000) runs a co-op room's join and a finished co-op game's Play again create on a task of their own from their seat claim (`app::spawn_start`), as a co-op lobby's Start already ran, so every co-op door now reaches the co-op A10c and the drain's `all_started` waits for each (the co-op paragraph, below); `app.rs`'s part only puts `duos_again_offers` behind an `Arc` for the task. `11bb4cb7d1` (#6375) removes `timing-backfill`, so A4's telemetry test lost its backfill half and its name (A4, below), and drops the `/api/stats/ci`, `/api/challenges` and `/api/chat/unread` routes and `App::ci_runs`. `1b741d902b` (#6356, R6023000) adds `Registry::summaries` and `DuosRegistry::summaries` for the admin Live tab, which copy the actors out of the map, let its lock go, then read each actor's own lock for its seats' sockets (`live_summary`), so they insert, rebuild and stop nothing and move no row. `1afa8d4f1d` (#6306) folds `rebuild`'s two `fold_args` through one `stored_fold_args` (the same arguments), `b69222c46c` (#6158, R6004001) has `prepare_match` take the kept win-rate table, `e673afff14` (#6363) adds the dashboard's daily routes and its `admin.daily` loop (which `stop_loops` ends and which reaches no registry), and `af75482d70` (#5843), `148df33a3f` (#6121), `3e9f01837f` (#6136) and `ff5dd6fde5` (#6122) touch `app.rs`'s env, routes, `SOCKET_PATHS` and comments; none moves a row.

## ROW EDITS

1. Row A4, its Does column. Old (verbatim):

   `crates/server/tests/actor/telemetry.rs::r1442_play_telemetry_through_the_actor::r1442_the_backfill_and_a_rebuild_fold_a_finished_match_after_the_reaper_dropped_its_actor`

   New:

   `crates/server/tests/actor/telemetry.rs::r1442_play_telemetry_through_the_actor::r1442_a_rebuild_folds_a_finished_match_after_the_reaper_dropped_its_actor`

   (Confirmed: #6375's diff of `telemetry.rs` deletes `r1442_the_backfill_and_a_rebuild_fold_…` and adds `r1442_a_rebuild_folds_…`, at `telemetry.rs:328`, in the same module. It still reaps the finished match past the window, then `actor_for` rebuilds it with a fresh window and the reaper drops it again: A4 through the real registry.)

2. The co-op paragraph below the table. Old (verbatim):

   `which `server.await` does not wait for once its request is cut off, so it reaches A10c: the mark stops the match it starts, and the drain waits for the task before it closes the store; a co-op room's join and the co-op rematch are still a request's.`

   New:

   `which `server.await` does not wait for once its request is cut off, so it reaches A10c: the mark stops the match it starts, and the drain waits for the task before it closes the store. Since #6257 (R6244000) a co-op room's join and a finished co-op game's Play again create run on such a task too, from their seat claim, so every co-op door reaches it, and `all_started` waits for each (`crates/server/tests/api/duos_rooms.rs::r6244000_a_coop_start_outlives_its_request::r6244000_a_coop_join_whose_request_is_dropped_still_starts_its_game`, `crates/server/tests/api/duos_again.rs::r6244000_a_play_again_create_outlives_its_request::r6244000_a_play_again_create_whose_request_is_dropped_still_publishes_its_game`: a request dropped mid-start, then `all_started`, finds the game started).`

   (`DuosRegistry::start` still checks the draining mark, `keep`, so the start on its own task that lands after the drain is stopped as the co-op A10c test shows; no new test needed.)

3. Optional, outside the commit list (found while checking A10c; for the caller to decide): A10c's sequence names "a rematch's create, a lobby's Start and a room's join (a challenge's accept with it)" as the 1v1 starts on a task of their own, but `api/series.rs:147` (#5423, R5417000, the series pick) and `api/queue.rs:1418` (#5421, R5418000, the queue sweep's pairing) also run on `app::spawn_start`, both before `cfc78bd12f` and outside state 8's files. If wanted, old: `a rematch's create, a lobby's Start and a room's join (a challenge's accept with it) run on a task of their own (`app::spawn_start`, R5296000, R5352000)` → new: `a rematch's create, a lobby's Start, a room's join (a challenge's accept with it), a series pick and the queue sweep's pairing run on a task of their own (`app::spawn_start`, R5296000, R5352000, R5417000, R5418000)`. The behaviour is As A10 either way (the `keep` mark and `all_started`), so the Does column stands.

No Files, Fields or What-moves-it text is made wrong: `summaries` is a read, and the co-op doors' task is the same `spawn_start` What moves it's drain names.

## MISMATCH

None.

## CITATION SCAN

Every Rust test cited in state 8 (rows A1 to A13 and the co-op paragraph) was checked for its `fn` in the named file and its modules: all present but A4's `r1442_the_backfill_and_a_rebuild_fold_a_finished_match_after_the_reaper_dropped_its_actor`, gone since #6375 (edit 1). State 8 cites no vitest.

## TESTS RUN

See the end of this file (filled in once the server suite has built).
