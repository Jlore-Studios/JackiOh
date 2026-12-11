# State 25 (the tutorial's account sync): re-check

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `4966bb871b` (#6410, `getPublicPlayers`' `before`), `ca01e48ee1` (#6229, `getReplays`' cursor) and `1cc6d52e40` (#5950, `buyPack`'s `count`) change other reads of `apps/web/src/net/api.ts` and move no row; `getTutorialProgress`, `putTutorialProgress`, `tutorial/accountSync.ts` and `tutorial/progress.ts` are unchanged.

## ROW EDITS:

None.

## CITATION SCAN:

All 16 vitest citations (TS1 to TS7, TS9 to TS16; TS8 and TS17 cite none) found verbatim in `apps/web/src/tutorial/accountSync.test.ts` and `apps/web/src/tutorial/progress.test.ts`. No Rust citations.

## TESTS RUN:

None needed: no row moved and no test was added.
