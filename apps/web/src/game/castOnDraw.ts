// R502: #21 Hinder and #27 Blood Ridden Glowy Jelly Bean show why `cardPlayed` after its own
// `drawn` identifies Cast on draw (SPEC §2.4, R58).
// Its announcement (B5 E1) and prompts can fall between those events.
// R97: the sentinel matches either id; R227: a face-down cast carries its drawn id as `formerId`.
//
// Lives in `game/` (not `fx/`) so the animation queue can read it without importing the effects
// layer (`fx/castOnDraw.ts` re-exports it): R10183000's charge must not treat a cast on draw as a
// play from the hand.

import type { GameEvent } from "@jackioh/shared";

import { sameCard } from "./animations.ts";

/** Whether `events[at]` is a `cardPlayed` whose card was cast as it was drawn. */
export function castOnDrawAt(events: readonly GameEvent[], at: number): boolean {
  const played = events[at];
  if (played === undefined || played.type !== "cardPlayed") return false;
  const ids = [played.instanceId, ...(played.formerId === undefined ? [] : [played.formerId])];
  const same = (id: string): boolean => ids.some((own) => sameCard(own, id));
  for (let i = at - 1; i >= 0; i -= 1) {
    const before = events[i];
    if (before === undefined) return false;
    if (before.type === "cardAnnounced" && before.player === played.player && same(before.instanceId)) continue;
    if ((before.type === "promptOpened" || before.type === "promptAnswered") && before.player === played.player) continue;
    return before.type === "drawn" && before.player === played.player && same(before.instanceId);
  }
  return false;
}
