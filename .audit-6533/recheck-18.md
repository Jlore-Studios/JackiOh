# State 18. A room code and its challenge

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `11bb4cb7d1` (#6375, R6055000) removes `GET /api/challenges` (`challenges::list`), whose answer `GET /api/social` already carried (R3210000), so the two lists a challenge is on are `GET /api/social`'s (Q11, Q13, Q14, Q19, below); `b69222c46c` (#6158, R6004001) has `claim_and_start` read the win-rate table the card statistics' last load kept (`match_win_rates`, one row) where it loaded the snapshot, so the window before a join's claim holds one row's read, not a load (What moves it, Q2, Q6, Q22); `3f876f6b85` (#6455) and `d2a0d99794` (#6396) add the stores' `blocks_between_many` and `blocks_with`, which no route of this state calls (`assert_may_join`, `remove_friend` and `post_block` read as before); `af75482d70` (#5843) seals a match's seed at rest, `adce971d7b` (#6133) folds `get_me`'s reads into `me_reads`, and `c34df78dac` (#6525), `4966bb871b` (#6410), `ca01e48ee1` (#6229), `1b741d902b` (#6356) and `148df33a3f` (#6121) change the players list, the recent games, presence and the run counts; none of these touches `rooms_*`, `challenges_*`, `matches_discard_open`, `matches_reap_open` or `remove_profile_rows` (their bodies are unchanged since `cfc78bd12f` in both stores), so they move no row.

## ROW EDITS:

- What moves it (the join):
  old: `R5352000: the card statistics' win-rate snapshot first, a Conquest room's excepted, R5351000, then the claim`
  new: `R5352000: the win-rate table the card statistics' last load kept read first, one row since #6158 (R6004001), a Conquest room's excepted, R5351000, then the claim`

- Q2, Expected column:
  old: `a join loads the card statistics before it claims the room, so the room stays unjoined, nobody flagged or seated, while they load (R5351000)`
  new: `a join reads the card statistics' kept win-rate table before it claims the room, so the room stays unjoined, nobody flagged or seated, while it reads (R5351000; one kept row, never a load, since #6158, R6004001)`
  (Its test, `…::r890000_a_match_seat_is_claimed_atomically::r5351000_a_room_join_holds_nothing_while_the_statistics_load`, still reaches it: `sample_at_first_load` samples the tables at the fake's `MATCH_WIN_RATES_READ` call, `crates/server/tests/support/store.rs` line 109.)

- Q6, Reachable column:
  old: `(since #5374 the card statistics load before the claim, outside this window, R5351000)`
  new: `(since #5374 the card statistics' win-rate read comes before the claim, outside this window, R5351000; one kept row since #6158, R6004001)`

- Q22, Reachable column:
  old: `since #5374 that window holds the card statistics' load (R5351000: about a minute on a freshly woken staging server), for every join but a Conquest room's`
  new: `since #5374 that window holds the card statistics' win-rate read, for every join but a Conquest room's (R5351000), and since #6158 that read is one kept row, never a load (R6004001), so the window is no longer a freshly woken server's minute`

- Q11, Expected column (#6375):
  old: `| Listed to both (B48);`
  new: `| Listed to both by `GET /api/social` (B48, R3210000; #6375 removed its own `GET /api/challenges`, R6055000);`

- Q13, Expected column:
  old: `| Gone from both lists (B49),`
  new: `| Gone from both `GET /api/social` lists (B49),`

- Q14, Expected column:
  old: ``It stays `accepted`: neither side lists it,``
  new: ``It stays `accepted`: neither side's `GET /api/social` lists it,``

- Q19, Expected column:
  old: `| Listed by neither and its room`
  new: `| Listed by neither side's `GET /api/social` and its room`

- Q18, Expected column (a stale quote, not moved by these commits: `e5e690dfe3`, #5658, took "204, or 404" out of `challenges.rs` before `cfc78bd12f`):
  old: `**Unspecified**: `challenges.rs` has "204, or 404", and `ChallengeState`'s doc "Only an open one may be answered".`
  new: `**Unspecified**: `ChallengeState`'s doc (`crates/server/src/db/store.rs`) has "Only an open one may be answered", and nothing names the answer to one that is not (`challenges.rs` had "204, or 404" until #5658 shortened it).`

The routes Q1 to Q27 name otherwise still stand (`app.rs` ROUTES: `GET`, `POST /api/rooms`, `POST /api/rooms/:code/join`, `DELETE /api/rooms/:code`, `POST /api/challenges`, `POST /api/challenges/:id/decline`, `DELETE /api/challenges/:id`, `GET /api/social`; no `GET /api/challenges`, and `git grep "GET /api/challenges"` finds it nowhere outside R6055000), and so does every function named in Files (`open_room` to `take_seed_for_room`, `create`, `close`, `assert_may_join`, `sweep`, `remove_friend`, `post_block`, `remove_account`, `remove_profile_rows`, `push_social_after`). KNOWN DIVERGENCES changed only in its action-timestamps entry (#6375) and its non-uuid list (`blocks_with`, #6396), neither of which Q9 reads.

## CITATION SCAN:

All 47 cited Rust tests exist in the named file and module (`crates/server/tests/actor/rooms.rs`, `crates/server/tests/store/contract.rs`, `crates/server/tests/api/e2e.rs`, `crates/server/tests/api/challenges.rs`, `crates/server/tests/actor/social_live.rs`); Q9's `crates/server/tests/sql/03_match_lifecycle.sql` still holds its R110 check (line 848). One stale quote in an Expected column (Q18, above).

## TESTS RUN:

See the end of this file.
