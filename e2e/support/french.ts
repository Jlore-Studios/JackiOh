import french from "../../apps/web/src/i18n/fr.json";
import { setLocaleForTests } from "../../apps/web/src/i18n/i18n.ts";
import { loadLanguage } from "../../apps/web/src/i18n/languages.ts";
import frenchCards from "../../crates/cards/languages/fr.json";

/** The shipped French files, not a stretched stand-in, put in force. */
export async function speakFrench(): Promise<void> {
  // Imported whole: the component server serves a lazy `.json` as a script, which Chrome refuses.
  await loadLanguage("fr", { sentences: {}, cards: { fr: () => Promise.resolve(frenchCards) } });
  setLocaleForTests("fr", french);
}

const formsOf = (entry: string | { readonly other: string }): string[] => (typeof entry === "string" ? [entry] : Object.values(entry));

/** Everything French itself says, some of it spelled as an English sentence is: "Sort" is a Spell, "Exile" its verb. */
const SAID: ReadonlySet<string> = new Set([
  ...Object.values(french as Readonly<Record<string, string | { readonly other: string }>>).flatMap(formsOf),
  ...Object.values(frenchCards.terms.types),
  ...Object.values(frenchCards.terms.spellings).flat(),
]);

/** Whether an English sentence of the client, shown on a French screen, was left in English. */
export function leftInEnglish(words: string): boolean {
  return !SAID.has(words);
}
