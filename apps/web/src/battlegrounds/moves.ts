// What carrying a card to a place asks for, whether it was dragged there or tapped. It decides no rule: a place that
// takes no such card is asked about too, and the refusal's sentence is the answer (CLAUDE.md rule 7).

import type { BgAction, BgCardView, BgView } from "@jackioh/run";

import { bgEntry } from "./content.ts";

export type BgRow = "units" | "backrow";

/** What is carried: a card, by where it is, or the hero power on its way to a Unit. */
export type BgSource = { on: "shop" | "hand"; card: BgCardView } | { on: BgRow; card: BgCardView; lane: number } | { on: "power" };

/** Where it is let go: a zone, between the zones of the viewer's side, or the tavern or hand, on the card `uid` there if any. */
export type BgPlace = { on: BgRow; lane: number } | { on: "side" } | { on: "tavern" | "hand"; uid?: number };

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

/** The place a card is in, for a press on it. */
export function placeOf(source: Exclude<BgSource, { on: "power" }>): BgPlace {
  if (source.on === "units" || source.on === "backrow") return { on: source.on, lane: source.lane };
  return { on: source.on === "shop" ? "tavern" : "hand", uid: source.card.uid };
}

/** The card at `place`, by its uid. */
function cardAt(view: BgView, place: BgPlace): number | null {
  if (place.on === "side") return null;
  if (!("lane" in place)) return place.uid ?? null;
  return (place.on === "units" ? view.own.board : view.own.backrow)[place.lane - 1]?.uid ?? null;
}

/**
 * The card at `place` an aim means: any the view lists in `targets`, wherever it is, or a Unit of the viewer's own
 * that it does not list, so the refusal says why.
 */
function targetAt(view: BgView, targets: readonly number[] | undefined, place: BgPlace): number | null {
  const uid = cardAt(view, place);
  return uid !== null && (place.on === "units" || targets?.includes(uid) === true) ? uid : null;
}

function kindOf(card: BgCardView): string | undefined {
  return card.id === undefined ? undefined : bgEntry(card.id)?.kind;
}

/** The row a card held in hand goes to; a Trap hidden from its own player is a backrow card. */
export function rowOf(card: BgCardView): BgRow | null {
  const kind = kindOf(card);
  if (kind === "spell") return null;
  return kind === "unit" ? "units" : "backrow";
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
    const target = targetAt(view, view.own.powerTargets, place);
    return target === null ? null : act({ type: "heroPower", round: view.round, target });
  }
  const { uid, targets } = source.card;
  const spell = source.on === "hand" && kindOf(source.card) === "spell";
  if (spell && targets !== undefined) {
    // Before the tavern's meaning, a sale: the card aimed at may be for sale there.
    const target = targetAt(view, targets, place);
    if (target !== null) return act({ type: "play", uid, target });
  }
  if (source.on === "shop") return place.on === "tavern" ? null : act({ type: "buy", uid });
  if (place.on === "tavern") return act({ type: "sell", uid });
  if ("lane" in source) {
    return place.on === source.on && place.lane !== source.lane ? act({ type: "move", uid, lane: place.lane }) : null;
  }
  // Put back in the hand, a card asks for nothing: a spell with no target would be spent.
  if (place.on === "hand") return null;
  if (spell) return castMove(source.card);
  const onto = cardAt(view, place);
  // A card may join a Unit its own targets list, in the lane that Unit holds.
  if (place.on === "units" && onto !== null && targets?.includes(onto) === true) return act({ type: "play", uid, lane: place.lane, target: onto });
  if (place.on !== rowOf(source.card)) return null;
  if ((targets?.length ?? 0) > 0 && onto === null) return { do: "aim", aim: { on: "card", uid, lane: place.lane } };
  return act({ type: "play", uid, lane: place.lane });
}

/** Whether a press on the card `on`, with `source` chosen, asks for a move; otherwise it chooses that card instead. */
export function placesOnto(source: BgSource, on: BgSource): boolean {
  if (source.on === "power" || on.on === "power" || source.card.uid === on.card.uid || source.on === "shop") return false;
  if (source.on !== "hand") return source.on === on.on;
  const { card } = source;
  const listed = card.targets?.includes(on.card.uid) === true;
  if (kindOf(card) === "spell") return listed || (card.targets !== undefined && on.on === "units");
  return on.on === rowOf(card) || (listed && on.on === "units");
}

/**
 * The places that glow for `source`: the free ones it could go to, and, for a backrow card held in hand, the set ones
 * it would replace (R10225000). A glow is not "empty": only an empty place is snapped to (BgDrag.tsx).
 */
export function lightsPlace(view: BgView, source: BgSource, place: { on: BgRow; lane: number }): boolean {
  const row = place.on === "units" ? view.own.board : view.own.backrow;
  if (place.on === "backrow" && place.lane > view.own.slots) return false;
  const free = row[place.lane - 1] == null;
  if (source.on === "hand") return rowOf(source.card) === place.on && (free || place.on === "backrow");
  return free && source.on === place.on;
}

/** The Radiant copies `next` holds that plain copies `before` held became: more than one after two sets at once. */
export function fusedInto(before: BgView, next: BgView): BgCardView[] {
  const cards = (view: BgView): BgCardView[] => [...view.own.hand, ...view.own.board.filter((card) => card !== null)];
  const known = new Set(cards(before).map((card) => card.uid));
  const left = new Set(cards(next).map((card) => card.uid));
  const spent = new Set(cards(before).filter((card) => !card.radiant && !left.has(card.uid)).map((card) => card.id));
  return next.own.hand.filter((card) => card.radiant && !known.has(card.uid) && spent.has(card.id));
}
