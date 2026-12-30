// What happened in the shop, read from the two views around it, so it is the same whoever holds the lobby and whatever
// made it happen. One place to listen: `onShopEvent` is for whoever sounds, speaks or counts on it (#9967, #9953, #9954),
// and `motion.tsx` plays the same list on the table.

import type { BgCardView, BgView } from "@jackioh/run";

import { bgEntry } from "../content.ts";
import { fusedInto } from "../moves.ts";

export type ShopEvent =
  /** A round's shop is laid out: the first view of it. */
  | { type: "open"; round: number }
  | { type: "buy"; card: BgCardView }
  /** To a lane, onto a Unit, or cast; `uid` is where it stands now, absent for one that is used up. */
  | { type: "play"; card: BgCardView; uid?: number }
  | { type: "sell"; card: BgCardView; gold: number }
  /** A Unit of the shop, eaten by the one on the table that is now `by` (R9965003). */
  | { type: "eat"; card: BgCardView; by?: number }
  | { type: "refresh" }
  | { type: "freeze"; on: boolean }
  | { type: "tierUp"; tier: number }
  /** R9260002: copies became this Radiant card. */
  | { type: "triple"; card: BgCardView };

type Shop = BgView["own"]["shop"];

export const offeredIn = ({ units, spell, backrow }: Shop): BgCardView[] => [...units, spell, backrow].filter((card) => card !== null);
const fieldOf = ({ own }: BgView): BgCardView[] => [...own.board, ...own.backrow].filter((card) => card !== null);
const uids = (cards: readonly BgCardView[]): Set<number> => new Set(cards.map((card) => card.uid));

function lastTier(view: BgView): number {
  return view.seats[view.seat]?.tier ?? 1;
}

/** What `next` shows that `before` did not, in the order it is told: `before` is null for a table just opened. */
export function shopEvents(before: BgView | null, next: BgView): ShopEvent[] {
  if (next.phase !== "shop") return [];
  if (before === null || before.phase !== "shop" || before.round !== next.round) return [{ type: "open", round: next.round }];
  const events: ShopEvent[] = [];
  const [was, now] = [offeredIn(before.own.shop), offeredIn(next.own.shop)];
  const [shown, held, fielded] = [uids(now), uids(next.own.hand), uids(fieldOf(next))];
  const made = fusedInto(before, next);
  const fresh = now.filter((card) => !uids(was).has(card.uid));
  const gone = was.filter((card) => !shown.has(card.uid));
  const kept = gone.filter((card) => held.has(card.uid) || fielded.has(card.uid));
  // Dealt anew: cards it did not hold, and of the old none but those an effect keeps.
  const refreshed = fresh.length > 0 && now.every((card) => fresh.includes(card) || card.kept === true);
  // A third copy never reaches the hand: it leaves the shop as the Radiant one comes.
  const fused = new Set(made.map((card) => card.id));
  const third = kept.length > 0 || refreshed ? undefined : gone.find((card) => fused.has(card.id));
  for (const card of third === undefined ? kept : [third]) events.push({ type: "buy", card });

  const isLeft = (card: BgCardView): boolean => !held.has(card.uid) && !(made.length > 0 && fused.has(card.id));
  const joined = worn(before, next);
  for (const card of before.own.hand) {
    if (fielded.has(card.uid)) events.push({ type: "play", card, uid: card.uid });
    else if (isLeft(card) && (joined || (card.id !== undefined && bgEntry(card.id)?.kind === "spell"))) events.push({ type: "play", card });
  }
  // A play or a hero power may take a card off the table too, and pays nothing for it.
  if (before.own.powerUses === next.own.powerUses && !events.some(({ type }) => type === "play")) {
    const paid = next.own.gold - before.own.gold;
    for (const card of [...before.own.hand, ...fieldOf(before)]) {
      if (card.sells === true && paid >= card.gold && !fielded.has(card.uid) && isLeft(card)) events.push({ type: "sell", card, gold: card.gold });
    }
  }
  const found = uids(next.own.finds.flatMap(({ options }) => options));
  const eaten = refreshed ? [] : gone.filter((card) => !kept.includes(card) && card !== third && !found.has(card.uid) && before.own.shop.units.includes(card));
  for (const card of eaten) {
    const by = grownMost(before, next);
    events.push(by === undefined ? { type: "eat", card } : { type: "eat", card, by });
  }
  if (refreshed) events.push({ type: "refresh" });
  if (before.own.shop.frozen !== next.own.shop.frozen) events.push({ type: "freeze", on: next.own.shop.frozen });
  if (lastTier(next) > lastTier(before)) events.push({ type: "tierUp", tier: lastTier(next) });
  for (const card of made) events.push({ type: "triple", card });
  return events;
}

/** Whether a Unit wears one card more: what was played onto it left the hand and was not sold. */
function worn(before: BgView, next: BgView): boolean {
  const count = (view: BgView): number => fieldOf(view).reduce((sum, card) => sum + (card.worn?.length ?? 0) + (card.eaten === undefined ? 0 : 1), 0);
  return count(next) > count(before);
}

/** The Unit on the table whose Attack and Health went up most: the one that ate. */
function grownMost(before: BgView, next: BgView): number | undefined {
  const size = ({ attack, health }: BgCardView): number => attack + health;
  const was = new Map(fieldOf(before).map((card) => [card.uid, size(card)]));
  const grown = fieldOf(next).map((card) => ({ uid: card.uid, by: size(card) - (was.get(card.uid) ?? size(card)) }));
  return grown.filter(({ by }) => by > 0).sort((a, b) => b.by - a.by)[0]?.uid;
}

type Listener = (event: ShopEvent, view: BgView) => void;
const listeners = new Set<Listener>();

/** Hears each event once, whether or not the page moves. Returns the way to stop. */
export function onShopEvent(listener: Listener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function tellShopEvents(events: readonly ShopEvent[], view: BgView): void {
  for (const event of events) for (const listener of [...listeners]) listener(event, view);
}
