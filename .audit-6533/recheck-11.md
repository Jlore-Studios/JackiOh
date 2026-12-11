# State 11 (A notification's read mark): re-check

## NEW CHECKED-AT

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `b69222c46c` (#6158, R6015000) has `socialPoll.ts`'s `onPush` move the write count (`noteWrite`) before a `notification` or `notificationGone` frame's listeners hear it, so the page read a push asks for while the panel is open is sent by itself, never joined to a read still out that the server answered before the row (R3206000's sharing), which moves F21 (F34, new, below). `3f876f6b85` (#6455) reads a lobby's blocks in one query (`blocks_between_many`) for its `load` and its `invite`, with the same pairs and outcomes; `c491df77cc` (#6257, R6244000) has `begin_game`'s co-op refusal own what it reads for its task; `1afa8d4f1d` (#6306) folds a replay and a daily game through `stored_fold_args`; `ca01e48ee1` (#6229) pages the recent-games list by cursor, the replay read's `mark_subject` as it was (F9 to F11); `1b741d902b` (#6356, R6023000) adds `LiveSockets::open_counts`, a read; `148df33a3f` (#6121) adds `socialSocketLive`; `b1917c6583` (#6555, R6516000) and `d13d9d786d` (#5891) change the bell's, the Daily screen's and the friends list's clocks and the Daily title's hook. None touches `notify`, `mark_subject`, `mark_read` or `openFeed`, so no other row moves.

## ROW EDITS

1. What moves it. Old (verbatim): `a push to the account's sockets; a reload;` → new: `a push to the account's sockets (since #6158 each `notification` or `notificationGone` frame moves the tab's write count first, so the read it asks for is its own, R6015000); a reload;`

2. Files. Old (verbatim): `` `NotificationToast.tsx`, `RecentSection.tsx` and `apps/web/src/together/socialPoll.ts` (`onNotificationPush`); `` → new: `` `NotificationToast.tsx`, `RecentSection.tsx` and `apps/web/src/together/socialPoll.ts` (`onNotificationPush`, and since #6158 `onPush`'s `noteWrite`, R6015000); ``

3. The rows line. Old: `an answer given in the tab that shows its toast (R5659000). Its rows are F1 to F33 (F for feed),` → new: `an answer given in the tab that shows its toast (R5659000). Its rows are F1 to F34 (F for feed),`

4. New row, after F33:

   `| F34 | a row pushed while the panel's last page read is still out | Was reachable: the panel open, a first push's page read out, then a second row pushed before its answer | The page read again after the row, so it is shown and marked up to it (R4039001), and the older read's answer, when it comes, changes nothing | **#6158: was a mismatch, fixed** (R6015000): the second push's read joined the one still out (R3206000 shares a `GET` with the same path and token), answered before the second row, so the panel never showed it and its mark stopped below it, the row left unread with the panel open until the next push or opening. A `notification` frame now moves the write count first, so the read is its own, and `openFeed`'s generation drops the older answer. `apps/web/src/inbox/RecentSection.test.tsx` › "R6015000 a row pushed while the panel's last page read is still out reads the page again by itself and marks up to that row" (new; failed with `onPush`'s `noteWrite` taken out: "the second push's read is its own, never the held one: expected [ <li …(4)>…(2)</li> ] to have a length of 3 but got 1") |`

   The test is the branch's own (an earlier run's work, in `describe("notification read mark states 6533", …)`): the real `socialPoll.ts`, `feed.ts` and `RecentSection` under the bell, a fake social socket and the fake server's `fetch`, with only the first push's read held.

## MISMATCH

None open (F34's was fixed by #6158 itself).

## CITATION SCAN

Every Rust test cited in F1 to F33 was checked for its `fn` in the named file (`…` resolved to the last file named) and its modules: all present. Every vitest title cited (F18 to F21, F23, F24) is in its file; F33 cites files only, each of which holds its R5659000 tests (`InboxBell.test.tsx` 4 matches, `DailyRoute.test.tsx` 4, `TogetherRoute.test.tsx` 5, `FriendsButton.test.tsx` 4).

## TESTS RUN

- `pnpm exec vitest run --project web apps/web/src/inbox/RecentSection.test.tsx` (the WASM package built by `sh scripts/build-wasm.sh`, exit 0): `Test Files  1 passed (1)`, `Tests  10 passed (10)`.
- The same file copied with `vi.mock("../net/readCache.ts", …)` making `noteWrite` a no-op (R6015000 taken out), `-t "states 6533"`, then the copy deleted: `× R6015000 a row pushed while the panel's last page read is still out …`, `AssertionError: the second push's read is its own, never the held one: expected [ <li …(4)>…(2)</li> ] to have a length of 3 but got 1`, `Tests  1 failed | 9 skipped (10)`. So the test reaches F34 and fails without #6158's fix.
