// `saveStore.ts` keeps action logs worker-side because they name hidden AI cards (SPEC §9.9, R668;
// rule 7). R765 records Save and leave; malformed or inaccessible storage is no resume. R6915000:
// the write says whether the game was kept, so the setup can say so when it was not.

import { DIFFICULTIES } from "@jackioh/engine/config";
import { isFormatPick, isLeanPick, isPortraitId } from "@jackioh/shared";

import type { PracticeDeckChoice, PracticeStartConfig } from "./protocol.ts";
import { getStored, removeStored, setStored } from "../net/storage.ts";

export const PRACTICE_RESUME_STORAGE_KEY = "jackioh.practice.game";

function isDeck(value: unknown): value is PracticeDeckChoice {
  if (typeof value !== "object" || value === null) return false;
  const deck = value as Record<string, unknown>;
  switch (deck.kind) {
    case "random":
      // R1373, R924000: a setup kept before the lean carries none and reads as off; one kept before
      // the picker carries `leanNewest`.
      return (
        (deck.leanSet === undefined || isLeanPick(deck.leanSet)) &&
        (deck.leanNewest === undefined || typeof deck.leanNewest === "boolean")
      );
    case "preset":
      return typeof deck.id === "string";
    case "saved":
      return typeof deck.index === "number" && Array.isArray(deck.cards) && deck.cards.every((card) => typeof card === "string");
    default:
      return false;
  }
}

/** R3976000: the portraits a game was dealt with, each seat a known one. */
function isPortraits(value: unknown): boolean {
  if (typeof value !== "object" || value === null) return false;
  const portraits = value as Record<string, unknown>;
  return isPortraitId(portraits.p1) && isPortraitId(portraits.p2);
}

function isConfig(value: unknown): value is PracticeStartConfig {
  if (typeof value !== "object" || value === null) return false;
  const config = value as Record<string, unknown>;
  return (
    typeof config.seed === "string" &&
    (DIFFICULTIES as readonly unknown[]).includes(config.difficulty) &&
    (config.humanSeat === "p1" || config.humanSeat === "p2") &&
    isDeck(config.deck) &&
    // R6372000: a setup kept before formats carries none and reads as All sets.
    (config.format === undefined || isFormatPick(config.format)) &&
    (config.sandbox === undefined || config.sandbox === true) &&
    (config.earning === undefined || config.earning === true) &&
    (config.dailyDeal === undefined || typeof config.dailyDeal === "string") &&
    (config.portraits === undefined || isPortraits(config.portraits)) &&
    config.lesson === undefined
  );
}

export type PracticeResume = {
  config: PracticeStartConfig;
  /** Save and leave; otherwise the player remained in the game (R668). */
  saved: boolean;
};

export function readPracticeResumeState(): PracticeResume | null {
  try {
    const raw = getStored(PRACTICE_RESUME_STORAGE_KEY);
    if (raw === null) return null;
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return null;
    const { saved, ...config } = parsed as Record<string, unknown>;
    if (saved !== undefined && typeof saved !== "boolean") return null;
    return isConfig(config) ? { config, saved: saved === true } : null;
  } catch {
    return null;
  }
}

/**
 * R765: lessons clear because they cannot resume. R6915000: says whether the game was kept: the
 * `setStored` result, true for a lesson config or anything else that was never asked to be kept.
 * The notice is for a save that was tried and failed, never for a game that was never saved.
 */
export function writePracticeResume(config: PracticeStartConfig, options: { saved?: boolean } = {}): boolean {
  if (config.lesson !== undefined) {
    clearPracticeResume();
    return true;
  }
  const { seed, difficulty, humanSeat, deck, format, sandbox, earning, dailyDeal, portraits } = config;
  // R923000: a sandbox game is picked up as a sandbox.
  // R1303001: a game on a server seed is picked up as one, so its end is still claimed.
  // R2882000: today's deal is picked up as one, so Play again deals it again.
  // R6372000: a game is picked up in the format it was asked for (a Random pick is drawn again on its seed).
  // R3976000: a game is picked up wearing the portraits it was dealt, which its replay draws.
  const setup = {
    seed,
    difficulty,
    humanSeat,
    deck,
    ...(format === undefined ? {} : { format }),
    ...(sandbox === true ? { sandbox } : {}),
    ...(earning === true ? { earning } : {}),
    ...(dailyDeal === undefined ? {} : { dailyDeal }),
    ...(portraits === undefined ? {} : { portraits }),
  };
  const kept = options.saved === true ? { ...setup, saved: true } : setup;
  // Blocked or full storage: a reload starts at the setup. R6915000: a write that was not kept
  // clears the key (a no-op where storage is blocked), so no older entry survives for a reload
  // to resurrect, and the caller learns the save never landed.
  if (!setStored(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(kept))) {
    removeStored(PRACTICE_RESUME_STORAGE_KEY);
    return false;
  }
  return true;
}

export function clearPracticeResume(): void {
  removeStored(PRACTICE_RESUME_STORAGE_KEY);
}
