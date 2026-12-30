// A card's words in Simplified Chinese (ME-CN, R1300–R1303) for the lists and filters that name cards, read from the two sidecars beside the catalog
// (`crates/cards/chinese.json` and `crates/cards/chinese-terms.json`, loaded on demand by `loadCardTables`):
// the bundle carries the words, and no server is asked. Presentation only (CLAUDE.md rule 7): no rule reads them.
// #4180: the tables arrive through `import()`, so the English bundle carries none; an English reader never
// downloads them, and every lookup falls back to the English until they arrive.
//
// The first table is keyed by catalog id: each card's and token's name and both faces' texts, each text with
// exactly the `{key}`s its English face has (an English `{key|singular|plural}` is a plain `{key}` there, a
// measure word beside it), and its preview labels (`previews`). It is written in each card's `zh` in
// crates/cards/card-text.yaml (#2498), which crates/tools/tests/export_card_text.rs turns into
// `chinese.json`; its `"//"` entry says so and is dropped here. The second holds the frame's words.
// crates/cards' cross tests hold both to their contract; chinese.test.tsx proves the glossary names exactly
// GLOSSARY's entries.
//
// A card is drawn in Chinese where the view says it is (`CardView.chinese`, R1301), whatever the reader's
// language, and for a reader who reads Chinese (R711000) every card is drawn from these tables, in a match
// and in the collection alike. Every other language's table is one file (R9596000), handed in by
// i18n/languages.ts as its reader's language loads, and read here through the same `reader…` calls.

import { PARAM_PLACEHOLDER, fillParams, type CardDef, type CardType, type KeywordKind, type Rarity, type Tag } from "@jackioh/shared";

import { getLocale, isZhCn, lookUpNamesWith, type Locale } from "../i18n/i18n.ts";
import { importsOrFetches } from "../i18n/importOrFetch.ts";
import type { Loader } from "../patches/loaders.ts";
import { registeredCatalog } from "../wasm/index.ts";
import { FUSED_NAME_PREFIX } from "../wire/engineConfig.ts";
import { identityOf, pastVersionOf, versionedName } from "./fused.ts";
import { isGlitch } from "./glitch.ts";

/** One card's entry: its name and both faces' texts, and its preview labels' templates (R280). */
export type ChineseEntry = {
  readonly name: string;
  readonly base: string;
  readonly radiant: string;
  /** English label template → Chinese label template, each written with the face's `{key}`s. */
  readonly previews?: Readonly<Record<string, string>>;
};

/** A glossary entry's words in Chinese (R1303): what its label and its rule read. */
export type ChineseGlossaryEntry = { readonly label: string; readonly rule: string };

/** The frame's words (R1303). */
export type ChineseTerms = {
  readonly types: Readonly<Record<CardType, string>>;
  readonly tags: Readonly<Record<Tag, string>>;
  readonly rarities: Readonly<Record<Rarity, string>>;
  readonly keywords: Readonly<Record<KeywordKind, string>>;
  /** A label as the English prints it ("Cry:") → as the Chinese does ("战吼："). */
  readonly labels: Readonly<Record<string, string>>;
  readonly radiant: string;
  readonly created: string;
  /** R1382: what the frame prints in place of the five tribal tags on a card with them all. */
  readonly allTribes: string;
  readonly glossary: Readonly<Record<string, ChineseGlossaryEntry>>;
};

/**
 * #4180: the two sidecars' loaders, by stem (`loadersByStem`), through a lazy glob: Vite keeps both
 * JSON files out of every bundle until `loadCardTables()` asks for them. Keep the glob path-based:
 * Vite rejects package specifiers (patches/source.ts). The glob runs inside `loadCardTables()`,
 * never at import: the GitHub-releases script (under `tsx`, where `import.meta.glob` does not
 * exist) imports this module through `ChangeList.tsx` but never loads the tables. R9564000: a sidecar whose
 * `import()` has failed is fetched by its address, which the second glob names.
 */
let tableLoaders: Record<string, Loader> | null = null;

function getTableLoaders(): Record<string, Loader> {
  if (tableLoaders === null) {
    const addresses = import.meta.glob<string>("../../../../crates/cards/chinese*.json", { query: "?url", import: "default", eager: true });
    const imports = import.meta.glob<unknown>("../../../../crates/cards/chinese*.json", { import: "default" });
    tableLoaders = importsOrFetches(imports, addresses);
  }
  return tableLoaders;
}

