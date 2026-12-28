// R9598000: a made-up language whose every word is about a third longer than the English, to hold the screens to before a
// real one is written. It wears Spanish's tag, a hidden language, so that nothing about it is Chinese's. Each word grows by
// letters of its own, so its length is the only thing that is not English, and the web fonts draw it.

import { CATALOG } from "@jackioh/cards";

import terms from "../../../../crates/cards/chinese-terms.json";
import cardSentences from "../../../../crates/shared/data/zh-CN.json";
import type { LanguageCards } from "../cards/chinese.ts";
import { setLocaleForTests, type Dictionary, type Locale } from "../i18n/i18n.ts";
import { loadLanguage } from "../i18n/languages.ts";
import sentences from "../i18n/zh-CN.json";

export const STRETCHED: Locale = "es";

/** How much longer the language is than English: what Spanish, Portuguese and French usually run to. */
export const STRETCH = 0.35;

/** A `{key}`, left as it is, or a word. */
const PIECE = /\{[^{}]*\}|\p{L}+/gu;
/** What a word grows by: a little over STRETCH, since the spaces and the numbers between the words do not grow. */
const WORD_STRETCH = 0.45;

/** `text` with each of its words longer. The same word always grows alike, so a card's text still names a card by its name. */
export function stretch(text: string): string {
  return text.replace(PIECE, (piece) => {
    if (piece.startsWith("{")) return piece;
    const letters = [...piece];
    return piece + letters.slice(0, Math.round(letters.length * WORD_STRETCH)).join("").toLowerCase();
  });
}

function stretched(texts: readonly string[]): Record<string, string> {
  return Object.fromEntries(texts.map((text) => [text, stretch(text)]));
}

/** The sentences of the screens: every key a finished language has. */
export function stretchedSentences(): Dictionary {
  return stretched(Object.keys(sentences));
}

/** The words of the cards and their frame, as `crates/cards/languages/<tag>.json` holds a language's. */
export function stretchedCards(): LanguageCards & {
  locale: Locale;
  sentences: Record<string, string>;
  // The templates the engine alone reads.
  terms: LanguageCards["terms"] & { allTribes: string; tokenType: string; radiantName: string };
} {
  const cards = Object.fromEntries(
    Object.values(CATALOG).map((def) => [def.id, { name: stretch(def.name), base: stretch(def.base.text), radiant: stretch(def.radiant.text) }]),
  );
  return {
    locale: STRETCHED,
    cards,
    sentences: stretched(Object.keys(cardSentences)),
    terms: {
      types: stretched(Object.keys(terms.types)),
      tags: stretched(Object.keys(terms.tags)),
      rarities: stretched(Object.keys(terms.rarities)),
      keywords: stretched(Object.keys(terms.keywords)),
      glossary: stretched(Object.keys(terms.glossary)),
      allTribes: stretch("All tribes"),
      tokenType: stretch("Token {type}"),
      fusedName: stretch("Fused {word}"),
      radiantName: stretch("Radiant {name}"),
    },
  };
}

/** Puts the language in force; `resetLocaleForTests()` puts English back. */
export async function speakStretched(): Promise<void> {
  const dictionary = stretchedSentences();
  const cards = stretchedCards();
  await loadLanguage(STRETCHED, {
    sentences: { [STRETCHED]: () => Promise.resolve(dictionary) },
    cards: { [STRETCHED]: () => Promise.resolve(cards) },
  });
  setLocaleForTests(STRETCHED, dictionary);
}
