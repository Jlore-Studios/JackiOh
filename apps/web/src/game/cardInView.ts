// Where a view shows a card face up. Apart from faces.ts, which draws faces and so needs the engine's module: the
// animation table reads this one, and it loads before that module does (#778).

import type { CardView, PlayerView } from "@jackioh/shared";
import { backrowShown, unitsShown } from "./twoMan.ts";

/** The id and definition a card the viewer may not read carries (R97). */
export const HIDDEN_CARD = "hidden";

/**
 * The `CardView` for an instance anywhere the view shows cards face up. Null when the view shows it
 * nowhere, which is also what a hidden card gives.
 */
export function cardInView(view: PlayerView, instanceId: string): CardView | null {
  if (instanceId === HIDDEN_CARD) return null;
  for (const seat of [view.you, view.opponent]) {
    for (const unit of unitsShown(seat)) {
      if (unit !== null && unit.instanceId === instanceId) return unit;
    }
    for (const entry of backrowShown(seat)) {
      if (entry !== null && !entry.faceDown && entry.instanceId === instanceId) return entry;
    }
    for (const card of [...seat.graveyard, ...seat.exile, ...(seat.resolving ?? [])]) {
      if (card.instanceId === instanceId) return card;
    }
    if (Array.isArray(seat.hand)) {
      for (const card of seat.hand) {
        if (card.instanceId === instanceId) return card;
      }
    }
    // R7599000: a card seen in a hand that is a count.
    for (const shown of seat.revealedHand ?? []) {
      if (shown.card.instanceId === instanceId) return shown.card;
    }
  }
  return null;
}
