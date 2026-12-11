# State 14. The rematch book

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `f68b679485` (#6408) gives `next_seats`' stand-in deck a `format: None`, outside the book; `6ced5a2001` (#5814, comments) shortens the docs of `RematchEntry`, `offer`, `release` and `sweep` with the same meaning; neither moves a row.

## ROW EDITS:

None the commits require. One pre-existing citation to tidy (not moved by these commits, optional):

- O15, Expected column:
  old: `(`sweep_rematch_offers`' doc; R5296000, O17)`
  new: `(`RematchBook::sweep`'s doc and its `creating` test; R5296000, O17)`
  (`crates/server/src/api/rematch.rs`'s `sweep_rematch_offers` has no doc comment, at `cfc78bd12f` or now; the rule is `RematchBook::sweep`'s, `crates/shared/src/host/rematch.rs` lines 176 to 184, whose doc names the TTL and the live host and whose `retain` keeps `entry.creating`.)

Files, Fields and What moves it still read: `offer`, `seen`, `made`, `release`, `sweep`, `live_entry`, `in_rematch_window`, `in_again_window`, `HostCall::Made`, `RematchOffers`, `offer_as`, `rematch_seen`, `sweep_rematch_offers` and `app::spawn_start` all exist, as do the fields `offers`, `leans`, `at`, `finished_at`, `match_id`, `creating`, `generation` and `next_generation`.

## CITATION SCAN:

All 23 cited Rust tests exist in the named file and module (`crates/shared/tests/rematch.rs`, `crates/shared/tests/host_boundary.rs`, `crates/server/tests/api/rematch.rs`); none missing or moved.

## TESTS RUN:

See the end of this file.
