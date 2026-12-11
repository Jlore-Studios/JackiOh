# State 12. The web's social socket

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `148df33a3f` (#6121, R6027000) adds `socialSocketLive`, a read of `reads.live` for the server's wake check, and `b69222c46c` (#6158, R6015000) has every pushed frame but `social` move the read cache's write count (`noteWrite`) before its listeners read; neither moves a field, a transition or a row.

## ROW EDITS:

No row moved by the commits. Three citations whose bare `›` resolves to the wrong file (the row above's last named file is not where the test lives); name the file:

- V23, Does column:
  old: `› "R3214000 a drop while the tab is hidden reads nothing until it shows (R3205000)"`
  new: `` `polling.test.tsx` › "R3214000 a drop while the tab is hidden reads nothing until it shows (R3205000)" ``
  (the row above, V22, ends on `apps/web/src/game/net.test.ts`; the test is in `apps/web/src/together/polling.test.tsx`)

- V28, Does column:
  old: `› "R3214000 a dropped socket reopens on the match socket's backoff"`
  new: `` `socialSocket.test.ts` › "R3214000 a dropped socket reopens on the match socket's backoff" ``
  (the nearest row above with a file, V24, is `polling.test.tsx`; the test is in `apps/web/src/together/socialSocket.test.ts`)

- V30, Does column:
  old: `› "R4691001 input inside IDLE_QUIET_MS keeps the socket, and the count starts over"`
  new: `` `polling.test.tsx` › "R4691001 input inside IDLE_QUIET_MS keeps the socket, and the count starts over" ``
  (the row above, V29, ends on `apps/web/src/game/net.test.ts`; the test is in `polling.test.tsx`; V31's bare `›` then reads right)

## CITATION SCAN:

All 27 cited vitest titles exist verbatim (`grep -F`) in `apps/web/src/together/polling.test.tsx`, `apps/web/src/together/socialSocket.test.ts` and `apps/web/src/game/net.test.ts`. Only the three bare-`›` file resolutions above are wrong (V23, V28, V30); every title is right.

## TESTS RUN:

See the end of this file (run once the WASM package is built).
