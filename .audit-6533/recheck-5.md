# State 5 (The web's live game), re-check for #6533

NEW CHECKED-AT:
**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `6613f10923` (#6392, R3205000) has the queue banner's clock draw nothing in a hidden tab and the caught-up time once it shows, and `b1917c6583` (#6555, R6516000) moves that clock onto the shared `useVisibleNow`; the clock only draws, so the kept mode and moment (L14, L15) are as they were. `d13d9d786d` (#5891) sets `useLiveGame`'s, `useQueueFollow`'s and `/play`'s watch's callback refs in a layout effect rather than in render, and has `/play`'s watch clear its unreachable notice (R3792000) as the wait ends rather than on each idle effect run; the effect still starts each wait's `endedReads` at 0 (L10). None moves a row.

(The existing text then continues: "Checked before at `cfc78bd12f`, plus #5962's pull request. Since `fd8d5efe15` …".)

ROW EDITS:
None required. Files, Fields and What moves it still read true (`useQueueFollow`, `useLiveGame`, `rememberQueued`, `forgetQueued`, `readQueuedSince`, `QUEUE_SINCE_KEY` in `liveGame.ts`; `callWithRenewal` in `gate.ts`).

Optional, not caused by a moved row:
- L14 could cite #6392's hidden-tab test beside the clock's. old: `` `apps/web/src/shell/MenuShell.test.tsx` › "R3729001 the clock counts from when the tab queued and advances every tick" |`` → new: `` `apps/web/src/shell/MenuShell.test.tsx` › "R3729001 the clock counts from when the tab queued and advances every tick", › "R3729001 a hidden tab's clock stands still and shows the caught-up time at once on show" (its clock draws nothing while hidden, R3205000) |``
- Two bare `›` read against the wrong file by the doc's own rule (a bare `›` repeats the row above's file): L15's first title, "R3729001 a missing or malformed moment reads as none", follows L14's last file (`MenuShell.test.tsx`) but is in `apps/web/src/net/liveGame.test.tsx`; B1's title (and so B2 to B4's) follows L17's last file (`apps/web/src/routes/play.test.tsx`) but all are in `apps/web/src/net/liveGame.test.tsx`. Fixes:
  - L15: old `› "R3729001 a missing or malformed moment reads as none"; ` → new `` `apps/web/src/net/liveGame.test.tsx` › "R3729001 a missing or malformed moment reads as none"; ``
  - B1: old `› "R765 useLiveGame is the account's game, and none for an account that is not ready"` → new `` `apps/web/src/net/liveGame.test.tsx` › "R765 useLiveGame is the account's game, and none for an account that is not ready" ``

CITATION SCAN:
All 26 vitest titles in L1 to L17 and B1 to B4 exist (`liveGame.test.tsx`, `MenuShell.test.tsx`, `routes/play.test.tsx`; the two `…`-shortened B2 titles prefix-match). None missing or renamed; only the two bare-`›` file attributions above are off.

TESTS RUN:
None (no row moved and no test added).
