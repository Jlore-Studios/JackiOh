# State 15. The undo hold

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `d13d9d786d` (#5891) has `useUndoHold` set `timerRef` in a layout effect rather than while it renders (the same timers, both callers passing one that does not change), and `a24e8687a3` (#6130) moves `DeckWorkshop.tsx`'s focus request, its New-deck query and its history keys onto `useEffectEvent`, none of them the hold; neither moves a row.

## ROW EDITS:

None. Files, Fields and What moves it still read: `useUndoHold`'s `release`, `send`, `hold`, `undo` and `sendNow`, and its `current`, `held`, `handle`, `repeat` and `timerRef`, all exist in `apps/web/src/undo/hold.ts`; both callers (`DeckWorkshop.tsx` line 446, `useFriendActions.ts` line 48) still take `held`, `hold`, `undo` and `sendNow` from it.

## CITATION SCAN:

All 13 cited titles exist verbatim in `apps/web/src/undo/hold.test.tsx`; none missing.

## TESTS RUN:

See the end of this file.
