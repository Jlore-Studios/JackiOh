# State 13. The match clock

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `6ced5a2001` (#5814) only shortens comments in all four files; it moves no row, but rewords the `clock.rs` comment T16 quotes (below).

## ROW EDITS:

- T16, Expected column:
  old: `**Unspecified**: only `clock.rs`'s comment says it ("Once a match is over it stays over: a late `sync` must never re-arm a deadline").`
  new: `**Unspecified**: only `clock.rs`'s comment says it ("Once a match is over it stays over: a late `sync` never re-arms a deadline").`
  (#5814 reworded the comment, `crates/shared/src/host/clock.rs` line 365. T18's quote, "A rebuilt host (§9.5) arms a fresh full deadline", still reads, now across lines 182 and 183.)

No Files, Fields or What-moves-it text changed: every function named in Files and every field in Fields still exists under its name (`grep` of `clock.rs`, `timer.rs`, `snapshot.rs`, `duel.rs`).

## CITATION SCAN:

All 49 cited Rust tests exist, in the named file and module (`crates/shared/tests/clock.rs`, `crates/shared/tests/duel.rs`, `crates/shared/tests/host_fuzz.rs`); none missing or moved.

## TESTS RUN:

See the end of this file.
