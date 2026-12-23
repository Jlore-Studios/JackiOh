// What the Puzzles screens call a tier, a goal and a verdict (#8360). The goals are §17.2's; the words decide nothing.

import { formatNumber, t } from "../i18n/i18n.ts";
import type { PlayTier } from "../net/puzzles.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";

export const PLAY_TIERS: readonly PlayTier[] = ["easy", "medium", "hard"];

export const DEFAULT_TIER: PlayTier = "easy";

/** The tier an address names, or null for one it does not know. */
export function tierOf(raw: string | null): PlayTier | null {
  return PLAY_TIERS.find((tier) => tier === raw) ?? null;
}

export function tierName(tier: PlayTier): string {
  switch (tier) {
    case "easy":
      return t("Easy");
    case "medium":
      return t("Medium");
    case "hard":
      return t("Hard");
  }
}

/** A tier's puzzles are rated in the band of the same name (§17.5). */
export function tierLine(tier: PlayTier): string {
  switch (tier) {
    case "easy":
      return t("A few cards and one clear idea.");
    case "medium":
      return t("More cards, and the order you play them starts to matter.");
    case "hard":
      return t("A long turn where nearly every step has to be right.");
  }
}

/** The goal in words. Survive's says what the enemy does with its turn (R8352002). */
export function goalWords(goal: PuzzleGoal): string {
  switch (goal.kind) {
    case "lethal":
      return t("Defeat the enemy hero this turn.");
    case "win":
      return t("Win the game this turn, any way you can.");
    case "clearBoard":
      return t("Leave no enemy Unit standing when you Submit.");
    case "reachHealth":
      return t("Have at least {n} Health when you Submit.", { n: formatNumber(goal.n) });
    case "mirror":
      return t("When you Submit, your Units match the enemy's lane by lane.");
    case "survive":
      return t("Survive the enemy's next turn. After you Submit, every enemy Unit that can attack attacks, and no cards are played.");
  }
}

/** R8360002: the goals a win reaches; under any other, defeating the enemy hero mid-turn solves nothing (§17.2). */
export function winSolves(goal: PuzzleGoal): boolean {
  return goal.kind === "lethal" || goal.kind === "win" || goal.kind === "survive";
}
