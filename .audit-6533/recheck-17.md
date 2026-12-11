# State 17. A private lobby

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `b69222c46c` (#6158, R6004001) has `claim_and_start` read the win-rate table the card statistics' last load kept (`match_win_rates`, one row) where it loaded the snapshot, so a Best of 1 or All Random Start's window holds one row's read, not a load (J21, below); `3f876f6b85` (#6455) has `load`'s block drop and `invite`'s block check read every pair in one `blocks_between_many`, judging the same pairs (J11); `c491df77cc` (#6257, R6244000) runs `start_coop_match` on a task of its own from its seat reserve, inside a lobby's `begin_game`, which already ran on one (J33); `adce971d7b` (#6133) folds `get_me`'s four reads into one, outside `remove_account`; `31973a03d6` (#5869, comments) shortens `retention.rs`'s header. Only the first moves a row.

## ROW EDITS:

- J21, Reachable column:
  old: `A Best of 1 or All Random Start's window holds the card statistics' load, since #5374 after its room's create but before the room is claimed or any seat held (R5351000: about a minute on a freshly woken staging server)`
  new: `A Best of 1 or All Random Start's window holds the card statistics' win-rate read, since #5374 after its room's create but before the room is claimed or any seat held (R5351000), and since #6158 one kept row's read, never a load (R6004001, amending R5351000's minute on a freshly woken staging server)`
  (J21 stays Not checked; the read's order is R6004001's "When it is read", whose proving tests are `crates/server/tests/api/stats.rs`'s.)

No other Files, Fields or What-moves-it text moved: every route and helper named in Files exists (`lobby/mod.rs`'s `load` to `start` and `begin_game`, `lobby/store.rs`'s `Lobby`, `LobbyMember`, `lobbies_update`, `lobbies_reap`, `remove_lobby_rows`, `rooms.rs`'s `start_lobby_room` and `claim_and_start`, `duos/rooms.rs`'s `start_coop_match`, `retention.rs`'s `sweep_lobbies` under `lobbies.sweep`, `auth.rs`'s `remove_account`); J28's and J29's `lobby.start_revert_failed`, `lobby.start_record_failed` and the quoted comment ("a guest's next read of the lobby misses only where it is") still read (`lobby/mod.rs` lines 1168 to 1180).

## CITATION SCAN:

All 44 cited Rust tests in the table exist in the named file and module (`crates/server/tests/api/lobbies.rs`, `crates/server/tests/store/contract.rs`, `crates/server/tests/actor/social_live.rs`), and so does the note's `r3730000_every_lobby_change_reaches_its_members_alone` (`crates/server/tests/actor/social_live.rs` line 480); none missing.

## TESTS RUN:

See the end of this file.
