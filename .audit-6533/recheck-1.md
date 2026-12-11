# State 1 (A match actor's seat), re-check for #6533

NEW CHECKED-AT:
**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `1b741d902b` (#6356, R6023000) has both actors keep the newest written action's `at` (`last_action_at`) and answer the dev dashboard a `live_summary` that reads whether each seat's socket is open, which writes none of the seat's fields, and `6ced5a2001` (#5814, comments) shortens `duel.rs`'s and `duos.rs`'s comments; they move no row.

(The existing text then continues: "Checked before at `cfc78bd12f`, plus #5962's pull request. Since `fd8d5efe15` …".)

ROW EDITS:
None. Files, Fields and What moves it still read true: `live_summary` only reads `sockets[home]` (`is_open`) under the lock; `last_action_at` is outside the state. `on_disconnected` in both machines still returns for a seat that is `here`/connected (S17), and the comment-only commit changes no code line (its diff has no `+`/`-` line that is not a comment or blank).

CITATION SCAN:
Every Rust test cited in S1 to S17 exists in its named file (32 names, file and module checked): none missing or renamed. The non-test names in the rows (`attach`, `seat_of`, `person`, `send`, `Task::Disconnect`) still exist. S12's web files (`apps/web/src/game/net.test.ts`, `apps/web/src/duos/socket.test.ts`, `apps/web/src/routes/match.test.tsx`, `apps/web/src/duos/DuosRoute.test.tsx`) each still hold tests under "R3767000".

TESTS RUN:
None (no row moved and no test added; the scan was `git grep`/file reads only).
