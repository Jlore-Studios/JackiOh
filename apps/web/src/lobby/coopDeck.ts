// R2094000, as R3730006 amends it: the device remembers its last co-op deck pick, a random deal included,
// under the old co-op panel's key, so a device keeps what it remembered.

import type { SavedDeck } from "../net/api.ts";
import { getStored, setStored } from "../net/storage.ts";
import type { CoopPick } from "./api.ts";

export const COOP_DECK_KEY = "jackioh.coop.deck";

const RANDOM = "random";

/** A deck id, `random`, or null when none or storage refuses. */
function readCoopDeck(): string | null {
  const raw = getStored(COOP_DECK_KEY);
  return raw !== null && raw.length > 0 ? raw : null;
}

/** A refusal costs nothing, since remembering is a convenience. A ready-made deck is a guest's, and not kept: what is
 * remembered names an account's saved deck. */
export function rememberCoopPick(pick: CoopPick): void {
  if ("readyDeck" in pick) return;
  setStored(COOP_DECK_KEY, "random" in pick ? RANDOM : pick.deckId);
}

/**
 * The remembered deck while still saved, else the first saved deck, else null (a random deal, which a
 * remembered random deal stays). Before the decks are read there are none, so a deck the account no
 * longer has is never sent.
 */
export function coopStartingDeck(decks: readonly SavedDeck[]): SavedDeck | null {
  const remembered = readCoopDeck();
  if (remembered === RANDOM) return null;
  return decks.find((deck) => deck.id === remembered) ?? decks[0] ?? null;
}
