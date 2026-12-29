// Tonight's bartender, mounted once above every phase (`BattlegroundsScreen`): who they are, and their part of what the
// mode says, on the floor its cards speak on.

import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useState } from "react";

import type { BgView } from "@jackioh/run";

import type { VoiceFloor } from "../../audio/voiceFloor.ts";
import { onShopEvent } from "../shop/events.ts";
import { loadBook } from "./book.ts";
import { createKeeper, type Keeper } from "./keeper.ts";
import { bartenderQuiet } from "./quiet.ts";
import { bartenderOf, type BartenderId } from "./who.ts";

export type Bartending = { who: BartenderId; keeper: Keeper };

/** Who stands behind the bar, for whichever screen draws them; null while the heroes are picked. */
export const BartenderContext = createContext<Bartending | null>(null);
export const useBartending = (): Bartending | null => useContext(BartenderContext);

/** `watching`: the viewer is out and sees another player's side, where no bartender is drawn (R9939000). */
export function useBartender(view: BgView, floor: VoiceFloor, watching: boolean, seed?: number): Bartending | null {
  const who = bartenderOf(view);
  const [keeper] = useState(() => createKeeper(floor, seed ?? crypto.getRandomValues(new Uint32Array(1))[0] ?? 0));

  useEffect(() => {
    if (who === null) return undefined;
    let wanted = true;
    void loadBook(who).then(
      (book) => {
        if (wanted) keeper.begin(book);
      },
      // Without their lines they keep the bar in silence.
      () => {},
    );
    return () => {
      wanted = false;
    };
  }, [who, keeper]);

  useLayoutEffect(() => onShopEvent(keeper.hear), [keeper]);
  useLayoutEffect(() => {
    keeper.see(view, watching);
  }, [view, watching, keeper]);
  useEffect(
    () =>
      bartenderQuiet.subscribe(() => {
        if (bartenderQuiet.read()) keeper.hush();
      }),
    [keeper],
  );
  useEffect(() => keeper.hush, [keeper]);

  return useMemo(() => (who === null ? null : { who, keeper }), [who, keeper]);
}
