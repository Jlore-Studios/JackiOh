# State 6 (`Game.tsx`'s layers), re-check for #6533

NEW CHECKED-AT:
**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `a24e8687a3` (#6130) brings `Game.tsx`, the runner and the drag layer under the React hooks rules: the runner is built in a `useMemo` (on Reduce motion and `silent`) and handed the render's resolvers and `onSettled` through its new `configure` in a layout effect, a rebuilt runner's catch-up to the newest view moves from its layout effect into render (G16), the opening deal is planned as the board mounts rather than in the view effect (G19), `latest` and the drag layer's `latest` are synced in layout effects, and the landed card is read from `dropped` only while the view it was dropped on is shown (the same as clearing it on a newer view); the same commit (R5718000) has `highlightFor` and `pendingHighlight` read a `mode` option's `at` place (a lane pick by its lane, `pendingLanes`, a tile by `optionTestid`), which `Prompt.tsx` answers on the board, not the selection. `adce971d7b` (#6133) has the drag layer hit-test once per pointer event (`stackUnder`), the same drop spots. None touches the selection, the drag's press, flight or release, or the prompt's fade, so no row moves.

(The existing text then continues: "Checked before at `cfc78bd12f`, plus #5962's pull request. Since `fd8d5efe15` …".)

ROW EDITS:
None required: every row's sequence and behaviour holds, and its cited test is unchanged (G16's "a runner rebuilt for Reduce motion mid-burst replays nothing when motion comes back" and G19's "#3347 the opening deal" still exist and cover the two moved code paths; `a24e8687a3` did not edit `Game.test.tsx`, `drag-layer.test.tsx` or `drag-trade.test.tsx`, so they held the new code unchanged; I did not run them here).

Optional, for accuracy of Files after `a24e8687a3`:
- old: `` `apps/web/src/game/drag/DragLayer.tsx` (`press`, `flight`, `landed`, `returning`) ``
- new: `` `apps/web/src/game/drag/DragLayer.tsx` (`press`, `flight`, `landed`, read from `dropped` while its view is shown, `returning`) ``
- and in What moves it, after "a setting changed": "; since #6130 the runner is rebuilt for Reduce motion or a board turning `silent`, and catches the board up to the newest view in the render that meets it" (only if the splice wants the rebuild named; G16's row already says what it shows).

CITATION SCAN:
All 50-odd vitest titles in G1 to G28 exist in their files: `apps/web/src/game/Game.test.tsx` (incl. the "R4781000 a target prompt is answered by a click on the board" block's eight and the "layer states 3899" block), `apps/web/src/test/ux/drag-layer.test.tsx` (G6 to G8, G10, G11, G15, G24, G25's mid-drag test), `apps/web/src/test/ux/drag-trade.test.tsx` (G8b, G28, and G27's six "R5705000 …" tests: exactly six), `apps/web/src/test/ux/drag-continue.test.tsx` (G9: an `it.each` template, "a build lifted again and %s after the turn ended stays dropped", over "released" and "Escape", so both cited titles exist), `turn-start-bleed.test.tsx` (G14, incl. "#37 promptOver"), `settings.test.tsx`, `Game.hiddenDrain.test.tsx`, `SetPieceBoard.test.tsx`, `Game.opening.test.tsx`, `emotes.test.tsx`, `Prompt.test.tsx`. None missing or renamed. The Files identifiers (`interaction`, `selectionKey`, `lastSent`, `promptOver`, `boardKeyOf`, `onClickTarget`, `highlightFor`, `tradeDropFor`, `press`, `flight`, `liftedOn`, `landed`, `returning`) all still exist.

TESTS RUN:
None (no row moved and no test added; `apps/web/src/wasm/pkg` was not built in this worktree).