/** The cards' table, filled in place by `loadCardTables()`: the same object `CARD_TABLES` reads. */
export const CHINESE: Record<string, ChineseEntry> = {};

/** The frame's table, filled in place by `loadCardTables()`: the same object `CARD_TABLES` reads. */
export const CHINESE_TERMS = {} as ChineseTerms;

let tablesReady = false;
let pendingTables: Promise<void> | null = null;

/** #4180, R711000: whether `loadCardTables()` has filled the tables: every lookup reads English until it has. */
export function cardTablesReady(): boolean {
  return tablesReady;
}

function isTable(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * #4180, R711000: loads the two sidecars once and fills `CHINESE` and `CHINESE_TERMS` in place, so the
 * 20+ call sites and the tests keep reading the same objects. A failed download leaves the tables
 * empty and clears the pending load, so the language stays as it was and the next call tries again.
 */
export function loadCardTables(): Promise<void> {
  if (tablesReady) return Promise.resolve();
  if (pendingTables !== null) return pendingTables;
  let loaders: Record<string, Loader>;
  try {
    loaders = getTableLoaders();
  } catch {
    return Promise.reject(new Error("the Chinese card tables did not load"));
  }
  const cards = loaders["chinese"];
  const terms = loaders["chinese-terms"];
  if (cards === undefined || terms === undefined) {
    return Promise.reject(new Error("the Chinese card tables did not load"));
  }
  pendingTables = Promise.all([cards(), terms()])
    .then(([cardsTable, termsTable]) => {
      if (!isTable(cardsTable) || !isTable(termsTable)) throw new Error("the Chinese card tables did not load");
      const { "//": _generated, ...entries } = cardsTable;
      Object.assign(CHINESE, entries);
      Object.assign(CHINESE_TERMS, termsTable);
      tablesReady = true;
      pendingTables = null;
    })
    .catch((cause: unknown) => {
      pendingTables = null;
      throw cause;
    });
  return pendingTables;
}

/** Empties the tables, back to before `loadCardTables()`. Tests only. */
export function resetCardTablesForTests(): void {
  for (const key of Object.keys(CHINESE)) delete CHINESE[key];
  for (const key of Object.keys(CHINESE_TERMS)) delete (CHINESE_TERMS as Record<string, unknown>)[key];
  tablesReady = false;
  pendingTables = null;
}

/** The frame's words of a language whose data may be short (R9596000); a missing one reads in English. */
export type ReaderTerms = {
  readonly types: Readonly<Partial<Record<CardType, string>>>;
  readonly tags: Readonly<Partial<Record<Tag, string>>>;
  readonly rarities: Readonly<Partial<Record<Rarity, string>>>;
  readonly keywords: Readonly<Partial<Record<KeywordKind, string>>>;
  readonly glossary: Readonly<Record<string, { readonly label: string }>>;
  /** What joins a list of keywords, and a list of phrases. */
  readonly comma?: string;
  readonly separator?: string;
  /** A Fused token's name around the `{word}` its cards share. */
  readonly fusedName?: string;
  /** How a text names a card's Radiant face around the card's `{name}` (R279). */
  readonly radiantName?: string;
};

/** A language's card tables: for Chinese the pair of sidecars beside the catalog (R1303). */
export type CardTable = { readonly cards: Readonly<Record<string, Partial<ChineseEntry>>>; readonly terms: ReaderTerms };

/** `crates/cards/languages/<tag>.json` as a list reads it (`export_card_text.rs` writes it, R9596000). */
export type LanguageCards = {
  readonly cards?: CardTable["cards"];
  readonly terms?: Partial<Omit<ReaderTerms, "glossary">> & { readonly glossary?: Readonly<Record<string, string>> };
};

/** The card tables by locale (R711000): a reader whose language has none reads the catalog's English. */
export const CARD_TABLES: Partial<Record<Locale, CardTable>> = {
  "zh-CN": { cards: CHINESE, terms: CHINESE_TERMS },
};

/** R9596000: gives a language its card words, before it becomes the reader's (i18n/languages.ts). */
export function addCardTable(locale: Locale, { cards = {}, terms = {} }: LanguageCards): void {
  const glossary = Object.fromEntries(Object.entries(terms.glossary ?? {}).map(([id, label]) => [id, { label }]));
  CARD_TABLES[locale] = { cards, terms: { types: {}, tags: {}, rarities: {}, keywords: {}, ...terms, glossary } };
}

/** The table the reader's cards are drawn from; none for English, and none before Chinese's arrives (#4180). */
function readerTable(): CardTable | undefined {
  return isZhCn() && !tablesReady ? undefined : CARD_TABLES[getLocale()];
}

function chineseTable(): CardTable | undefined {
  return tablesReady ? CARD_TABLES["zh-CN"] : undefined;
}

/**
 * R711000: the frame's words in the reader's language, or undefined where it has no card table. Read
 * where a label is built, never cached across a language switch. #4180: undefined until the tables
 * arrive, as `t()` is the English for a missing entry.
 */
export function readerTerms(): ReaderTerms | undefined {
  return readerTable()?.terms;
}

/** R711000: a catalog card's name as the reader reads it: its table's, else the catalog's. */
export function readerName(def: CardDef): string {
  return readerNameOf(def.id, def.name, def);
}

/** R711000: the reader's name for the card `defId` names, as `chineseName` finds the Chinese one; else `english`. */
export function readerNameOf(defId: string, english: string, def?: CardDef, past: string | null = pastVersionOf(defId)): string {
  return nameIn(readerTable(), defId, english, def, past);
}

/** R711000, R1301: the name a card is drawn under: Chinese when the view flagged it, else the reader's. */
export function drawnName(flagged: boolean, defId: string, english: string, def?: CardDef, past?: string): string {
  return flagged ? chineseName(defId, english, def, past) : readerNameOf(defId, english, def, past);
}

/** R711000: what joins a list of phrases in the reader's language: "; ", or "；" for a reader of Chinese. */
export function listSeparator(): string {
  return isZhCn() ? "；" : (readerTerms()?.separator ?? "; ");
}

/** R711000: what joins a list of keywords or names in the reader's language. */
export function readerComma(): string {
  return isZhCn() ? CHINESE_COMMA : (readerTerms()?.comma ?? ", ");
}

/** What joins a list of keywords on a Chinese face, as the table's texts join them ("嘲讽，圣盾，复生"). */
export const CHINESE_COMMA = "，";

/** R102, R468: what joins a fused definition's ingredients' texts, one per line. */
const FUSED_LINE = "\n";
/** R9157001: a Fused token's name around the word its cards share, as `FUSED_NAME_PREFIX` opens it in English. */
const CHINESE_FUSED_NAME = "融合{word}";

function entryOf(table: CardTable | undefined, defId: string): Partial<ChineseEntry> | undefined {
  // #4180: no entry until the tables arrive: every lookup falls back to the English, and the gates
  // load them best-effort beside the module, so a failed chunk keeps reading English.
  return table !== undefined && Object.hasOwn(table.cards, defId) ? table.cards[defId] : undefined;
}

/**
 * A past version's or a fused definition's name: the card it still is (R9534000, R9157000), or a Fused token's
 * (R9157001), its tag's or type's word in the language's form; undefined for any other definition, and one whose
 * words are missing.
 */
function fusedNameOf(table: CardTable | undefined, def: CardDef): string | undefined {
  const identity = identityOf(def.id);
  if (identity !== def.id) return entryOf(table, identity)?.name;
  if (def.ingredients === undefined || table === undefined || !def.name.startsWith(FUSED_NAME_PREFIX)) return undefined;
  const words: Readonly<Record<string, string>> = { ...table.terms.types, ...table.terms.tags };
  const word = words[def.name.slice(FUSED_NAME_PREFIX.length)];
  const form = table.terms === CHINESE_TERMS ? CHINESE_FUSED_NAME : table.terms.fusedName;
  return word === undefined ? undefined : form?.replace("{word}", word);
}

/** The table's name for a card, with the version `past` after it (R9534000); else `english`, as given. */
function nameIn(table: CardTable | undefined, defId: string, english: string, def: CardDef | undefined, past: string | null): string {
  if (isGlitch(defId)) return english;
  const own = entryOf(table, defId)?.name ?? (def === undefined ? undefined : fusedNameOf(table, def));
  if (own === undefined) return english;
  return past === null ? own : versionedName(own, past);
}

/**
 * R468: a fused definition's text on one face, its ingredients' joined; undefined when one has no words. An
 * ingredient that prints no text (Mr. Vanilla) lacks none (R9596000), as crates/shared's `Tongue::text` has it.
 */
function fusedText(table: CardTable | undefined, def: CardDef, radiant: boolean): string | undefined {
  if (def.ingredients === undefined || def.ingredients.length === 0) return undefined;
  const catalog = registeredCatalog();
  const parts = def.ingredients.map((part) => {
    const face = radiant || part.radiant === true ? "radiant" : "base";
    return catalog[part.defId]?.[face].text === "" ? "" : entryOf(table, part.defId)?.[face];
  });
  return parts.every((part) => part !== undefined) ? parts.join(FUSED_LINE) : undefined;
}

function defIn(table: CardTable | undefined, def: CardDef): CardDef {
  if (isGlitch(def.id)) return def;
  const own = entryOf(table, def.id);
  const name = nameIn(table, def.id, def.name, def, null);
  const base = own === undefined ? fusedText(table, def, false) : own.base;
  const radiant = own === undefined ? fusedText(table, def, true) : own.radiant;
  if (name === def.name && base === undefined && radiant === undefined) return def;
  return {
    ...def,
    name,
    base: base === undefined ? def.base : { ...def.base, text: base },
    radiant: radiant === undefined ? def.radiant : { ...def.radiant, text: radiant },
  };
}

/**
 * R1301: `def` with its name and both faces' texts in Chinese. A fused one's (R468) are its ingredients'
 * joined as crates/engine/src/subsystems/fuse.rs joins the English (R469: one fused on its Radiant face puts
 * that face in the base text too), its name `fusedNameOf`'s. Any other
 * with no entry, and Glitch (glitch.ts), comes back as given.
 */
export function chineseDef(def: CardDef): CardDef {
  return defIn(chineseTable(), def);
}

/** R711000: `def` in the reader's language, each part its table lacks as given. */
export function readerDef(def: CardDef): CardDef {
  return defIn(readerTable(), def);
}

/**
 * R1301: the Chinese name of the card `defId` names: its entry's, or, given the definition, a fused
 * card's (`fusedNameOf`); else `english`, as given. R9534000: a past version's ends with its version, `past` where the
 * view hands it over under its card's own id.
 */
export function chineseName(defId: string, english: string, def?: CardDef, past: string | null = pastVersionOf(defId)): string {
  return nameIn(chineseTable(), defId, english, def, past);
}

/**
 * R711000: a keyword or glossary term in a tuning change's English ("Armor 2") as the reader reads it
 * ("护甲2"); as given when the reader's language has no table or the text names no term.
 */
export function readerKeyword(text: string): string {
  const terms = readerTerms();
  if (terms === undefined) return text;
  const words: Record<string, string> = {};
  for (const [id, entry] of Object.entries(terms.glossary)) words[id] = entry.label;
  Object.assign(words, terms.keywords);
  const found = Object.entries(words)
    .filter(([term]) => text === term || text.startsWith(`${term} `))
    .sort(([a], [b]) => b.length - a.length)[0];
  if (found === undefined) return text;
  const [term, word] = found;
  const rest = text.slice(term.length);
  return `${word}${isZhCn() ? rest.trim() : rest}`;
}

const RADIANT_PREFIX = "Radiant ";

/** The number a keyword carries ("Lucky 2", "Spell Damage +2"). */
const KEYWORD_COUNT = / [-+]?\d[\d.,]*$/u;

let named: { readonly catalog: ReturnType<typeof registeredCatalog>; readonly ids: ReadonlyMap<string, string> } | null = null;

/** The card each English name is; the first of a shared one, as crates/shared's `Words::named` has it. */
function idsByName(): ReadonlyMap<string, string> {
  const catalog = registeredCatalog();
  if (named?.catalog !== catalog) {
    const ids = new Map<string, string>();
    for (const def of Object.values(catalog)) if (!ids.has(def.name)) ids.set(def.name, def.id);
    named = { catalog, ids };
  }
  return named.ids;
}

/** R10100000: the words `t()` finds for a card's name or a keyword inside an engine's finished sentence. */
export function wordsInSentence(english: string): string | null | undefined {
  if (isZhCn() && !tablesReady) return undefined;
  let ids: ReadonlyMap<string, string>;
  try {
    ids = idsByName();
  } catch {
    // The engine, whose catalog this is, has not loaded yet.
    return undefined;
  }
  const own = (name: string): string | null => {
    const id = ids.get(name);
    if (id === undefined) return null;
    // "" where the table has none: a name that reads the same in both languages ("Tommy Tempo") is still known.
    return readerNameOf(id, "") || null;
  };
  const name = own(english);
  if (name !== null) return name;
  const radiant = english.startsWith(RADIANT_PREFIX) ? own(english.slice(RADIANT_PREFIX.length)) : null;
  if (radiant !== null) {
    const form = isZhCn() ? `${CHINESE_TERMS.radiant}{name}` : (readerTerms()?.radiantName ?? `${RADIANT_PREFIX}{name}`);
    return form.replace("{name}", () => radiant);
  }
  const terms = readerTerms();
  const keyword = english.replace(KEYWORD_COUNT, "");
  const known = terms !== undefined && (Object.hasOwn(terms.keywords, keyword) || Object.hasOwn(terms.glossary, keyword));
  return known ? readerKeyword(english) : null;
}

type Printed = { readonly def: CardDef; readonly face: "base" | "radiant"; readonly line: number | null; readonly text: string; readonly opening: string };

let printed: { readonly catalog: ReturnType<typeof registeredCatalog>; readonly texts: readonly Printed[] } | null = null;

/** Every face's text, and each line of one of several, that is a sentence. */
function printedTexts(): readonly Printed[] {
  const catalog = registeredCatalog();
  if (printed?.catalog !== catalog) {
    const texts: Printed[] = [];
    const add = (def: CardDef, face: "base" | "radiant", line: number | null, text: string): void => {
      if (text.includes(".")) texts.push({ def, face, line, text, opening: text.split("{", 1)[0] ?? "" });
    };
    for (const def of Object.values(catalog)) {
      for (const face of ["base", "radiant"] as const) {
        const lines = def[face].text.split("\n");
        add(def, face, null, def[face].text);
        if (lines.length > 1) for (const [line, text] of lines.entries()) add(def, face, line, text);
      }
    }
    printed = { catalog, texts };
  }
  return printed.texts;
}

/** The numbers that fill `template` to make `text`, or null when none do. */
function numbersIn(template: string, text: string): Record<string, number> | null {
  const numbers: Record<string, number> = {};
  let [from, at] = [0, 0];
  for (const token of template.matchAll(PARAM_PLACEHOLDER)) {
    const before = template.slice(from, token.index);
    if (!text.startsWith(before, at)) return null;
    at += before.length;
    const digits = /^-?\d+/u.exec(text.slice(at))?.[0];
    if (digits === undefined) return null;
    const [whole, key = "", one, many] = token;
    const count = Number(digits);
    const word = one === undefined || many === undefined ? "" : ` ${count === 1 ? one : many}`;
    at += digits.length;
    if (!text.startsWith(word, at)) return null;
    at += word.length;
    numbers[key] = count;
    from = token.index + whole.length;
  }
  return text.slice(at) === template.slice(from) ? numbers : null;
}

/** R10100000: the words for a card's filled face, or a line of one, which a script gives a rest-of-game badge as its label. */
export function wordsOfFace(english: string): string | null | undefined {
  if (isZhCn() && !tablesReady) return undefined;
  let texts: readonly Printed[];
  try {
    texts = printedTexts();
  } catch {
    // The engine, whose catalog this is, has not loaded yet.
    return undefined;
  }
  for (const { def, face, line, text, opening } of texts) {
    if (!english.startsWith(opening)) continue;
    const numbers = numbersIn(text, english);
    if (numbers === null || isGlitch(def.id)) continue;
    const own = entryOf(readerTable(), def.id)?.[face];
    const lines = own?.split("\n") ?? [];
    const words = line === null ? own : lines.length === def[face].text.split("\n").length ? lines[line] : undefined;
    if (words) return fillParams({ ...def, [face]: { ...def[face], text: words } }, face, numbers);
  }
  return null;
}

lookUpNamesWith(wordsInSentence, wordsOfFace);
