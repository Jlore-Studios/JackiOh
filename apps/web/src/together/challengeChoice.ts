// What a challenge is made or accepted with (#1831, R1831000): the last picks remembered for the browser, beside
// the settings and not in them, which sync to the account (R634). Rule 7: whether a deck may be played is the
// server's, at the room. R9176000: the challenge dialog and the toast's Accept share them with daily games (New
// daily game, a daily challenge, a rematch and an Accept), 1v1 private lobbies and a classic 1v1 room's join
// card. Co-op and 2v2 keep their own (`lobby/coopDeck.ts`).
//
// R2031000: All random's "More cards from" pick is kept in the device's online pick (`readPlayLean`), not here.

import { DECK_SIZE, JLARDS_COMPLEXITY_DEFAULT } from "@jackioh/engine/config";
import { FORMAT_ALL, formatField, leanInFormat, type FormatPick, type LeanPick } from "@jackioh/shared";

import { complexityField } from "../jlards/complexity.ts";
import { isQueueMode, type ModeChoice, type QueueMode, type SavedDeck, type SavedTrio } from "../net/api.ts";
import { readStoredJson, setStored } from "../net/storage.ts";

export const CHALLENGE_CHOICE_KEY = "jackioh.challenge.choice";

export type StoredChallengeChoice = { mode: QueueMode; deckId: string | null; trioId: string | null };

/** As the lobby picks with nothing remembered. */
export function firstDeck(decks: readonly SavedDeck[]): SavedDeck | null {
  return decks.find((deck) => deck.cards.length === DECK_SIZE) ?? decks[0] ?? null;
}

export function firstTrio(trios: readonly SavedTrio[]): SavedTrio | null {
  return trios.find((trio) => trio.deckIds.every((id) => id !== null)) ?? trios[0] ?? null;
}

export function pickDeck(decks: readonly SavedDeck[], id: string | null): SavedDeck | null {
  return decks.find((deck) => deck.id === id) ?? firstDeck(decks);
}

export function pickTrio(trios: readonly SavedTrio[], id: string | null): SavedTrio | null {
  return trios.find((trio) => trio.id === id) ?? firstTrio(trios);
}

/** What a room is made with, or null while its pick is missing (R924000). */
export function choiceOf(
  mode: QueueMode,
  deckId: string | null,
  trioId: string | null,
  lean: LeanPick | null = null,
  format: FormatPick = FORMAT_ALL,
  complexity: number = JLARDS_COMPLEXITY_DEFAULT,
): ModeChoice | null {
  switch (mode) {
    case "jlards":
      return { mode, ...complexityField(complexity) };
    case "random": {
      // R6371000: a remembered lean outside the format reads as none, so the request omits it.
      const kept = leanInFormat(lean, format);
      return { mode: "random", ...(kept === null ? {} : { leanSet: kept }), ...formatField(format) };
    }
    case "bo1":
      return deckId === null ? null : { mode: "bo1", deckId };
    case "bo3":
      return trioId === null ? null : { mode: "bo3", trioId };
  }
}

export function readChallengeChoice(): StoredChallengeChoice {
  return readStoredJson<StoredChallengeChoice>(
    CHALLENGE_CHOICE_KEY,
    ({ mode, deckId, trioId }) => ({
      mode: isQueueMode(mode) ? mode : "bo1",
      deckId: typeof deckId === "string" ? deckId : null,
      trioId: typeof trioId === "string" ? trioId : null,
    }),
    () => ({ mode: "bo1", deckId: null, trioId: null }),
  );
}

/**
 * The mode is kept only when `setsMode`: a game or challenge the player starts sets the next dialog's mode,
 * while an accept, a rematch or a lobby plays a mode someone else chose (R9176000).
 */
export function rememberChallengeChoice(choice: ModeChoice, setsMode: boolean): void {
  const before = readChallengeChoice();
  const next: StoredChallengeChoice = {
    mode: setsMode ? choice.mode : before.mode,
    deckId: choice.mode === "bo1" ? choice.deckId : before.deckId,
    trioId: choice.mode === "bo3" ? choice.trioId : before.trioId,
  };
  // Remembering the pick is a convenience; a refusal costs nothing.
  setStored(CHALLENGE_CHOICE_KEY, JSON.stringify(next));
}
