// The shop's plain sounds (R9967004): the game's own where one fits, and a coin for gold.

import type { SfxId, SfxParams } from "../../audio/types.ts";
import { bgEntry } from "../content.ts";
import { SHOP_MOTION_MS } from "../config.ts";
import type { ShopEvent } from "../shop/events.ts";

export type ShopSound = { id: SfxId; params?: SfxParams; delayMs?: number };

export function soundsFor(event: ShopEvent): readonly ShopSound[] {
  switch (event.type) {
    case "open":
      return [];
    case "buy":
      return [{ id: "coin" }, { id: "returnToHand", delayMs: 60 }];
    case "sell":
      return [{ id: "poof" }, { id: "coin", params: { mine: true }, delayMs: 60 }];
    case "play": {
      const kind = event.card.id === undefined ? undefined : bgEntry(event.card.id)?.kind;
      if (kind === "spell") return [{ id: "play" }, { id: "spell", delayMs: 60 }];
      if (kind === "unit") return [{ id: "summon", params: { amount: event.card.attack + event.card.health } }];
      // Whatever is set in the backrow sounds alike (R203).
      return [{ id: "trapSet" }];
    }
    case "eat":
      return [{ id: "poof", delayMs: SHOP_MOTION_MS.carry }];
    case "refresh":
      return [{ id: "riffle" }];
    case "freeze":
      return event.on ? [{ id: "elementBolt", params: { element: "frost" } }] : [{ id: "elementTail", params: { element: "frost" } }];
    case "tierUp":
      return [{ id: "upgrade" }, { id: "unlock", delayMs: 120 }];
    case "triple":
      return [{ id: "fuse" }, { id: "radiant", delayMs: 320 }];
  }
}
