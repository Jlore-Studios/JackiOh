// R9596000: a sentence drawn in pieces (its link, its fallback name) reads in one language.

import { expect } from "vitest";

import { inLanguage, type Dictionary } from "../i18n/i18n.ts";

/** `read` draws a sentence and returns its words. With all of `words` it is translated; with one sentence of them gone it is English whole. */
export function expectOneLanguage(words: Dictionary, read: () => string | null): void {
  const english = inLanguage("en", {}, read);
  const own = inLanguage("es", words, read);
  for (const said of Object.values(words)) {
    for (const piece of String(said).split(/\{\w+\}/u)) expect(own).toContain(piece.trim());
  }
  const sentences = Object.keys(words).filter((key) => /\s/u.test(key));
  expect(sentences.length).toBeGreaterThan(0);
  for (const gone of sentences) {
    const rest = Object.fromEntries(Object.entries(words).filter(([key]) => key !== gone));
    expect(inLanguage("es", rest, read), `without ${JSON.stringify(gone)}`).toBe(english);
  }
}
