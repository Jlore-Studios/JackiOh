// Earning in practice, as the page sees it (SPEC §14.8, R1303000): which games ask the server for a
// seed, and what the result dialog says about a claim. Page-safe: it never imports `driver.ts`, and it
// decides no rule (CLAUDE.md rule 7); whether a game pays is the server's to say (R2560000).

import { CATALOG_VERSION } from "@jackioh/cards";
import { FORMAT_ALL, formatField } from "@jackioh/shared";

import type { QuestPaid, TrackGain } from "../economy/xp.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { PracticeSeedRequest } from "../net/practice.ts";
import { presetById } from "./decks.ts";
import { randomDeckLean, type PracticeStartConfig } from "./protocol.ts";

/**
 * R1303000: the seed request for a free game on the setup's own deck, or null for a game that never
 * earns, such as one whose AI deck is dealt from the e2e fixture pool (`aiBanned`), which the server never deals.
 */
export function seedRequestOf(config: PracticeStartConfig): PracticeSeedRequest | null {
  if (config.lesson !== undefined || config.sandbox === true || config.aiBanned !== undefined) return null;
  // R2882000: today's deal plays its day's own seed, which no server issues.
  if (config.dailyDeal !== undefined) return null;
  const base = { difficulty: config.difficulty, humanSeat: config.humanSeat, catalog: CATALOG_VERSION };
  const deck = config.deck;
  switch (deck.kind) {
    case "random":
      // R6372000: the Format pick goes with the Random deck, so the server deals the claim's game as the page did.
      return { ...base, deck: { kind: "random", lean: randomDeckLean(deck), ...formatField(config.format ?? FORMAT_ALL) } };
    case "preset": {
      const preset = presetById(deck.id);
      return preset === undefined ? null : { ...base, deck: { kind: "cards", cards: [...preset.cards] } };
    }
    case "saved":
      return { ...base, deck: { kind: "cards", cards: [...deck.cards] } };
  }
}

/**
 * What the result dialog says about a game on a server seed. #1664: a paid game's `tracks` and `quests`
 * are played by the dialog's XP reveal; a paid one without either shows no bar.
 */
export type PracticeEarning =
  | { kind: "pending" }
  | { kind: "paid"; jlore: number; xp: number; jloreCapped: boolean; tracks?: readonly TrackGain[]; quests?: readonly QuestPaid[] }
  | { kind: "refused"; reason: string }
  | { kind: "unreachable" }
  | { kind: "unearned"; /** R2379000: the server's reason for issuing no seed, or the page's unreachable sentence; null when neither. */ reason: string | null };

/** `economy::practice`'s `ClaimRefusal` by its wire name, in words; a name this build does not know as it came. */
function refusalText(reason: string): string {
  switch (reason) {
    case "economy_off":
      return t("rewards are switched off for now");
    case "unknown_seed":
      return t("we have no record of it starting");
    case "already_claimed":
      return t("it was claimed already");
    case "expired":
      return t("it came in too late to count");
    case "does_not_fold":
      return t("we couldn't check how it was played");
    case "not_finished":
      return t("it did not finish");
    case "voided":
      return t("a Glitch voided it");
    case "result_mismatch":
      return t("its result didn't check out");
    default:
      return reason;
  }
}

export function earningText(earning: PracticeEarning): string {
  switch (earning.kind) {
    case "pending":
      return t("Checking this game on the server…");
    case "paid": {
      const paid = t("+{jlore} Jlore, +{xp} XP", { jlore: formatNumber(earning.jlore), xp: formatNumber(earning.xp) });
      // R1483000: what was paid stays in the line; the cap's holdback follows it.
      return earning.jloreCapped ? `${paid} · ${t("Daily Jlore reached")}` : paid;
    }
    case "refused":
      return t("This game earned nothing ({reason}).", { reason: refusalText(earning.reason) });
    case "unreachable":
      return t("The server could not check this game.");
    case "unearned":
      return earning.reason === null
        ? t("This game won't earn anything.")
        : t("This game won't earn anything: {reason}", { reason: t(earning.reason) });
  }
}
