// R9596000: the game's own Portuguese in a component spec, to measure the words players read. The dev server serves a lazy
// `.json` as a script, which Chrome refuses, so its two files are imported here (dungeon-tiles.cy.tsx says the same).

import cards from "../../crates/cards/languages/pt-BR.json";
import dictionary from "../../apps/web/src/i18n/pt-BR.json";
import { setLocaleForTests, type Dictionary, type Locale } from "../../apps/web/src/i18n/i18n.ts";
import { loadLanguage } from "../../apps/web/src/i18n/languages.ts";

const TAG: Locale = "pt-BR";
const SENTENCES: Dictionary = dictionary;

/** Puts Portuguese in force; `resetLocaleForTests()` puts English back. */
export async function speakPortuguese(): Promise<void> {
  await loadLanguage(TAG, {
    sentences: { [TAG]: () => Promise.resolve(SENTENCES) },
    cards: { [TAG]: () => Promise.resolve(cards) },
  });
  setLocaleForTests(TAG, SENTENCES);
}

/** What Portuguese says for a screen's English `words`. A sentence that counts has two answers, so it gives its English. */
export function inPortuguese(words: string): string {
  const said = SENTENCES[words];
  return typeof said === "string" ? said : words;
}
