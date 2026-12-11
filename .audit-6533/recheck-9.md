# State 9 (The practice game kept for a resume): re-check

## NEW CHECKED-AT

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `dda30c6c58` (#6228, #6217) has the setup boot one host at its mount, while the player picks, which the game it starts takes (or one booted then) and leaving the setup disposes; only a setup shown at mount boots it, so a reload's resume (K2) boots none and the banner's Resume (K4) folds on the prebooted host as on a fresh one. `fd4d1ec58c` (#6201, #6060) has the setup preview decks from the page's own catalog instead of a host of its own; `d13d9d786d` (#5891) moves `practice.tsx`'s ref writes into layout effects and reads the failed resume's `resumeFrom` in its effect, not its render (K7, K8 and K21 as they were); `a2496319e3` (#6548, R6369000) passes the game's format into `replay_input`, which a practice game deals as none and `resume` does not use (it folds through `fold`), and `6ced5a2001` (#5814) shortens `host.rs`'s comments. None touches R or W, so no row moves; What moves it's line numbers, which these and #4651 shifted, are corrected (below).

## ROW EDITS

What moves it, and K20 and K21, cite line numbers that no longer point at the write they name (`controller.ts`'s since #4651, before `cfc78bd12f`; `practice.tsx`'s since #6201, #5891 and #6228). Checked on this branch with `grep -n 'writePracticeResume\|clearPracticeResume'`:

1. What moves it. Old (verbatim): `(R written without `saved`, `controller.ts:307`; W after every answer);` → new: `(R written without `saved`, `controller.ts:314`; W after every answer);`
2. Old: `the game's end (R cleared, `controller.ts:222`, and W, `host.rs`'s `save`); a resume that fails (R cleared,` + newline + ``controller.ts:313`); Save and leave, or Back while a resume folds (R written `saved`, `practice.tsx:734`,`` + newline + ``:759`);`` → new: the same with `controller.ts:228`, `controller.ts:320`, `practice.tsx:753` and `:778` (in order: 222→228, 313→320, 734→753, 759→778). Line 753 is `onSaveAndLeave`'s `writePracticeResume(left, { saved: true })`, 778 is `onBackFromLoading`'s `writePracticeResume(game, { saved: true })`; 228 is the game's end's `clearPracticeResume()`, 314 the start's `writePracticeResume(config)`, 320 the failed resume's `clearPracticeResume()`.
3. Row K20, Reachable column. Old: `clears Y's R (`controller.ts:313`)` → new: `clears Y's R (`controller.ts:320`)`.
4. Row K21, Expected column. Old: `the page clears R anyway (`controller.ts:313`)` → new: `the page clears R anyway (`controller.ts:320`)`.

No row's combination, reachability or Does column moves; no new test is needed.

## MISMATCH

None new (K9b stays as it was named: `resume` still compares seed, seat, difficulty and sandbox, never the deck).

## CITATION SCAN

Every test cited in K1 to K21 checked. Rust: `crates/shared/tests/practice.rs::r668_a_resume_of_no_save_another_game_or_another_catalog_fails` exists. Vitest: every quoted title exists in its file; the bare `› "…"` titles of K2 to K5, K6 to K8, K14, K17 and K21 are all in `apps/web/src/routes/practice.test.tsx` (one match each), the `driver.test.ts`, `resume.test.ts`, `saveStore.test.ts`, `controller.test.ts` and `driver-assault.test.ts` titles in theirs. Note for the doc's convention: a bare `›` here means K1's file, `practice.test.tsx`, not the last file named in the row above (K2 ends on `driver.test.ts`, K7 on `saveStore.test.ts`); no title is missing either way, so no edit is needed.

## TESTS RUN

See the end of this file (filled in once the WASM package is built).
