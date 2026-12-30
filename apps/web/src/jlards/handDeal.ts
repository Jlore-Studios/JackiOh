// The draw that ends a turn of Jlore Jlards, read off the seat's own events as one run: the hand put away, the library
// come round, and each card drawn. A card cast as it is drawn that gives mana or Valor is a chip flying to its counter,
// and one that stays is a chip to the hand, so the whole draw is one short entry of the board's queue in place of a
// spell cast each (`HandDeal.tsx` draws it). A Resource or Valor card drawn in the middle of a turn is a run of one.
// Pure, and it decides nothing about the game (CLAUDE.md rule 7).

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";

import { sideOf, sideView, type Side } from "../game/contract.ts";
import { CHIP_BUDGET_MS, CHIP_FLIGHT_MS, CHIP_STAGGER_MS } from "./config.ts";

export type DealChip =
  | { kind: "mana" | "valor"; defId: string; radiant: boolean; amount: number }
  /** Drawn and kept; the queue names no card, since the hand shows it a moment later. */
  | { kind: "card" }
  /** The graveyard shuffled into a new library. */
  | { kind: "recycle"; count: number };

export type HandDeal = { side: Side; chips: readonly DealChip[] };

/** `glory`: each threshold the run reached, for the marks on the Valor track. */
export type HandDealRun = { length: number; deal: HandDeal; glory: readonly number[] };

/** What a card cast on draw may do and still be a chip: gain mana or Valor, and go. */
const CHIP_EVENTS: ReadonlySet<GameEvent["type"]> = new Set([
  "cardAnnounced",
  "cardPlayed",
  "hookResolving",
  "manaChanged",
  "valorChanged",
  "gloryReached",
  "enteredGraveyard",
] satisfies GameEvent["type"][]);

function manaBefore(events: readonly GameEvent[], from: number, view: PlayerView, player: PlayerId): number {
  for (let i = from - 1; i >= 0; i -= 1) {
    const event = events[i];
    if (event?.type === "manaChanged" && event.player === player) return event.current;
  }
  return sideView(view, sideOf(view, player)).mana.current;
}

type CastChip = { length: number; chip: DealChip; glory: number[] };

/**
 * No id is compared: a card that has since come round to a hidden zone is hidden in the watcher's `drawn` and not in
 * its `cardPlayed`. The chip of the card cast as `events[at]` drew it, or null when it does anything a chip does not say.
 */
function castChipAt(events: readonly GameEvent[], at: number, view: PlayerView): CastChip | null {
  const drawn = events[at];
  if (drawn?.type !== "drawn") return null;
  const glory: number[] = [];
  let mana: number | null = null;
  let valor = 0;
  let cast: Extract<GameEvent, { type: "cardPlayed" }> | null = null;
  for (let i = at + 1; i < events.length; i += 1) {
    const event = events[i];
    if (event === undefined) return null;
    if (event.type === "cardResolved") {
      if (cast === null || event.player !== drawn.player) return null;
      const face = { defId: cast.defId, radiant: event.radiant === true };
      const length = i - at + 1;
      if (valor !== 0) return { length, glory, chip: { kind: "valor", ...face, amount: valor } };
      return mana === null ? null : { length, glory, chip: { kind: "mana", ...face, amount: mana - manaBefore(events, at, view, drawn.player) } };
    }
    if (!CHIP_EVENTS.has(event.type)) return null;
    if (event.type === "cardPlayed") {
      if (event.player !== drawn.player || event.onDraw !== true) return null;
      cast = event;
    }
    if (event.type === "manaChanged") {
      if (event.player !== drawn.player) return null;
      mana = event.current;
    }
    if (event.type === "valorChanged") {
      if (event.player !== drawn.player) return null;
      valor += event.amount;
    }
    if (event.type === "gloryReached") glory.push(event.threshold);
  }
  return null;
}

/** Whether the cast on draw at `at` (its `cardPlayed`) is a chip's, which no showcase holds up. */
export function isChipCast(events: readonly GameEvent[], at: number, view: PlayerView): boolean {
  if (view.jlards === undefined) return false;
  let from = at - 1;
  while (events[from]?.type === "cardAnnounced") from -= 1;
  return castChipAt(events, from, view) !== null;
}

/** How many of the events from `at` empty the counters ahead of an end-of-turn draw. */
function resetsAt(events: readonly GameEvent[], at: number): number {
  let i = at;
  while (events[i]?.type === "manaChanged" || events[i]?.type === "buysChanged") i += 1;
  const next = events[i];
  return next?.type === "handCleared" || next?.type === "drawn" || next?.type === "libraryRecycled" ? i - at : 0;
}

/** The run that starts at `at`, or null. Only a view of the mode has one, so no other game is read. */
export function handDealAt(events: readonly GameEvent[], at: number, view: PlayerView): HandDealRun | null {
  if (view.jlards === undefined) return null;
  const first = events[at];
  if (first === undefined) return null;
  const ended = events[at - 1]?.type === "turnEnded";
  let i = at + (ended ? resetsAt(events, at) : 0);
  const start = events[i];
  if (start?.type !== "handCleared" && start?.type !== "drawn" && start?.type !== "libraryRecycled") return null;
  const { player } = start;
  // In the middle of a turn only a card cast as it is drawn is a chip: any other draw plays as a duel's.
  const whole = ended || start.type === "handCleared";
  const chips: DealChip[] = [];
  const glory: number[] = [];
  for (; i < events.length; ) {
    const event = events[i];
    if (event === undefined || !("player" in event) || event.player !== player) break;
    if (event.type === "handCleared" && whole) {
      i += 1;
      continue;
    }
    if (event.type === "libraryRecycled") {
      if (!whole && castChipAt(events, i + 1, view) === null) break;
      chips.push({ kind: "recycle", count: event.count });
      i += 1;
      continue;
    }
    const cast = castChipAt(events, i, view);
    if (cast !== null) {
      chips.push(cast.chip);
      glory.push(...cast.glory);
      i += cast.length;
      continue;
    }
    const kept = events[i + 1];
    if (!whole || event.type !== "drawn" || kept?.type !== "addedToHand" || kept.player !== player) break;
    chips.push({ kind: "card" });
    i += 2;
  }
  return i === at || (chips.length === 0 && start.type !== "handCleared") ? null : { length: i - at, deal: { side: sideOf(view, player), chips }, glory };
}

/** The time between two chips, so that all of a draw's take `CHIP_BUDGET_MS` at most. */
export function chipStaggerMs(chips: number): number {
  return chips <= 1 ? 0 : Math.min(CHIP_STAGGER_MS, (CHIP_BUDGET_MS - CHIP_FLIGHT_MS) / (chips - 1));
}

export function handDealMs(deal: HandDeal): number {
  return Math.round(CHIP_FLIGHT_MS + chipStaggerMs(deal.chips.length) * Math.max(0, deal.chips.length - 1));
}
