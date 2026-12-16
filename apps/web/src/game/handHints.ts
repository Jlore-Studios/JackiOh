// #2267: the hand hints, one list in drawing order. A hint reads the card's `CardView` flags, the part of
// the `PlayerView` `HintView` names (#3609: add a field there to read more of it) and the card's face the
// way `Card.tsx` reads it (`liveFace`, B5 E38, R243) and nothing else (CLAUDE.md rule 7, SPEC §10.8).
// Adding a hint is one entry here plus its icon in `cards/icons.tsx`. The list ships the Tradable pip
// (#2269, #2574, R2574000), the Tribute pip (#2268) and the spent Once Per Game pip (R7760000).

import type { CardView, PlayerView } from "@jackioh/shared";

import type { FaceModel, IconName } from "../cards/index.ts";
import { t } from "../i18n/i18n.ts";

/**
 * #3609: what of the view a hint reads. A hand card's hint row is an element its `Card` compares by props, so
 * it is handed this, which stays the same object while the viewer's Trades do, and not the whole view, which
 * is new with every view and would draw every hand card each time.
 */
export type HintView = Pick<PlayerView, "trades">;

export type HintShown = {
  /** One short number the pip prints, when the hint has one. */
  n?: number;
  /** Lower opacity and no color (handHints.css). */
  dimmed?: boolean;
  /** The pip's name for a screen reader, already through `t()`: the hint calls `t()` itself, at render, never at module scope. */
  label: string;
};

export type HandHint = {
  /** Unique in the list: the pip's `data-hint` and React key. */
  id: string;
  icon: IconName;
  /** Null when the hint does not apply to this card. */
  applies: (card: CardView, view: HintView, face: FaceModel) => HintShown | null;
};

/**
 * #2269, #2574, R2574000: the Tradable pip (R1838000). A passive mark, no number and no motion,
 * so a player can see which cards in a big hand are Tradable without pointing at each one.
 * Reads `card.tradable` from the engine (§10.8), which includes aura-lent Tradable cards; the
 * client works out no aura itself (CLAUDE.md rule 7). Only an explicit `left === 0` dims it, so a
 * view that simply carries no trade state never dims the pip. The Trade bar stays the way to Trade.
 */
const TRADABLE: HandHint = {
  id: "tradable",
  icon: "trade",
  applies: (card, view) => {
    if (!card.tradable) return null;
    return view.trades?.left === 0
      ? { dimmed: true, label: t("No Trades left this turn") }
      : { label: t("Tradable") };
  },
};

/** #2268, R2268000: how many Tributes a play of the card asks now, the engine's number (`CardView.tribute`, SPEC §6.3, §10.8), never worked out here (CLAUDE.md rule 7). Players read Sacrifice as Tribute (R373). */
export const TRIBUTE_HINT: HandHint = {
  id: "tribute",
  icon: "altar",
  applies: (card) => (card.tribute === undefined ? null : { n: card.tribute, label: t("Tribute") }),
};

/**
 * R7760000: a dimmed pip on a hand card whose Once Per Game effect the viewer has spent, read from the engine's
 * `CardView.oncePerGameSpent` (only ever on the viewer's own hand) and never worked out here (CLAUDE.md rule 7).
 * The card still plays and does the rest of its text, so the pip only says the marked effect will not happen.
 */
export const ONCE_PER_GAME_SPENT_HINT: HandHint = {
  id: "oncePerGameSpent",
  icon: "once",
  applies: (card) => (card.oncePerGameSpent === true ? { dimmed: true, label: t("Once Per Game: spent") } : null),
};

/** The shipped hints, in drawing order. */
export const HAND_HINTS: readonly HandHint[] = [TRADABLE, TRIBUTE_HINT, ONCE_PER_GAME_SPENT_HINT];

export function hintsFor(
  card: CardView,
  view: HintView,
  face: FaceModel,
  hints: readonly HandHint[] = HAND_HINTS,
): { hint: HandHint; shown: HintShown }[] {
  return hints.flatMap((hint) => {
    const shown = hint.applies(card, view, face);
    return shown === null ? [] : [{ hint, shown }];
  });
}
