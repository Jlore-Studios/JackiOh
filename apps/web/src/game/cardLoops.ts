// R5389000: what a card's looping decorations cost of the shared loop budget (motionSlots.ts's `MOTION_LOOP_MAX`), and the
// name of what it runs, which ages its one claim (`look`). Each decoration costs the `infinite` rules it runs at once
// (`MOTION_LOOP_COSTS`): the glow (R3608000), Divine Shield's cocoon, the marks' aura with its mote groups (R5391000) and one glyph a mark
// (R437), the zzz (R849000), the spent mark (#258), a Mythic's hand shimmer (R3345000), a face-down card's breath and
// its light and the viewer's own veil (R2111000), the countered bubbles (R667) and the Dormant seal (R1839000). It reads
// only what the card's view already draws (CLAUDE.md rule 7).

import { MOTION_LOOP_COSTS } from "../cards/constants.ts";
import { MARK_MOTE_PHASES } from "../cards/marks.ts";

/** The decorations a card draws, as Card.tsx reads them off its view and its highlight. */
export type CardLoopsInput = {
  /** The glow breathes: the card glows, is not selected and is not mid-animation. */
  glow: boolean;
  shield: boolean;
  /** The marks' aura is drawn (a mark, or Brittle's or Temporary's last count). */
  aura: boolean;
  /** How many marks the card wears, one badge glyph each. */
  marks: number;
  spent: boolean;
  sick: boolean;
  mythicInHand: boolean;
  /** A back in the backrow (`"back"`) or the viewer's own face-down card (`"unrevealed"`); `null` for every other. */
  faceDown: "back" | "unrevealed" | null;
  countered: boolean;
  dormant: boolean;
};

/** R5389000: a card's loop claim: `cost`, the looping animations it runs, and `look`, the names of what it runs. */
export type CardLoops = { cost: number; look: string };

export function cardLoops(input: CardLoopsInput): CardLoops {
  const parts: [string, number][] = [];
  if (input.glow) parts.push(["glow", MOTION_LOOP_COSTS.glow]);
  if (input.shield) parts.push(["shield", MOTION_LOOP_COSTS.shield]);
  if (input.aura) parts.push([`marks:${String(input.marks)}`, MOTION_LOOP_COSTS.aura + MARK_MOTE_PHASES + input.marks]);
  if (input.spent) parts.push(["spent", MOTION_LOOP_COSTS.spent]);
  if (input.sick) parts.push(["sick", MOTION_LOOP_COSTS.sick]);
  if (input.mythicInHand) parts.push(["mythic", MOTION_LOOP_COSTS.mythicHand]);
  // A glowing face-down card does not breathe (facedown.css): its glow is its loop.
  if (input.faceDown !== null && !input.glow) parts.push(["breath", MOTION_LOOP_COSTS.faceDown]);
  if (input.faceDown === "unrevealed") parts.push(["veil", MOTION_LOOP_COSTS.veil]);
  if (input.countered) parts.push(["countered", MOTION_LOOP_COSTS.countered]);
  if (input.dormant) parts.push(["dormant", MOTION_LOOP_COSTS.dormant]);
  return {
    cost: parts.reduce((sum, [, cost]) => sum + cost, 0),
    look: parts.map(([name]) => name).join(","),
  };
}
