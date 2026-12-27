// R9596000: a language that is data alone. Its sentences are `<tag>.json` in this folder and its card words
// `crates/cards/languages/<tag>.json`, which crates/tools/tests/export_card_text.rs writes from the YAML beside it. Either
// may be missing or short: what is missing reads in English. Only the language's own reader downloads them.
// Adding one is in README.md (Internationalisation).

import { addCardTable, type LanguageCards } from "../cards/chinese.ts";
import { loadersByStem, type Loader } from "../patches/loaders.ts";
import { loadLanguage as handToEngine } from "../wasm/index.ts";
import type { Dictionary, Locale } from "./i18n.ts";

/** Each language's two files, by tag. */
export type LanguageFiles = { readonly sentences: Readonly<Record<string, Loader>>; readonly cards: Readonly<Record<string, Loader>> };

/** The globs run in here, never at import: a script under `tsx` has no `import.meta.glob`. */
function files(): LanguageFiles {
  return {
    sentences: loadersByStem(import.meta.glob<unknown>(["./*.json", "!./zh-CN.json"], { import: "default" })),
    cards: loadersByStem(import.meta.glob<unknown>("../../../../crates/cards/languages/*.json", { import: "default" })),
  };
}

/** Downloads `tag`'s files, gives the card words to the lists and to the engine's faces and log, and answers its sentences. */
export async function loadLanguage(tag: Locale, from: LanguageFiles = files()): Promise<Dictionary> {
  const [sentences, cards] = await Promise.all([from.sentences[tag]?.(), from.cards[tag]?.()]);
  if (cards !== undefined) {
    addCardTable(tag, cards as LanguageCards);
    handToEngine(JSON.stringify(cards));
  }
  return (sentences ?? {}) as Dictionary;
}
