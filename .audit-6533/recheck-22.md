# State 22 (the settings' account sync): re-check

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `bcff95d10d` (#5764) drops `SettingsSyncState.savedAt` (the shared state is the phase alone), drops `kick`'s `stopped` guard (only the debounce and `flushNow` call it, and `stop` clears the one and unhooks the other, while `onChange` still returns when stopped: M12 holds) and rewrites `persist`'s merge and `readClock`'s check to the same effect; `d13d9d786d` (#5891) sets the hook's `token` and `api` refs in a layout effect rather than during render (M14 and M15 hold); neither moves a row.

## ROW EDITS:

None. Fields still name what the code holds (`savedAt` was never listed; the module's `state` is now `{ phase }` only).

## CITATION SCAN:

All 16 vitest citations (M1 to M17; M3 and M11 cite none of their own) found verbatim in `apps/web/src/settings/accountSync.test.tsx` and `apps/web/src/fx/settings.test.ts`. No Rust citations.

## TESTS RUN:

None needed: no row moved and no test was added. (Citation scan: a script over the section's last column, `git grep`/substring per title.)
