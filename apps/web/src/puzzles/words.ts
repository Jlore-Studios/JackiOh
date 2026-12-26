// What the Puzzles screens call a tier and a goal. Presentation only (rule 7): the engine's judge decides (R8352004).

import { RUSH_STRIKES } from "@jackioh/server-config";

import { daysWord } from "../game/countWords.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { RushKind } from "../net/puzzles.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import type { PuzzleTier } from "../wire/generated/PuzzleTier.ts";

export function tierName(tier: PuzzleTier): string {
  switch (tier) {
    case "easy":
      return t("Easy");
    case "medium":
      return t("Medium");
    case "hard":
      return t("Hard");
    case "hallOfFame":
      return t("Hall of fame");
  }
}

/** §17.2: what the player must do this turn, whole. Survive says how the enemy plays its turn (§17.3). A hero lost is a try lost. */
export function goalLine(goal: PuzzleGoal): string {
  switch (goal.kind) {
    case "lethal":
      return `${t("Defeat the enemy hero this turn.")} ${t("If your hero dies, you lose.")}`;
    case "win":
      return t("Win the game this turn, any way you can.");
    case "clearBoard":
      return `${t("Destroy every enemy Unit this turn.")} ${t("If your hero dies, you lose.")}`;
    case "mirror":
      return t("Submit with your Units matching the enemy's, lane by lane.");
    case "reachHealth":
      return t("Submit with your hero at {health} Health or more.", { health: formatNumber(goal.n) });
    case "survive":
      return `${t("Survive the enemy's next turn.")} ${t("It plays no cards: its Units attack in turn, from lane 1 to lane 5, at your hero unless Taunt stops them.")}`;
  }
}

export function rushName(rush: RushKind): string {
  return rush === "mixed" ? t("Mixed") : tierName(rush);
}

export function strikesText(strikes: number): string {
  return t("Strikes: {strikes} of {max}", { strikes: formatNumber(strikes), max: formatNumber(RUSH_STRIKES) });
}

/** The day's streak in words. */
export function streakLine(days: number): string {
  return t("Streak: {days}", { days: daysWord(days) });
}
