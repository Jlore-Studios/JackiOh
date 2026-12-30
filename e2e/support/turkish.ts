// R9596000: the page in Turkish, from the two files it ships. This server serves a lazy `.json` as a script, which
// Chrome refuses (dungeon-tiles.cy.tsx), so both are imported here.

import cards from "../../crates/cards/languages/tr.json";
import { setLocaleForTests, type Dictionary } from "../../apps/web/src/i18n/i18n.ts";
import { loadLanguage } from "../../apps/web/src/i18n/languages.ts";
import sentences from "../../apps/web/src/i18n/tr.json";

/** Has the page speak Turkish, its cards included. */
export async function speakTurkish(): Promise<void> {
  const loaded = await loadLanguage("tr", {
    sentences: { tr: () => Promise.resolve(sentences) },
    cards: { tr: () => Promise.resolve(cards) },
  });
  setLocaleForTests("tr", loaded satisfies Dictionary);
  document.documentElement.lang = "tr";
}
