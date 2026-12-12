// R1341: both seats' hands for a practice game, from its seed by the engine's `deal_emote_hand` over
// WASM. Apart from `./hand.ts` because it needs the WebAssembly module loaded, which the board does not.

import type { EmoteId } from "@jackioh/shared";
import { dealEmoteHand } from "@jackioh/engine";

export function dealEmoteHands(seed: string): { p1: readonly EmoteId[]; p2: readonly EmoteId[] } {
  return { p1: dealEmoteHand(seed, "p1"), p2: dealEmoteHand(seed, "p2") };
}
