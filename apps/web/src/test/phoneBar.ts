// #2645 (`usePhoneBar`, game/phoneBar.ts): jsdom has no media queries, so `window.matchMedia` is stubbed
// for the one query the hook reads; the returned function puts the original back, for an `afterEach`.

import { upTo } from "../breakpoints.ts";
import { MAP_WIDE_QUERY } from "../dungeon/config.ts";
import { PHONE_BAR_QUERY, PHONE_PORTRAIT_QUERY, TURN_PLATE_QUERY } from "../game/config.ts";
import { SHOP_DOCK_QUERY } from "../jlards/config.ts";
import { PATCH_LEGEND_PHONE_QUERY } from "../patches/constants.ts";

function stubQueries(answers: readonly string[], matches: boolean): () => void {
  const original = window.matchMedia;
  window.matchMedia = ((query: string) => {
    if (!answers.includes(query)) return original(query);
    return {
      media: query,
      matches,
      onchange: null,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      addListener: () => undefined,
      removeListener: () => undefined,
      dispatchEvent: () => false,
    } as unknown as MediaQueryList;
  }) as typeof window.matchMedia;
  return () => {
    window.matchMedia = original;
  };
}

export function stubPhoneBar(matches: boolean): () => void {
  return stubQueries([PHONE_BAR_QUERY], matches);
}

/** #2932 (`usePhonePortrait`): a real portrait phone matches `PHONE_BAR_QUERY` too, so both are answered. */
export function stubPhonePortrait(matches: boolean): () => void {
  return stubQueries([PHONE_PORTRAIT_QUERY, PHONE_BAR_QUERY], matches);
}

/** R7329001 (`useTurnPlate`): the layouts where board.css draws the turn plate. */
export function stubTurnPlate(matches: boolean): () => void {
  return stubQueries([TURN_PLATE_QUERY], matches);
}

/** #8946: the window the dungeon map draws its wide layout in. */
export function stubWideMap(matches: boolean): () => void {
  return stubQueries([MAP_WIDE_QUERY], matches);
}

/** R3012000 (`usePatchLegendCollapsed`). */
export function stubPatchLegendPhone(matches: boolean): () => void {
  return stubQueries([PATCH_LEGEND_PHONE_QUERY], matches);
}

/** Issue #3734: 1024 px wide or under, where the Collection's filters are a sheet. */
export function stubTabletNarrow(matches: boolean): () => void {
  return stubQueries([upTo("tablet")], matches);
}

/** #10376 (`useShopDocked`): the layouts where Jlore Jlards' shop stands beside the board. */
export function stubShopDocked(matches: boolean): () => void {
  return stubQueries([SHOP_DOCK_QUERY], matches);
}
