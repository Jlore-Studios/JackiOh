// R9596000: the page in Turkish, from the two files it ships. This server serves a lazy `.json` as a script, which
// Chrome refuses (dungeon-tiles.cy.tsx), so both are imported here.

import cards from "../../crates/cards/languages/tr.json";
import type { LanguageCards } from "../../apps/web/src/cards/chinese.ts";
import { setLocaleForTests, type Dictionary } from "../../apps/web/src/i18n/i18n.ts";
import { loadLanguage } from "../../apps/web/src/i18n/languages.ts";
import sentences from "../../apps/web/src/i18n/tr.json";
import { unsaidIn } from "./room.ts";

async function speak(words: LanguageCards): Promise<void> {
  const loaded = await loadLanguage("tr", {
    sentences: { tr: () => Promise.resolve(sentences) },
    cards: { tr: () => Promise.resolve(words) },
  });
  setLocaleForTests("tr", loaded satisfies Dictionary);
  document.documentElement.lang = "tr";
}

/** Has the page speak Turkish, its cards included. */
export async function speakTurkish(): Promise<void> {
  await speak(cards);
}

/** As `speakTurkish`, every card with its name alone, as one whose English has changed is left (R9596000). */
export async function speakTurkishWithNoRules(): Promise<void> {
  await speak({ ...cards, cards: Object.fromEntries(Object.entries(cards.cards).map(([id, { name }]) => [id, { name }])) });
}

/** Whether an English sentence of the client, shown on a Turkish screen, was left in English. */
export const englishInTurkish = unsaidIn(sentences, cards.terms);
