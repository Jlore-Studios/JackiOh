// What happened in the viewer's shop, read off two of their views: a view follows every action a host accepts. It
// reads the viewer's own seat alone (§18.10). #9950's screen may come to tell the same; until then this is where sounds
// hear of it.

import type { BgCardView, BgView } from "@jackioh/run";

import { bgEntry } from "../content.ts";
import { fusedInto } from "../moves.ts";

export type ShopEvent =
  | { type: "buy"; card: BgCardView }
  | { type: "sell"; card: BgCardView }
  /** Out of the hand: a Unit onto its lane or one it joins, a backrow card set, a tavern spell cast. */
  | { type: "play"; card: BgCardView }
  | { type: "refresh" }
  | { type: "freeze"; on: boolean }
  | { type: "tierUp"; tier: number }
  | { type: "triple"; card: BgCardView };

type Own = BgView["own"];

const present = (row: readonly (BgCardView | null)[]): BgCardView[] => row.filter((card) => card !== null);
const offered = ({ shop }: Own): BgCardView[] => present([...shop.units, shop.spell, shop.backrow]);
const fielded = (own: Own): BgCardView[] => present([...own.board, ...own.backrow]);
const uids = (cards: readonly BgCardView[]): Set<number> => new Set(cards.map((card) => card.uid));
/** Cards joined to Units (R9252000). */
const wornBy = ({ board }: Own): number => present(board).reduce((sum, unit) => sum + (unit.worn?.length ?? 0), 0);
const tierOf = (view: BgView): number => view.seats[view.seat]?.tier ?? 0;

/** The shop was dealt anew: cards it did not hold, and none of the old but those an effect keeps. */
function wasRefreshed(before: Own, next: Own): boolean {
  const old = uids(offered(before));
  const now = offered(next);
  return now.some((card) => !old.has(card.uid)) && !now.some((card) => old.has(card.uid) && card.kept !== true);
}

export function shopEvents(before: BgView, next: BgView): ShopEvent[] {
  if (before === next || before.phase !== "shop" || next.phase !== "shop" || before.round !== next.round || before.seat !== next.seat) {
    return [];
  }
  const [had, has] = [before.own, next.own];
  const inHand = uids(has.hand);
  const onField = uids(fielded(has));
  const mine = (uid: number): boolean => inHand.has(uid) || onField.has(uid);
  const fused = fusedInto(before, next);
  const intoSet = (card: BgCardView): boolean => !mine(card.uid) && fused.some((made) => made.id === card.id);
  const events: ShopEvent[] = [];

  const refreshed = wasRefreshed(had, has);
  for (const card of offered(had)) if (mine(card.uid) || (!refreshed && card.completes === true && intoSet(card))) events.push({ type: "buy", card });

  for (const card of had.hand) {
    if (inHand.has(card.uid) || intoSet(card)) continue;
    const cast = card.id !== undefined && bgEntry(card.id)?.kind === "spell";
    if (onField.has(card.uid) || cast || wornBy(has) > wornBy(had)) events.push({ type: "play", card });
  }

  if (refreshed) events.push({ type: "refresh" });
  else if (had.shop.frozen !== has.shop.frozen) events.push({ type: "freeze", on: has.shop.frozen });
  if (tierOf(next) > tierOf(before)) events.push({ type: "tierUp", tier: tierOf(next) });

  // A card that left for no other reason was sold: a play or a hero power may take one off the board too.
  if (events.length === 0 && has.powerUses === had.powerUses) {
    const sold = [...had.hand, ...fielded(had)].find((card) => !mine(card.uid) && !intoSet(card));
    if (sold !== undefined) events.push({ type: "sell", card: sold });
  }
  for (const card of fused) events.push({ type: "triple", card });
  return events;
}
