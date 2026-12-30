// The two glows as DOM attributes (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S5, S6), and Plague Chalice's warning
// beside them (R667).
//
// Green is `data-glow="ready"`: the element's testid is in `Highlight.glow`, which `highlightFor` derived
// from `legalActions` alone. Yellow is `data-condition-active="true"`: the engine put
// `conditionActive: true` on the card's view (R195, CLAUDE.md rule 7), or its `heroic` view calls the
// card Mighty (R7760040). Neither is decided here; these
// helpers return `undefined` so React omits the attribute rather than writing "false". `highlights.css`
// paints them. A third mark, `data-counted="true"`, rings the cards a hand card's preview names
// (#991, R583), read off the view like the yellow.

import type { CardView, PlayerView, UnitView } from "@jackioh/shared";

import { testid, type Highlight, type Side } from "./contract.ts";

export type GlowAttr = "ready";

export function glowAttr(highlight: Highlight | undefined, testId: string | undefined): GlowAttr | undefined {
  if (highlight === undefined || testId === undefined) return undefined;
  return highlight.glow?.has(testId) === true ? "ready" : undefined;
}

export function conditionAttr(card: Pick<CardView, "conditionActive"> | null | undefined): "true" | undefined {
  return card?.conditionActive === true ? "true" : undefined;
}

/**
 * R7760040: `data-mighty`, the Mighty look: the engine's `heroic` view says the card resolved Mighty
 * (`mighty`) or its terms open its Mighty play in hand (`unlocked`, R7760010). `mightyConditionAttr` glows it,
 * and `highlights.css` outlines it in the same yellow where that glow is not drawn.
 */
export function mightyAttr(
  card: Pick<CardView, "heroic"> | null | undefined,
  unit?: Pick<UnitView, "heroic"> | null,
): "true" | undefined {
  const mighty = (view: CardView["heroic"]): boolean => view?.mighty === true || view?.unlocked === true;
  return mighty(card?.heroic) || mighty(unit?.heroic) ? "true" : undefined;
}

/**
 * R7760040: a Mighty card's `data-condition-active`, so it wears the condition-met glow on either side. An
 * opponent's card lit as a target is the exception: yellow there says the aim's own condition holds against
 * it (R1121, R9663091, `conditionTargetAttr`), so it stays green until the aim ends.
 */
export function mightyConditionAttr(
  mighty: "true" | undefined,
  side: Side | undefined,
  glow: GlowAttr | undefined,
): "true" | undefined {
  return side === "opponent" && glow === "ready" ? undefined : mighty;
}

/**
 * MD-D5, R1121: `data-condition-active` from the drag layer: `highlight.condition`, which
 * `highlightFor` filled from the dragged or selected attacker's `conditionTargets`.
 */
export function conditionTargetAttr(
  highlight: Highlight | undefined,
  testId: string | undefined,
): "true" | undefined {
  if (highlight === undefined || testId === undefined) return undefined;
  return highlight.condition?.has(testId) === true ? "true" : undefined;
}

/**
 * #991, R583: the testids of the cards a hand card's preview counts (C+ #44, #45's Radiant "highlight
 * targets"). The engine lists only cards the viewer may read (R1447) and a back has no testid, so
 * nothing hidden is marked.
 */
export function countedTestids(view: PlayerView, highlight: Highlight, hovered: string | null): ReadonlySet<string> {
  const counted = new Set<string>();
  const hand = view.you.hand;
  if (!Array.isArray(hand)) return counted;
  const card =
    hand.find((entry) => entry.instanceId === hovered) ??
    hand.find((entry) => highlight.selected.has(testid.handCard(entry.instanceId)));
  for (const value of card?.preview ?? []) {
    for (const id of value.ids ?? []) counted.add(testid.card(id));
  }
  return counted;
}

export function countedAttr(highlight: Highlight | undefined, testId: string | undefined): "true" | undefined {
  if (highlight === undefined || testId === undefined) return undefined;
  return highlight.counted?.has(testId) === true ? "true" : undefined;
}

/**
 * R667: what the warning on a hand card says, in its tooltip, its inspect note and to a screen reader.
 * Classic #87 Plague Chalice is the one card whose counter the engine reads ahead (`wouldCounter`).
 */
export const COUNTERED_NOTE = "Plague Chalice would counter this if you played it now";

/** `data-countered-on-play`: "true" when the engine put `counteredOnPlay: true` on the hand card's view. */
export function counteredAttr(card: Pick<CardView, "counteredOnPlay"> | null | undefined): "true" | undefined {
  return card?.counteredOnPlay === true ? "true" : undefined;
}

/** R10176000: what the warning on a hand card Stinkyscape #37 Kwzka would Allure says, in the same three places. */
export const ALLURED_NOTE = "Kwzka would Allure this if you played it now";

/** `data-allured-on-play`: "true" when the engine put `alluredOnPlay: true` on the hand card's view. */
export function alluredAttr(card: Pick<CardView, "alluredOnPlay"> | null | undefined): "true" | undefined {
  return card?.alluredOnPlay === true ? "true" : undefined;
}

/**
 * `data-pareto-optimal`: "true" when the engine put `paretoOptimal: true` on the hand card's view, the
 * Pareto hint (R1844001). Which card the judge calls optimal is the engine's alone.
 */
export function paretoAttr(card: Pick<CardView, "paretoOptimal"> | null | undefined): "true" | undefined {
  return card?.paretoOptimal === true ? "true" : undefined;
}

/** Prefixes of the glowing testids that are a move: a play from the graveyard (B5 E11), an Activate control or a further Heroic Power (R384). */
const MOVE_PREFIXES: readonly string[] = [
  "hand-card-",
  "card-",
  testid.pilePlay(""),
  testid.activate(""),
  testid.powerOf(""),
];

/**
 * True when `glow` holds a playable card (in the hand, or "Play" in the graveyard pile), an attacker,
 * an Activate control or a Heroic Power.
 */
export function hasMovesLeft(highlight: Highlight | undefined): boolean {
  const glow = highlight?.glow;
  if (glow === undefined) return false;
  for (const id of glow) {
    if (id === testid.power || MOVE_PREFIXES.some((prefix) => id.startsWith(prefix))) return true;
  }
  return false;
}
