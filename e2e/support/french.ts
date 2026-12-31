import french from "../../apps/web/src/i18n/fr.json";
import { setLocaleForTests } from "../../apps/web/src/i18n/i18n.ts";
import { loadLanguage } from "../../apps/web/src/i18n/languages.ts";
import frenchCards from "../../crates/cards/languages/fr.json";
import { unsaidIn } from "./room.ts";

/** The shipped French files, not a stretched stand-in, put in force. */
export async function speakFrench(): Promise<void> {
  // Imported whole: the component server serves a lazy `.json` as a script, which Chrome refuses.
  await loadLanguage("fr", { sentences: {}, cards: { fr: () => Promise.resolve(frenchCards) } });
  setLocaleForTests("fr", french);
}

/** Whether an English sentence of the client, shown on a French screen, was left in English. */
export const leftInEnglish = unsaidIn(french, frenchCards.terms);
