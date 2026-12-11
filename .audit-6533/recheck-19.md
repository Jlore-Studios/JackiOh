# State 19. The card statistics' kept values

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `b69222c46c` (#6158, R6004000, R6004001) drops `win_rate_snapshot`, so a match start reads the win-rate row each load now keeps beside its answers (`kept_win_rates`, `match_win_rates`) and no longer reads through `kept_snapshot`; that pull request's own edit of this file rewrote What moves it to say so, and no row cited the start. `4966bb871b` (#6410, the players directory's cursor), `8f2fdac515` (#6454, `put_player`'s size check) and the `config.rs` commits `e673afff14` (#6363), `11bb4cb7d1` (#6375), `af75482d70` (#5843), `ca01e48ee1` (#6229) and `1cc6d52e40` (#5950) touch none of the kept-value lines nor the four constants named in Files (their values and docs unchanged since `cfc78bd12f`), and move no row.

## ROW EDITS:

None the commits require. One stale quote (not moved by these commits: `e5e690dfe3`, #5658, shortened the constant's doc before `cfc78bd12f`):

- P13, Expected column:
  old: `the constant's doc: "one read after it waits for its figures"`
  new: `the constant's doc: "how long past its time a kept card statistic no read renewed stays served while its next one is worked out"`
  (`crates/server/src/config.rs` lines 919 and 920, `CARD_STATS_KEPT_IDLE_SECONDS`.)

Files, Fields and What moves it otherwise still read: every function and type named in Files exists in `crates/server/src/api/stats.rs` (`kept_snapshot`, `CutFrom`, `Keep`, `kept_value`, `refresh`, `LoadStep`, `SnapshotLoad`, `LoadTicket` with `begin_at`, `SnapshotSource::load`, `WindowCut::window`, `TotalsCells`, `KeptReports` with `kept_cell`, `within_idle`, `held`, `loading`, `totals_cell`, `let_go`, the readers and the routes `get_loading`, `post_refresh`), and the four constants in `config.rs`; `stats.refresh.failed` (P10) and the fake's `statsTotals.loadAllPatches` and `statsTotals.loadRecords` (the note) still read.

## CITATION SCAN:

All 31 cited Rust tests exist in the named file and module (`crates/server/tests/api/stats.rs`, `crates/server/src/api/stats.rs::tests`); `r5274000_a_snapshot_is_kept_six_hours_and_the_reads_within_it_load_nothing` (P6) keeps its name, only its doc comment no longer names `win_rate_snapshot` (#6158). One stale quote in an Expected column (P13, above).

## TESTS RUN:

See the end of this file.
