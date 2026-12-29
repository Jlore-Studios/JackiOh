// A player for tests: plays a local game to its end, one action at a time as a person would, with a moment between.

import type { BgAction, BgCardView, BgView } from "@jackioh/run";

import { bgEntry } from "../content.ts";
import type { BgStore } from "../store.ts";

/** More actions than any shop needs: a guard against a game that never lets go. */
const ACTIONS_A_SHOP = 40;

function wanted(view: BgView, roll: () => number): BgAction[] {
  const { own } = view;
  const wants: BgAction[] = [];
  if (own.offer !== null) return own.offer.options.map((id) => ({ type: "pickAugment", id }));
  const [find] = own.finds;
  if (find !== undefined) return find.options.map(({ uid }) => ({ type: "pickFind", uid }));
  const lane = own.board.indexOf(null) + 1;
  const slot = own.backrow.slice(0, own.slots).indexOf(null) + 1;
  for (const card of own.hand) {
    const kind = card.id === undefined ? "backrow" : bgEntry(card.id)?.kind;
    const target = card.targets?.[0];
    const aimed = target === undefined ? {} : { target };
    if (kind === "spell") wants.push({ type: "play", uid: card.uid, ...aimed });
    else if (kind === "unit" ? lane > 0 : slot > 0) wants.push({ type: "play", uid: card.uid, lane: kind === "unit" ? lane : slot, ...aimed });
  }
  if (own.shop.tierUpPrice !== undefined && own.gold >= own.shop.tierUpPrice && roll() < 0.6) wants.push({ type: "tierUp", tier: (view.seats[view.seat]?.tier ?? 1) + 1 });
  const stats = (card: BgCardView): number => card.attack + card.health;
  const board = own.board.filter((card) => card !== null).sort((a, b) => stats(a) - stats(b));
  const [weakest] = board;
  const offers = [...own.shop.units].filter((card) => card.gold <= own.gold).sort((a, b) => stats(b) - stats(a));
  const best = offers.find((card) => card.completes === true) ?? offers[0];
  if (best !== undefined && weakest !== undefined && lane === 0 && stats(best) > stats(weakest)) wants.push({ type: "sell", uid: weakest.uid });
  if (best !== undefined && (lane > 0 || best.completes === true)) wants.push({ type: "buy", uid: best.uid });
  for (const card of [own.shop.spell, own.shop.backrow]) if (card !== null && card.gold <= own.gold && roll() < 0.5) wants.push({ type: "buy", uid: card.uid });
  if (own.gold >= own.shop.refreshPrice && roll() < 0.8) wants.push({ type: "refresh", round: view.round });
  if (own.gold > 0 && roll() < 0.2 && !own.shop.frozen) wants.push({ type: "freeze", on: true });
  return wants;
}

/** Plays `store`'s game out: `pause` lets time pass after every action, and `fight` after each combat begins. */
export async function playOut(store: BgStore, roll: () => number, pause: () => Promise<void>, fight: () => Promise<void>): Promise<BgView> {
  const seen = (): BgView => store.table().view;
  const out = (): boolean => seen().phase === "over" || (seen().seats[seen().seat]?.place ?? null) !== null;
  while (!out()) {
    const at = seen();
    if (at.phase === "hero") {
      store.act({ type: "pickHero", id: at.own.heroOffer[0] ?? "" });
      await pause();
    } else if (at.phase === "combat") {
      await fight();
      store.next();
    } else {
      for (let taken = 0; taken < ACTIONS_A_SHOP && seen().phase === "shop" && seen().round === at.round; taken += 1) {
        const before = seen();
        // A refused one changes nothing, so the next best is asked for.
        const done = wanted(before, roll).some((action) => {
          store.act(action);
          return seen() !== before && store.table().refusal === null;
        });
        if (!done) break;
        await pause();
      }
      if (seen().phase === "shop" && seen().round === at.round && !out()) store.act({ type: "ready", round: at.round, phase: "shop" });
    }
  }
  await pause();
  return seen();
}
