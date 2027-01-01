// The Jlards entries' chunks (#10510): a duel's first paint downloads none of the shop, the purse,
// the premove strip and marks, or the deal layer. Each arrives the first time a Jlards game draws
// one, through `routeChunk` (the Friends drawer's shape, #4444), warmed when a Jlards game mounts.
// Only code is fetched, never game state (CLAUDE.md rule 7). This module never value-imports the
// entry files — only `import type`, which emits no bytes — so the duel entry keeps none of them.

import { routeChunk } from "../routes/routeChunk.tsx";
import { savingData } from "../net/saveData.ts";
import type { HandDealLayerProps } from "./HandDeal.tsx";
import type { PremoveMarksProps } from "./Premoves.tsx";
import type { PurseProps } from "./Purse.tsx";
import type { ShopProps, ShopSheetProps } from "./Shop.tsx";

/** The shop beside the board, drawn at once when its code is in, else through `lazy()`. */
export const dockedShopChunk = routeChunk<ShopProps>(() => import("./Shop.tsx").then((module) => ({ default: module.DockedShop })));

/** The shop's sheet over the board, drawn only while open, same shape. */
export const shopSheetChunk = routeChunk<ShopSheetProps>(() => import("./Shop.tsx").then((module) => ({ default: module.ShopSheet })));

/** A seat's purse in place of the duel's crystals, same shape. */
export const purseChunk = routeChunk<PurseProps>(() => import("./Purse.tsx").then((module) => ({ default: module.Purse })));

/** The queued-moves strip over the field, same shape. */
export const premoveStripChunk = routeChunk<Record<string, never>>(() => import("./Premoves.tsx").then((module) => ({ default: module.PremoveStrip })));

/** The queued moves' marks over one element, same shape. */
export const premoveMarksChunk = routeChunk<PremoveMarksProps>(() => import("./Premoves.tsx").then((module) => ({ default: module.PremoveMarks })));

/** The Jlards draws' and purchases' chips over the board, same shape. */
export const handDealChunk = routeChunk<HandDealLayerProps>(() => import("./HandDeal.tsx").then((module) => ({ default: module.HandDealLayer })));

/** The Jlards chunks once per page load, as `prefetchRoute` holds each route's. */
let prefetched = false;

/** Test seam: a new page. */
export function resetJlardsChunksPrefetchForTests(): void {
  prefetched = false;
}

/**
 * #10510: a Jlards game's mount starts the entries' chunks, so the purse and the strip usually
 * paint warm and the first shop open does too. Skipped while the browser asks to save data
 * (#4299): each chunk then loads when first drawn, the sheet's on the first press of the shop's
 * button and the premoves' on the first queuing board (or with the shop's, whose piles draw their
 * marks), while the purse, the docked shop and the deal layer are drawn from the start. A chunk
 * that fails is its draw's to report. Duels never call it.
 */
export function prefetchJlardsChunks(): void {
  if (prefetched) return;
  if (savingData()) return;
  prefetched = true;
  for (const chunk of [dockedShopChunk, shopSheetChunk, purseChunk, premoveStripChunk, premoveMarksChunk, handDealChunk]) {
    void chunk.load().catch(() => undefined);
  }
}
