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

/** R9689005: a goal as its placard says it: the whole of it in a few words, then the rule under them. */
export interface GoalWords {
  title: string;
  rule: string;
}

/** §17.2: what the player must do this turn. Survive says how the enemy plays its turn (§17.3). A hero lost is a try lost. */
export function goalWords(goal: PuzzleGoal): GoalWords {
  switch (goal.kind) {
    case "lethal":
      return { title: t("Defeat the enemy hero"), rule: `${t("You have this turn.")} ${t("If your hero dies, you lose.")}` };
    case "win":
      return { title: t("Win the game"), rule: t("You have this turn, and any way to win counts.") };
    case "clearBoard":
      return { title: t("Destroy every enemy Unit"), rule: `${t("You have this turn.")} ${t("If your hero dies, you lose.")}` };
    case "clearAll":
      return {
        title: t("Total destruction"),
        rule: `${t("Leave no Unit, Field Spell or Trap on either side this turn, yours too.")} ${t("If your hero dies, you lose.")}`,
      };
    case "mirror":
      return { title: t("Match the enemy's board"), rule: t("Submit with your Units matching the enemy's, lane by lane.") };
    case "reachHealth":
      return { title: t("Reach {health} Health", { health: formatNumber(goal.n) }), rule: t("Submit with your hero at {health} Health or more.", { health: formatNumber(goal.n) }) };
    case "survive":
      return {
        title: t("Survive the enemy's next turn"),
        rule: t("It plays no cards: its Units attack in turn, from lane 1 to lane 5, at your hero unless Taunt stops them."),
      };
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
