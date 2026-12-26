// What carrying a card to a place asks for, whether it was dragged there or tapped. It decides no rule: a place that
// takes no such card is asked about too, and the refusal's sentence is the answer (CLAUDE.md rule 7).

import type { BgAction, BgCardView, BgView } from "@jackioh/run";

import { bgEntry } from "./content.ts";

export type BgRow = "units" | "backrow";

/** What is carried: a card, by where it is, or the hero power on its way to a Unit. */
export type BgSource = { on: "shop" | "hand"; card: BgCardView } | { on: BgRow; card: BgCardView; lane: number } | { on: "power" };

/** Where it is let go: a zone, or anywhere else on that side of the table. */
export type BgPlace = { on: BgRow; lane: number } | { on: "tavern" | "side" };

/** What waits for a Unit to be chosen. */
export type BgAim = { on: "power" } | { on: "card"; uid: number; lane?: number };

export type BgMove = { do: "act"; action: BgAction } | { do: "aim"; aim: BgAim };

const act = (action: BgAction): BgMove => ({ do: "act", action });

/** Where the card numbered `uid` is, or null once it has gone. */
export function sourceOf(view: BgView, uid: number): BgSource | null {
  const { shop, hand, board, backrow } = view.own;
  const offered = [...shop.units, shop.spell, shop.backrow].find((card) => card?.uid === uid);
  if (offered != null) return { on: "shop", card: offered };
  const held = hand.find((card) => card.uid === uid);
  if (held !== undefined) return { on: "hand", card: held };
  for (const [on, row] of [["units", board], ["backrow", backrow]] as const) {
    const index = row.findIndex((card) => card?.uid === uid);
    const card = row[index];
    if (card != null) return { on, card, lane: index + 1 };
  }
  return null;
}

/** The Unit standing where `place` is, if it is a lane with one. */
export function unitAt(view: BgView, place: BgPlace): BgCardView | null {
  return place.on === "units" ? (view.own.board[place.lane - 1] ?? null) : null;
}

/** The hero power: aimed first when it needs a Unit and there is one. */
export function powerMove(view: BgView): BgMove {
  const { powerTargets, powerRefusal } = view.own;
  if (powerRefusal === undefined && (powerTargets?.length ?? 0) > 0) return { do: "aim", aim: { on: "power" } };
  return act({ type: "heroPower", round: view.round });
}

/** A tavern spell held in hand: cast, or aimed first. */
export function castMove(card: BgCardView): BgMove {
  if ((card.targets?.length ?? 0) > 0) return { do: "aim", aim: { on: "card", uid: card.uid } };
  return act({ type: "play", uid: card.uid });
}

/** What the Unit chosen for `aim` asks for. */
export function aimedAction(view: BgView, aim: BgAim, target: number): BgAction {
  if (aim.on === "power") return { type: "heroPower", round: view.round, target };
  return { type: "play", uid: aim.uid, ...(aim.lane === undefined ? {} : { lane: aim.lane }), target };
}

/** What letting `source` go at `place` asks for, or null when it asks for nothing. */
export function planMove(view: BgView, source: BgSource, place: BgPlace): BgMove | null {
  if (source.on === "power") {
    const target = unitAt(view, place);
    return target === null ? null : act({ type: "heroPower", round: view.round, target: target.uid });
  }
  const { uid, targets, id } = source.card;
  if (source.on === "shop") return place.on === "tavern" ? null : act({ type: "buy", uid });
  if (place.on === "tavern") return act({ type: "sell", uid });
  if (source.on !== "hand") {
    return place.on === source.on && place.lane !== source.lane ? act({ type: "move", uid, lane: place.lane }) : null;
  }
  const kind = id === undefined ? undefined : bgEntry(id)?.kind;
  if (kind === "spell") {
    const target = unitAt(view, place);
    return targets !== undefined && target !== null ? act({ type: "play", uid, target: target.uid }) : castMove(source.card);
  }
  if (place.on !== (kind === "unit" ? "units" : "backrow")) return null;
  if ((targets?.length ?? 0) > 0 && unitAt(view, place) === null) {
    return { do: "aim", aim: { on: "card", uid, lane: place.lane } };
  }
  return act({ type: "play", uid, lane: place.lane });
}

/** The free places `source` could go to, which glow. */
export function isOpenTo(view: BgView, source: BgSource, place: { on: BgRow; lane: number }): boolean {
  const row = place.on === "units" ? view.own.board : view.own.backrow;
  if (row[place.lane - 1] != null || (place.on === "backrow" && place.lane > view.own.slots)) return false;
  if (source.on === "hand") {
    const kind = source.card.id === undefined ? undefined : bgEntry(source.card.id)?.kind;
    return kind === (place.on === "units" ? "unit" : "backrow");
  }
  return source.on === place.on;
}

/** The Radiant copies `next` holds that plain copies `before` held became: more than one after two sets at once. */
export function fusedInto(before: BgView, next: BgView): BgCardView[] {
  const cards = (view: BgView): BgCardView[] => [...view.own.hand, ...view.own.board.filter((card) => card !== null)];
  const known = new Set(cards(before).map((card) => card.uid));
  const left = new Set(cards(next).map((card) => card.uid));
  const spent = new Set(cards(before).filter((card) => !card.radiant && !left.has(card.uid)).map((card) => card.id));
  return next.own.hand.filter((card) => card.radiant && !known.has(card.uid) && spent.has(card.id));
}
