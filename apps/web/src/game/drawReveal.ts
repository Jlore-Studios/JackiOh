// R10185000: which of a batch's draws the viewer is shown large on their way to the hand, and how long the
// reveal takes. Pure, and read from the seat's own redacted events and newest view (CLAUDE.md rule 7, R202),
// so it decides nothing about the game: it only picks which `drawn` entries DrawReveal.tsx draws.

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { normalizeSpeed, type FxIntensity } from "../fx/settings.ts";
import type { AnimationEntry } from "./animations.ts";
import { cardMotionLevel } from "./cardMotion.ts";
import { DRAW_REVEAL_HOLD_MS, DRAW_REVEAL_HOME_MS, DRAW_REVEAL_OUT_MS } from "./config.ts";
import { sideOf } from "./contract.ts";

/** Whether draws are shown large at all: only at card motion `full`, so reduced motion and effects off (Low graphics) keep today's draw. */
export function revealsDraws(reduced: boolean, intensity: FxIntensity | undefined): boolean {
  return cardMotionLevel(reduced, intensity ?? "normal") === "full";
}

/**
 * The entries with each viewer's own draw marked (`AnimationEntry.drawReveal`): a `drawn` card the newest view
 * holds in your hand and no later `burned` or `cardPlayed` of the batch names (a card burned by a full hand, or
 * cast as it was drawn, plays its own). The opponent's draws are never marked. A batch planned against a mulligan
 * view marks only draws after its `turnStarted`: the mulligan's replacements also emit `drawn`, and keep their own.
 */
export function drawRevealEntries(
  entries: readonly AnimationEntry[],
  events: readonly GameEvent[],
  planned: PlayerView,
  newest: PlayerView,
): AnimationEntry[] {
  const hand = newest.you.hand;
  if (!Array.isArray(hand) || newest.viewer !== planned.viewer) return [...entries];
  const held = new Set(hand.map((card) => card.instanceId));
  const from = planned.phase === "mulligan" ? events.findIndex((event) => event.type === "turnStarted") : 0;
  if (from < 0) return [...entries];
  const shown = new Set<GameEvent>();
  // Walked backwards, so what a later event takes out of the hand is known at the draw. A card set face down
  // takes a fresh id, its `cardPlayed` naming the hand's as `formerId` (R227).
  const gone = new Set<string>();
  for (let i = events.length - 1; i >= from; i -= 1) {
    const event = events[i];
    if (event === undefined) continue;
    if (event.type === "burned") gone.add(event.instanceId);
    if (event.type === "cardPlayed") {
      gone.add(event.instanceId);
      if (event.formerId !== undefined) gone.add(event.formerId);
    }
    if (event.type !== "drawn" || sideOf(planned, event.player) !== "you") continue;
    if (held.has(event.instanceId) && !gone.has(event.instanceId)) shown.add(event);
  }
  if (shown.size === 0) return [...entries];
  return entries.map((entry) => {
    // Jlore Jlards' end-of-turn draw flies to the hand as chips (jlards/HandDeal.tsx), all of it in about a second.
    if (entry.deal !== undefined) return entry;
    const ids = entry.events.flatMap((event) => (event.type === "drawn" && shown.has(event) ? [event.instanceId] : []));
    return ids.length === 0 || entry.durationMs <= 0 ? entry : { ...entry, drawReveal: ids };
  });
}

/** The reveal's legs at the effects speed (R201): out of the deck, held, and home into the hand. */
export type DrawRevealTimes = { outMs: number; holdMs: number; homeMs: number };

export function drawRevealTimes(speed: number): DrawRevealTimes {
  const s = normalizeSpeed(speed);
  return {
    outMs: Math.round(DRAW_REVEAL_OUT_MS / s),
    holdMs: Math.round(DRAW_REVEAL_HOLD_MS / s),
    homeMs: Math.round(DRAW_REVEAL_HOME_MS / s),
  };
}

/** The first place no card in flight holds, so a card's place never moves while it flies. */
export function freePlace(taken: readonly number[]): number {
  let place = 0;
  while (taken.includes(place)) place += 1;
  return place;
}
