---
id: R_NEW
title: "The gather lane files into staging's card statistics as it plays, and production's take each finished run once a day, as one batch named for the run (pull request #PRNUM; amends R1933001)"
cards: "§9.11; R1933001, R1976000, R5274000"
proven_in:
  - apps/web/src/net/env-production.test.ts
  - crates/server/tests/store/card_stats.rs
---

Not a rule of the game: when production's card statistics take the gather lane's games.

`gather.yml` files each file it plays into staging's database alone, through
`STATS_IMPORT_DATABASE_URL` (`training/file-records.sh`). Once a day, `gather-production.yml` takes
every gather run that finished in the last week and files each into production's database through
`PRODUCTION_STATS_IMPORT_DATABASE_URL` (`training/file-production.sh`): the run's record files, kept
as its artifacts, joined in name order into one file and imported as totals only ([[R1976000]]) with
`--batch-name gather-run:<run id>`. The batch is the SHA-256 of that name rather than of the file, so
production claims a run once whatever its files hold: filing it again, a day later or after a part
was run again, folds nothing. A run whose own `gather.yml` still filed into production as it played
(the runs before this ruling) is skipped. Nothing is read from staging's database: the record files
are the export.

So production's development figures are a day behind staging's at most, and [[R1933001]]'s gate pads
production's patches as before.

The owner's call (2026-11-28): each file a batch reads and rewrites most of a version's card totals,
`turns` and `co` among them ([[R5274000]]), so filing each of the lane's ten or so files an hour into
production as well doubled that load, and the organization's Supabase egress ran past its plan
(307 GB of 250 that day).

Rejected:
- A day to a batch. A day of the lane's games is far larger than a run's, and a run is the unit that
  is either finished or not; a run still playing waits for the next day.
- Claiming a run by its joined file's SHA-256. A part run again after the run was filed changes the
  file, and the run would fold a second time.
- Copying staging's development totals into production (`cutover.yml`'s `dev-stats`). It reads every
  development row of staging's database each time; it stays for repairing drift.
