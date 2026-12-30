// The client's reader language (#711, R711000): which of LOCALES the screens are written in, and the lookup every
// user-visible sentence goes through. Presentation only (rule 7): no rule reads it, and nothing about it reaches the engine, the wire or the server.
// The English stays inline in `t()` and reads as itself where the language has no entry. The engine's and the server's English arrives complete
// from Rust, so a key holding `{name}` tokens also matches a filled-in sentence. A language is one `<tag>.json`, its card tables and one line of
// LOCALES, loaded on demand; apps/web/README.md (Internationalisation) lists the steps, R9596000 the rules. Only a reader's press writes the choice down
// (the language button, settings, or Yes to the offer of R9600000), never the browser's pick. The button stays until the device settles (R1916000).
// Never call `t()` at module scope: it would freeze the language the module loaded in.

import { useSyncExternalStore } from "react";
import type { Locale as FaceLocale } from "../wire/generated/Locale.ts";
import { getStored, getStoredRaw, removeStored, setStored } from "../net/storage.ts";
import { importOrFetch } from "./importOrFetch.ts";

export type PluralEntry = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };

export type Entry = string | PluralEntry;

export type Dictionary = Readonly<Record<string, Entry>>;

export type Params = Readonly<Record<string, string | number>>;

type LocaleSpec = {
  name: string;
  short: string;
  load: () => Promise<Dictionary>;
  day: Intl.DateTimeFormatOptions;
  /** The starts of the browser's tags that mean this language; the longest one that fits a tag wins (R9596000). */
  matches: readonly string[];
  /** R9596000: not finished, so nothing offers, matches, switches to or stores it. */
  hidden?: true;
};

/** R9596000: a language read from its data alone (languages.ts); an `import()`, so an English bundle carries none. */
function fromData(tag: Locale): () => Promise<Dictionary> {
  return () => import("./languages.ts").then((mod) => mod.loadLanguage(tag));
}

/** R9564000: asked for again by its address once its `import()` has failed; the glob keeps `?url` from the scripts run under `tsx`. */
const chineseDictionary = importOrFetch<Dictionary>(
  async () => (await import("./zh-CN.json", { with: { type: "json" } })).default,
  () => import.meta.glob<string>("./zh-CN.json", { query: "?url", import: "default", eager: true })["./zh-CN.json"] ?? "",
);

/** Every language there is, in the order the picker lists those that are not hidden. */
export const LOCALES = {
  en: { name: "English", short: "EN", load: () => Promise.resolve({}), day: { dateStyle: "medium" }, matches: ["en"] },
  "zh-CN": {
    name: "简体中文",
    short: "中文",
    // #4180, R711000: the card tables arrive with the dictionary, so the first paint is already Chinese; a dynamic `import()` keeps
    // `i18n ↔ chinese` acyclic (`chinese.ts` value-imports `getLocale`/`isZhCn` from here).
    load: async () => {
      const [dictionary] = await Promise.all([
        chineseDictionary(),
        import("../cards/chinese.ts").then((mod) => mod.loadCardTables()),
      ]);
      return dictionary;
    },
    day: { year: "numeric", month: "long", day: "numeric" },
    matches: ["zh"],
  },
  es: { name: "Español", short: "ES", load: fromData("es"), day: { dateStyle: "medium" }, matches: ["es"] },
  "pt-BR": { name: "Português (Brasil)", short: "PT", load: fromData("pt-BR"), day: { dateStyle: "medium" }, matches: ["pt"], hidden: true },
  id: { name: "Bahasa Indonesia", short: "ID", load: fromData("id"), day: { dateStyle: "medium" }, matches: ["id", "in"], hidden: true },
  "zh-TW": {
    name: "繁體中文",
    short: "繁中",
    load: fromData("zh-TW"),
    day: { year: "numeric", month: "long", day: "numeric" },
    matches: ["zh-tw", "zh-hk", "zh-mo", "zh-hant"],
    hidden: true,
  },
  ko: { name: "한국어", short: "한국어", load: fromData("ko"), day: { dateStyle: "medium" }, matches: ["ko"], hidden: true },
  th: { name: "ไทย", short: "ไทย", load: fromData("th"), day: { dateStyle: "medium" }, matches: ["th"], hidden: true },
  vi: { name: "Tiếng Việt", short: "VI", load: fromData("vi"), day: { dateStyle: "medium" }, matches: ["vi"], hidden: true },
  tr: { name: "Türkçe", short: "TR", load: fromData("tr"), day: { dateStyle: "medium" }, matches: ["tr"], hidden: true },
  fr: { name: "Français", short: "FR", load: fromData("fr"), day: { dateStyle: "medium" }, matches: ["fr"], hidden: true },
} as const satisfies Record<Locale, LocaleSpec>;

/** The tags `crates/shared`'s faces and game log are drawn in. */
export type Locale = FaceLocale;

export const DEFAULT_LOCALE: Locale = "en";

export const LOCALE_STORAGE_KEY = "jackioh.locale";

export const LOCALE_VISITS_STORAGE_KEY = "jackioh.locale.settledVisits";

/** Boots with no language change after which the device has settled and the language button leaves (R1916000). */
export const LANGUAGE_SETTLED_VISITS = 3;

function specOf(tag: Locale): LocaleSpec {
  return LOCALES[tag];
}

/** Every language a reader may pick, in the picker's order (R9596000, R9598000). */
export const SHOWN_LOCALES: readonly Locale[] = (Object.keys(LOCALES) as Locale[]).filter((tag) => specOf(tag).hidden !== true);

/** The shown language `raw` names; a hidden one, stored by an older build or by hand, is none. */
export function parseLocale(raw: unknown): Locale | null {
  return SHOWN_LOCALES.find((tag) => tag === raw) ?? null;
}

/** The first of the browser's `languages` that one of `offered` reads. */
export function bestLocale(languages: readonly string[], offered: readonly Locale[] = SHOWN_LOCALES): Locale {
  for (const language of languages) {
    const lower = language.toLowerCase();
    let best: Locale | null = null;
    let longest = 0;
    for (const tag of offered) {
      for (const start of specOf(tag).matches) {
        if (start.length > longest && (lower === start || lower.startsWith(`${start}-`))) {
          best = tag;
          longest = start.length;
        }
      }
    }
    if (best !== null) return best;
  }
  return DEFAULT_LOCALE;
}

type Pattern = {
  key: string;
  names: readonly string[];
  regex: RegExp;
  literal: number;
  /** Whether the key has too few words of its own for a value that is neither a number nor in the language's words. */
  narrow: boolean;
};

type State = {
  locale: Locale;
  dictionary: Dictionary;
  patterns: readonly Pattern[] | null;
  /** The words found for an English sentence, null where the language has none. */
  seen: Map<string, string | null>;
  said: Map<string, Said>;
};

/** R9596000: what a text `t()` gave says in English, and whether it is a sentence the language has no words for. */
type Said = { english: string; missing: boolean };

function stateFor(locale: Locale, dictionary: Dictionary): State {
  return { locale, dictionary, patterns: null, seen: new Map(), said: new Map() };
}

let state: State = stateFor(DEFAULT_LOCALE, {});
let latest = 0;
/** R9564000: the language a start asked for, until it is in force or anything is chosen, here or in another tab. */
let owed: Locale | null = null;
/** R9600000: a language was chosen since the page opened: a switch that happened, settings' reset, or another tab's. */
let chosenHere = false;
const listeners = new Set<() => void>();
/** Whether this boot found the device settled (R1916000); a language change clears it. */
let settled = false;

const TOKEN = /\{(\w+)\}/g;

/** The fewest words of its own a `{name}` key needs for its tokens to stand for any words of a finished sentence. */
const MIN_PATTERN_WORDS = 2;

/** The translation memo keeps only the most recent entries; a dropped one is recomputed on its next use. */
export const SEEN_TRANSLATIONS_MAX = 500;

/**
 * R10100000: the reader's words for a card's English name ("Radiant " before it or not) or a keyword with its number, which a finished
 * sentence holds; null for any other text, undefined while the names are not there yet. `cards/chinese.ts` imports this module, so it
 * hands the lookup in.
 */
export type NameLookup = (english: string) => string | null | undefined;

let nameLookup: NameLookup = () => undefined;
/** The same for a text a card prints, a whole face or a line of one: a rest-of-game badge is its card's own words. */
let printedLookup: NameLookup = () => undefined;
/** How often the names were asked for before they were there: a miss found that way is not kept. */
let askedEarly = 0;

export function lookUpNamesWith(lookup: NameLookup, printed: NameLookup): void {
  nameLookup = lookup;
  printedLookup = printed;
}

function nameIn(english: string): string | null {
  const own = nameLookup(english);
  if (own === undefined) askedEarly += 1;
  return own ?? null;
}

/** What stands between two sentences or lines of a card's text. */
const SEVERAL = /\. |\n/u;

/** A card's text is a sentence, so one without a stop is not asked for, nor counted as asked early. */
function printedIn(english: string): string | null {
  if (!english.includes(".")) return null;
  const own = printedLookup(english);
  if (own === undefined) askedEarly += 1;
  return own ?? null;
}

/** "3", "+2", "1,000" or "0.5". */
const NUMBER = /^[-+]?\d[\d.,]*$/u;

function escapeRegex(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function isEnclosed(key: string): boolean {
  return [...key.matchAll(TOKEN)].every((match) => key[match.index - 1] === "(" && key[match.index + match[0].length] === ")");
}

function patternsOf(dictionary: Dictionary): Pattern[] {
  const patterns: Pattern[] = [];
  for (const key of Object.keys(dictionary)) {
    const names: string[] = [];
    // A key with one word of its own ("{n} cards", "Cast: {name}") would half-translate any sentence that ends the same way, so
    // each value has to be a number or known to the language, unless each is in parentheses.
    const own = wordCount(key.replace(TOKEN, " "));
    let source = "";
    let last = 0;
    for (const match of key.matchAll(TOKEN)) {
      const end = match.index + match[0].length;
      const inParentheses = key[match.index - 1] === "(" && key[end] === ")";
      source += escapeRegex(key.slice(last, match.index)) + (inParentheses ? "([^()]+?)" : "(.+?)");
      names.push(match[1] ?? "");
      last = end;
    }
    if (names.length > 0 && own > 0) {
      const regex = new RegExp(`^${source}${escapeRegex(key.slice(last))}$`, "s");
      patterns.push({ key, names, regex, literal: key.replace(TOKEN, "").length, narrow: own < MIN_PATTERN_WORDS && !isEnclosed(key) });
    }
  }
  // The most specific key first, before a shorter key that would also match the same sentence.
  return patterns.sort((a, b) => b.literal - a.literal);
}

function fill(text: string, params: Params): string {
  return text.replace(TOKEN, (token, name: string) => (Object.hasOwn(params, name) ? String(params[name]) : token));
}

/**
 * One `Intl` object per locale (and options shape), kept for the life of the page (#7653): building one
 * is the slow part of formatting, and a stats page prints thousands of values through a handful of shapes.
 * The few shapes the client passes bound the key space, so nothing is evicted. A host that swaps the
 * `Intl` constructor (a test's recording subclass) gets a fresh cache, as `mediaQuery.ts` does for `matchMedia`.
 */
class FormatterCache<T extends object> {
  private readonly kept = new Map<string, T>();
  private keptFrom: unknown = null;

  private readonly host: () => unknown;

  constructor(host: () => unknown) {
    this.host = host;
  }

  /** The object kept under `key`, else the one `build` makes; a null `key` (an options value of no plain shape) builds fresh each time. */
  get(key: string | null, build: () => T): T {
    if (key === null) return build();
    const host = this.host();
    if (this.keptFrom !== host) {
      this.kept.clear();
      this.keptFrom = host;
    }
    const known = this.kept.get(key);
    if (known !== undefined) return known;
    const made = build();
    this.kept.set(key, made);
    return made;
  }
}

const pluralRules = new FormatterCache<Intl.PluralRules>(() => Intl.PluralRules);
const numberFormats = new FormatterCache<Intl.NumberFormat>(() => Intl.NumberFormat);
const dayFormats = new FormatterCache<Intl.DateTimeFormat>(() => Intl.DateTimeFormat);
const dateTimeFormats = new FormatterCache<Intl.DateTimeFormat>(() => Intl.DateTimeFormat);
const monthFormats = new FormatterCache<Intl.DateTimeFormat>(() => Intl.DateTimeFormat);
const listFormats = new FormatterCache<Intl.ListFormat>(() => Intl.ListFormat);
const collators = new FormatterCache<Intl.Collator>(() => Intl.Collator);

/** The locale and options as one key, entries sorted so `{a, b}` and `{b, a}` share an object; null when a value is not a plain string, number, boolean or null. */
function formatKey(locale: string | undefined, options: object | undefined): string | null {
  const entries: [string, unknown][] = [];
  for (const [name, value] of Object.entries(options ?? {})) {
    if (value === undefined) continue;
    if (value !== null && typeof value !== "string" && typeof value !== "number" && typeof value !== "boolean") return null;
    entries.push([name, value]);
  }
  entries.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  return JSON.stringify([locale ?? null, entries]);
}

function numberFormat(options: Intl.NumberFormatOptions | undefined): Intl.NumberFormat {
  const tag = formatTag();
  return numberFormats.get(formatKey(tag, options), () => new Intl.NumberFormat(tag, options));
}

/** A number that separates every group and its decimals, to learn a language's separators from. */
const SEPARATED_NUMBER = 12345.6;

/** The number a sentence's value is: as given, or as `formatNumber` wrote it ("1.000" is a thousand in Spanish); NaN when none. */
function numberIn(value: string | number | undefined, locale: Locale): number {
  if (typeof value !== "string") return value ?? Number.NaN;
  let digits = value.trim();
  const tag = locale === DEFAULT_LOCALE ? undefined : locale;
  for (const part of numberFormats.get(formatKey(tag, undefined), () => new Intl.NumberFormat(tag)).formatToParts(SEPARATED_NUMBER)) {
    if (part.type === "group") digits = digits.replaceAll(part.value, "");
    if (part.type === "decimal") digits = digits.replace(part.value, ".");
  }
  return digits === "" ? Number.NaN : Number(digits);
}

/** What a plural entry counts: `count`, or the only number the sentence holds when it names it otherwise (R9596000). */
function countIn(params: Params | undefined, locale: Locale): number {
  if (params === undefined) return Number.NaN;
  if (Object.hasOwn(params, "count")) return numberIn(params["count"], locale);
  const numbers = Object.values(params)
    .map((value) => numberIn(value, locale))
    .filter((value) => !Number.isNaN(value));
  return numbers.length === 1 ? (numbers[0] ?? Number.NaN) : Number.NaN;
}

export function words(entry: Entry, locale: Locale, params: Params | undefined): string {
  if (typeof entry === "string") return entry;
  const rules = pluralRules.get(locale, () => new Intl.PluralRules(locale));
  return entry[rules.select(countIn(params, locale))] ?? entry.other;
}

const WORD = /\p{L}+/gu;

/** The fewest words a value holds to be a sentence of its own, as `crates/shared/src/face/words.rs` has it. */
const SENTENCE_WORDS = 2;

function wordCount(text: string): number {
  return (text.match(WORD) ?? []).length;
}

/** Whether a sentence with a part in English is English whole (R9596000). Chinese keeps the reading it always had. */
function keepsWhole(): boolean {
  return state.locale !== DEFAULT_LOCALE && state.locale !== "zh-CN";
}

function keep<T>(memo: Map<string, T>, key: string, value: T): void {
  memo.delete(key);
  if (memo.size >= SEEN_TRANSLATIONS_MAX) {
    // `Map` iterates in insertion order, so this drops the oldest entry.
    const oldest = memo.keys().next();
    if (!oldest.done) memo.delete(oldest.value);
  }
  memo.set(key, value);
}

/**
 * R9596000: remembers what `text` says, so that the sentence it is put into can tell a part with no words from a name the client was
 * given: a username, a deck's or a card's name never came from `t()`, so it is in no `said`.
 */
function noted(text: string, english: string, missing: boolean): string {
  if (missing || text !== english) keep(state.said, text, { english, missing });
  else state.said.delete(text);
  return text;
}

function inEnglish(text: string): string {
  return state.said.get(text)?.english ?? text;
}

function isMissing(text: string): boolean {
  return state.said.get(text)?.missing === true;
}

/** R9596000: `english` filled from `params`, English whole where it or a value `t()` gave has no words. */
function composed(english: string, entry: Entry | undefined, params: Params): string {
  const values = Object.values(params).filter((value) => typeof value === "string");
  const whole = fill(english, Object.fromEntries(Object.entries(params).map(([name, value]) => [name, typeof value === "string" ? inEnglish(value) : value])));
  // A key of tokens and signs alone ("{count} × {pack}") reads the same in every language.
  const unworded = entry === undefined && wordCount(english.replace(TOKEN, " ")) > 0;
  if (unworded || values.some(isMissing)) return noted(whole, whole, values.some(isMissing) || wordCount(whole) >= SENTENCE_WORDS);
  return noted(fill(entry === undefined ? english : words(entry, state.locale, params), params), whole, false);
}

/**
 * When a `{name}` key matches a complete English sentence, each value is looked up in turn, as the engine nests its sentences; a value is
 * shorter than its sentence, so the lookup ends. R10100000: a value may also be a card's name or a keyword. R9596000: a value that is a sentence with no words of its own leaves the whole in English.
 * A key whose every value is known goes before a longer one that leaves a value as it is, and so does a card's own text.
 */
function matched(english: string): string | null {
  // Several sentences are a card's text before they are any key's: no key is that long, and each would be tried on it.
  const printed = SEVERAL.test(english) ? printedIn(english) : null;
  if (printed !== null) return printed;
  state.patterns ??= patternsOf(state.dictionary);
  let partly: string | null | undefined;
  for (const pattern of state.patterns) {
    const found = pattern.regex.exec(english);
    if (found === null) continue;
    let read = valuesOf(pattern, found);
    if (read.unknown.length > 0 && pattern.names.length > 1) {
      // The text between two tokens may stand in a value too ("Plagiarized: Doomsday Clock: 20 damage"): the last place it stands is
      // read where every value is known so.
      const last = new RegExp(pattern.regex.source.replaceAll("+?)", "+)"), "s").exec(english);
      const other = last === null ? null : valuesOf(pattern, last);
      if (other !== null && other.unknown.length === 0) read = other;
    }
    if (pattern.narrow && read.unknown.length > 0) continue;
    const entry = state.dictionary[pattern.key];
    const whole = !keepsWhole() || read.unknown.every((value) => wordCount(value) < SENTENCE_WORDS);
    const own = entry === undefined || !whole ? null : fill(words(entry, state.locale, read.values), read.values);
    if (read.unknown.length === 0) return own;
    if (partly === undefined) partly = own;
  }
  return printedIn(english) ?? partly ?? null;
}

/** What a pattern's tokens stand for in the language's words, and the values that are neither a number nor known to it. */
function valuesOf(pattern: Pattern, found: RegExpExecArray): { values: Record<string, string>; unknown: string[] } {
  const values: Record<string, string> = {};
  const unknown: string[] = [];
  for (const [index, name] of pattern.names.entries()) {
    const value = found[index + 1] ?? "";
    const own = lookup(value) ?? nameIn(value);
    if (own === null && !NUMBER.test(value)) unknown.push(value);
    values[name] = own ?? value;
  }
  return { values, unknown };
}

/**
 * R9232000: `run` with `locale`'s words, the language in force put back after. For the build's Chinese static pages,
 * which load no dictionary of their own; no subscriber hears of it.
 */
export function inLanguage<T>(locale: Locale, dictionary: Dictionary, run: () => T): T {
  const held = state;
  state = stateFor(locale, dictionary);
  try {
    return run();
  } finally {
    state = held;
  }
}

/** The stop a language ends a sentence with, off a text whose English has none. */
const STOP = /[.。]$/u;

/**
 * A text of several sentences ("Draw 2 cards. Gain 3 Jade": a crafted Field Spell's Activate joins its effects so), each looked up on
 * its own; null unless every one has words. The last may lack the stop its entry has.
 */
function sentences(english: string): string | null {
  const parts = english.split(". ").map((part, at, all) => (at < all.length - 1 ? `${part}.` : part));
  if (parts.length < 2) return null;
  const said = parts.map((part) => lookup(part) ?? (part.endsWith(".") ? null : (lookup(`${part}.`)?.replace(STOP, "") ?? null)));
  return said.some((part) => part === null) ? null : said.join(state.locale === "zh-CN" ? "" : " ");
}

/** The language's words for a complete English sentence, null when it has none. */
function lookup(english: string): string | null {
  const entry = Object.hasOwn(state.dictionary, english) ? state.dictionary[english] : undefined;
  if (entry !== undefined) return words(entry, state.locale, undefined);
  if (state.locale === DEFAULT_LOCALE) return null;
  const seen = state.seen.get(english);
  if (seen !== undefined) return seen;
  const early = askedEarly;
  const found = matched(english) ?? sentences(english);
  if (askedEarly === early) keep(state.seen, english, found);
  return found;
}

/**
 * The chosen language's words for this exact English sentence, `{name}`s filled from `params`; English when the language has none.
 * A list of `t()`'s texts handed on as a value goes through `joined`, and a changed one through `reworded`, so that it stays known.
 */
export function t(english: string, params?: Params): string {
  if (params !== undefined) {
    const entry = Object.hasOwn(state.dictionary, english) ? state.dictionary[english] : undefined;
    if (keepsWhole()) return composed(english, entry, params);
    return fill(entry === undefined ? english : words(entry, state.locale, params), params);
  }
  const found = lookup(english);
  if (!keepsWhole()) return found ?? english;
  // Words `t()` already gave, looked up again: they stay what they were.
  if (found === null && state.said.has(english)) return english;
  return noted(found ?? english, english, found === null && wordCount(english) >= SENTENCE_WORDS);
}

/** `parts` as one text for a sentence to hold: English whole where one of them has no words (R9596000). */
export function joined(parts: readonly string[], separator: string): string {
  if (!keepsWhole()) return parts.join(separator);
  const whole = parts.map(inEnglish).join(inEnglish(separator));
  const missing = parts.some(isMissing);
  return noted(missing ? whole : parts.join(separator), whole, missing);
}

/** `text` after `change`, still known for what it says (R9596000). `change` is handed the language it writes. */
export function reworded(text: string, change: (text: string, locale: Locale) => string): string {
  const said = state.said.get(text);
  if (said === undefined) return change(text, state.locale);
  const whole = change(said.english, DEFAULT_LOCALE);
  return noted(said.missing ? whole : change(text, state.locale), whole, said.missing);
}

/** Sentences that read as one, such as a sentence and the link inside it: all in English where one of them has no words (R9596000). */
export function together(...sentences: readonly string[]): string[] {
  const own = sentences.map((english) => t(english));
  return own.some(isMissing) ? [...sentences] : own;
}

/** Texts `t()` already gave that read as one: all in English where one of them has no words (R9596000). */
export function alike(...texts: readonly string[]): string[] {
  return texts.some(isMissing) ? texts.map(inEnglish) : [...texts];
}

export function getLocale(): Locale {
  return state.locale;
}

export function isZhCn(): boolean {
  return state.locale === "zh-CN";
}

/**
 * R711000: a reader of Chinese in either script (#9607): a Traditional reader gets the easter egg line in
 * Traditional. Nothing else follows it: a Meditative-flagged card still prints Simplified for every reader
 * (R1301), and every other `isZhCn` gate keeps its behavior while the language is hidden.
 */
export function readsChinese(): boolean {
  return state.locale === "zh-CN" || state.locale === "zh-TW";
}

function notify(): void {
  for (const listener of [...listeners]) {
    try {
      listener();
    } catch {
      // A throwing subscriber must not stop the others from hearing the change.
    }
  }
}

/**
 * Another tab wrote this device's language (R6984000 blesses storage-event adoption for device
 * state): re-read the stored locale and, when it differs, load its dictionary through the timed
 * loader and switch, reusing the in-flight and failed-switch state. A null key is another tab's
 * `clear()` or reset, which this tab does not follow: that would mean re-deriving the browser's
 * pick, and only a stored change is followed.
 */
function onLocaleStorage(event: StorageEvent): void {
  // Any other string key is not ours; the visits key the changing tab writes right after the
  // locale is left alone in particular.
  if (typeof event.key === "string" && event.key !== LOCALE_STORAGE_KEY) return;
  const stored = readStored();
  if (stored === null) return;
  // R9564000: a choice ends a failed start's tries, one that names the language already shown too.
  endStartTries();
  chosenHere = true;
  // Already in force, or already loading it: no second load. Storage now holding the language in
  // force means storage and memory agree again (R6984000), so a refused persist is owed no more.
  if (stored === (localeSwitch.switching ?? state.locale)) {
    if (localeSwitch.switching === null && localeUnsaved) {
      localeUnsaved = false;
      notify();
    }
    return;
  }
  // `remember=false`: no persist, no visits restart, so the settled-visits count stays in the
  // tab where the change was made (R1916000). The `"switch"` wait reuses the timed loader, the busy
  // state and the failed state, and `latest` lets a later choice win. Never `setLocale` here:
  // it would write the key and restart the visits.
  void apply(stored, false, "switch").then((adopted) => {
    // A failed load keeps the old language and leaves the flag alone; a success means storage
    // and memory agree again (R6984000), so nothing refused is owed to storage.
    if (adopted !== stored || !localeUnsaved) return;
    localeUnsaved = false;
    notify();
  });
}

function hasWindow(): boolean {
  return typeof window !== "undefined";
}

export function subscribeLocale(listener: () => void): () => void {
  listeners.add(listener);
  // The DOM keeps one listener however many subscribe; it goes when the last one leaves.
  // `i18n.ts` also runs where there is no `window` (a worker), so listening is best-effort.
  if (hasWindow()) window.addEventListener("storage", onLocaleStorage);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && hasWindow()) window.removeEventListener("storage", onLocaleStorage);
  };
}

export function useLocale(): Locale {
  return useSyncExternalStore(subscribeLocale, getLocale, getLocale);
}

function parseVisits(raw: string | null): number {
  const visits = Number(raw);
  return Number.isSafeInteger(visits) && visits > 0 ? visits : 0;
}

function setSettled(next: boolean): void {
  if (settled === next) return;
  settled = next;
  notify();
}

/** Once per boot, before the first render (main.tsx): one more boot on this device's language. With storage unavailable it never settles, so the button is never lost (R1916000). */
export function countLocaleVisit(): void {
  const raw = getStoredRaw(LOCALE_VISITS_STORAGE_KEY);
  // `undefined` is storage that cannot be read: counting from nothing would start the count over.
  if (raw === undefined) {
    setSettled(false);
    return;
  }
  const visits = parseVisits(raw) + 1;
  if (!setStored(LOCALE_VISITS_STORAGE_KEY, String(visits))) {
    setSettled(false);
    return;
  }
  setSettled(visits >= LANGUAGE_SETTLED_VISITS);
}

function restartLocaleVisits(): void {
  // Storage that is unavailable counted nothing.
  setStored(LOCALE_VISITS_STORAGE_KEY, "0");
  setSettled(false);
}

export function isLocaleSettled(): boolean {
  return settled;
}

export function useLocaleSettled(): boolean {
  return useSyncExternalStore(subscribeLocale, isLocaleSettled, isLocaleSettled);
}

function readStored(): Locale | null {
  return parseLocale(getStored(LOCALE_STORAGE_KEY));
}

/**
 * R6984000: whether the last language persist was refused, so the language in memory is newer
 * than storage's. A kept persist clears it.
 */
let localeUnsaved = false;

function persist(locale: Locale): boolean {
  // Storage that is unavailable or full: the choice still holds for this page.
  // R6984000: the refusal is remembered, so the button that was pressed can say so.
  localeUnsaved = !setStored(LOCALE_STORAGE_KEY, locale);
  return !localeUnsaved;
}

/** R6984000: whether the device refused to keep the in-memory language. */
export function isLocaleUnsaved(): boolean {
  return localeUnsaved;
}

/**
 * R6984000: keeps the in-memory language (and the visits count its change restarted) again;
 * true when storage kept them, so a refused write's Try again clears the notice, and false
 * with storage still refusing. The dictionary is already loaded, so nothing is re-read.
 */
export function retryLocalePersist(): boolean {
  if (!localeUnsaved) return true;
  localeUnsaved = !setStored(LOCALE_STORAGE_KEY, state.locale);
  setStored(LOCALE_VISITS_STORAGE_KEY, "0");
  if (!localeUnsaved) notify();
  return !localeUnsaved;
}

/** R7681000: how long a language switch waits for its dictionary before it answers that the switch did not happen. */
export const LOCALE_LOAD_TIMEOUT_MS = 8000;

/** R7681000: the switch in flight and the last one that did not happen, as target languages; the sentences are worded when drawn. */
export type LocaleSwitch = Readonly<{ switching: Locale | null; failed: Locale | null }>;

const IDLE_SWITCH: LocaleSwitch = { switching: null, failed: null };

let localeSwitch: LocaleSwitch = IDLE_SWITCH;

function setSwitch(next: LocaleSwitch): void {
  if (localeSwitch.switching === next.switching && localeSwitch.failed === next.failed) return;
  localeSwitch = next;
  notify();
}

/** R7681000: the language switch's busy and failed state, read synchronously. */
export function getLocaleSwitch(): LocaleSwitch {
  return localeSwitch;
}

export function useLocaleSwitch(): LocaleSwitch {
  return useSyncExternalStore(subscribeLocale, getLocaleSwitch, getLocaleSwitch);
}

class LocaleLoadTimeout extends Error {}

/** The dictionary of `locale`, or a rejection once `LOCALE_LOAD_TIMEOUT_MS` passes; a chunk landing after that is dropped. */
function loadWithin(locale: Locale): Promise<Dictionary> {
  return new Promise<Dictionary>((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new LocaleLoadTimeout());
    }, LOCALE_LOAD_TIMEOUT_MS);
    specOf(locale)
      .load()
      .then(resolve, reject)
      .finally(() => {
        clearTimeout(timer);
      });
  });
}

/**
 * How a load is waited for. A start waits as long as it takes and says nothing; a switch is busy, gives up at
 * `LOCALE_LOAD_TIMEOUT_MS` and says so (R7681000); a later try of a failed start gives up then too, and is silent (R9564000).
 */
type Wait = "start" | "switch" | "try";

/** Loads `locale` and makes it the language. */
async function apply(locale: Locale, remember: boolean, wait: Wait): Promise<Locale> {
  if (!SHOWN_LOCALES.includes(locale)) return state.locale;
  const mine = ++latest;
  setSwitch(wait === "switch" ? { switching: locale, failed: null } : IDLE_SWITCH);
  let dictionary: Dictionary;
  try {
    dictionary = await (wait === "start" ? specOf(locale).load() : loadWithin(locale));
  } catch {
    // The dictionary's chunk did not arrive (offline, or too late): the language stays as it was, and a switch says so.
    if (wait === "switch" && mine === latest) setSwitch({ switching: null, failed: locale });
    return state.locale;
  }
  // A later choice made while this one loaded has the last word: for a try, one that named the language already shown too.
  if (mine !== latest || (wait === "try" && owed !== locale)) return state.locale;
  state = stateFor(locale, dictionary);
  owed = null;
  if (remember) {
    persist(locale);
    restartLocaleVisits();
    chosenHere = true;
  }
  try {
    document.documentElement.lang = locale;
  } catch {
    // No document (a worker): nothing to set.
  }
  localeSwitch = IDLE_SWITCH;
  notify();
  return locale;
}

/** R9564000: a choice was made, so the start's language is owed no more; the subscribers hear of it. */
function endStartTries(): void {
  if (owed === null) return;
  owed = null;
  notify();
}

/** R9600000: whether a language has been chosen since the page opened, which takes the offer away. */
export function isLocaleChosenHere(): boolean {
  return chosenHere;
}

/** R9564000: whether the start's language has still not arrived and nothing has been chosen since. */
export function isStartLocaleOwed(): boolean {
  return owed !== null;
}

/**
 * R9564000: one silent try for a start's language that did not load: nothing is written, the visit count stays
 * and no switch is busy or failed. It asks for nothing once anything has been chosen.
 */
export async function retryStartLocale(): Promise<void> {
  if (owed !== null) await apply(owed, false, "try");
}

/** Resolves to the language now in force: `locale` when the switch happened, else the one kept (R7681000). */
export function setLocale(locale: Locale): Promise<Locale> {
  endStartTries();
  return apply(locale, true, "switch");
}

function browserLanguages(): readonly string[] {
  try {
    return navigator.languages.length > 0 ? navigator.languages : [navigator.language];
  } catch {
    // No navigator: English.
    return [];
  }
}

/** The device's choice, else the best match of `navigator.languages`, else English. */
function deviceLocale(): Locale {
  return readStored() ?? bestLocale(browserLanguages());
}

/**
 * R9600000: whether the country may suggest a language: nothing chosen on this device or this page, the browser's list
 * reading English or none of `offered`, and English what the page asked for and shows, with no other language still owed
 * (an address's or a device's that did not load shows English too, R9564000).
 */
export function isLocaleOfferDue(offered: readonly Locale[] = SHOWN_LOCALES): boolean {
  return (
    !chosenHere &&
    readStored() === null &&
    bestLocale(browserLanguages(), offered) === DEFAULT_LOCALE &&
    state.locale === DEFAULT_LOCALE &&
    owed === null
  );
}

/**
 * Before the first render: the address's language (R9232000, never saved), else `deviceLocale()`; resolves once the
 * dictionary is in, or has failed to load, which leaves it owed (R9564000).
 */
export function initLocale(address?: Locale): Promise<Locale> {
  const locale = address ?? deviceLocale();
  owed = locale;
  return apply(locale, false, "start");
}

/**
 * Forgets this device's choice, back to what a first visit picks, and starts the count again (R1916000): the settings
 * panel's reset. A choice, so a load of it that fails is not tried again (R9564000).
 */
export function resetLocale(): Promise<Locale> {
  removeStored(LOCALE_STORAGE_KEY);
  // R6984000: the reset drops the pending choice too, so nothing refused is owed to storage.
  localeUnsaved = false;
  restartLocaleVisits();
  endStartTries();
  chosenHere = true;
  return apply(deviceLocale(), false, "start");
}

/** `text` opening with a capital, by the reader's own letters (a Turkish "i" opens as "İ"). */
export function openingCapital(text: string): string {
  return reworded(text, (own, locale) => {
    const first = [...own][0] ?? "";
    return first.toLocaleUpperCase(locale) + own.slice(first.length);
  });
}

/** `text` opening with a small letter, by the reader's own letters. */
export function openingSmall(text: string): string {
  return reworded(text, (own, locale) => {
    const first = [...own][0] ?? "";
    return first.toLocaleLowerCase(locale) + own.slice(first.length);
  });
}

/** The language tag numbers and moments are written in: the reader's, or for English the browser's own. */
function formatTag(): string | undefined {
  return state.locale === DEFAULT_LOCALE ? undefined : state.locale;
}

/**
 * R711000: compares card and cosmetic names in `locale`, or for English in the browser's own order, ignoring case and
 * accents. A sort takes it once: `localeCompare` with options sets its rules up again at every comparison (#8947).
 */
export function nameCollator(locale: Locale = getLocale()): Intl.Collator {
  const tag = locale === DEFAULT_LOCALE ? undefined : locale;
  const options: Intl.CollatorOptions = { sensitivity: "base" };
  return collators.get(formatKey(tag, options), () => new Intl.Collator(tag, options));
}

export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return numberFormat(options).format(value);
}

const SECONDS_OPTIONS: Intl.NumberFormatOptions = { style: "unit", unit: "second", unitDisplay: "narrow", useGrouping: false };

export function formatSeconds(seconds: number): string {
  return numberFormat(SECONDS_OPTIONS).format(seconds);
}

/** The fields `Date#toLocaleString` takes as a choice of what to show: with none of them set it shows the whole date and time. */
const MOMENT_FIELDS = [
  "weekday",
  "year",
  "month",
  "day",
  "dayPeriod",
  "hour",
  "minute",
  "second",
  "fractionalSecondDigits",
  "dateStyle",
  "timeStyle",
] as const;

const WHOLE_MOMENT: Intl.DateTimeFormatOptions = {
  year: "numeric",
  month: "numeric",
  day: "numeric",
  hour: "numeric",
  minute: "numeric",
  second: "numeric",
};

/** `toLocaleString`'s own defaulting, which `new Intl.DateTimeFormat` lacks (it defaults to the date alone). */
function momentOptions(options: Intl.DateTimeFormatOptions | undefined): Intl.DateTimeFormatOptions {
  if (options !== undefined && MOMENT_FIELDS.some((field) => options[field] !== undefined)) return options;
  return { ...WHOLE_MOMENT, ...options };
}

/** A moment (epoch ms, or a Date) as the reader's date and time. */
export function formatDateTime(at: Date | number, options?: Intl.DateTimeFormatOptions): string {
  const moment = new Date(at);
  if (Number.isNaN(moment.getTime())) return "Invalid Date";
  const tag = formatTag();
  const shape = momentOptions(options);
  return dateTimeFormats.get(formatKey(tag, shape), () => new Intl.DateTimeFormat(tag, shape)).format(moment);
}

/** `items` as one phrase in the reader's language ("a, b and c"). */
export function formatList(items: readonly string[]): string {
  const options: Intl.ListFormatOptions = { type: "conjunction" };
  const listed = (locale: Locale, parts: readonly string[]): string =>
    listFormats.get(formatKey(locale, options), () => new Intl.ListFormat(locale, options)).format(parts);
  if (!keepsWhole()) return listed(state.locale, items);
  const whole = listed(DEFAULT_LOCALE, items.map(inEnglish));
  const missing = items.some(isMissing);
  return noted(missing ? whole : listed(state.locale, items), whole, missing);
}

/** Any day in a month gives its name; the 1st, at noon UTC, is in that month everywhere it is read as UTC. */
const MONTH_NAME_DAY = 1;
const MONTH_NAME_HOUR_UTC = 12;
const MONTH_NAME_YEAR = 2000;

/** The name of calendar month `month` (1 to 12) in `locale`, written out in full. */
export function formatMonthName(month: number, locale: string): string {
  const options: Intl.DateTimeFormatOptions = { month: "long", timeZone: "UTC" };
  return monthFormats
    .get(formatKey(locale, options), () => new Intl.DateTimeFormat(locale, options))
    .format(Date.UTC(MONTH_NAME_YEAR, month - 1, MONTH_NAME_DAY, MONTH_NAME_HOUR_UTC));
}

/** A calendar day (`YYYY-MM-DD`) as the reader writes dates, read as UTC so it never shifts; text that is no date comes back unchanged. */
export function formatDay(iso: string): string {
  const at = new Date(`${iso}T00:00:00Z`);
  if (Number.isNaN(at.getTime())) return iso;
  const options: Intl.DateTimeFormatOptions = { ...specOf(state.locale).day, timeZone: "UTC" };
  const tag = formatTag();
  return dayFormats.get(formatKey(tag, options), () => new Intl.DateTimeFormat(tag, options)).format(at);
}

/** Test-only: how many entries the translation memo currently holds (#7641). */
export function seenTranslationCountForTests(): number {
  return state.seen.size;
}

/** Test-only: `locale` in force with `dictionary`, a hidden language included, with nothing loaded or stored (R9598000). */
export function setLocaleForTests(locale: Locale, dictionary: Dictionary): void {
  latest++;
  state = stateFor(locale, dictionary);
  document.documentElement.lang = locale;
  notify();
}

export function resetLocaleForTests(): void {
  // Releases a boot's tries, timer and wake, before its subscriber is dropped.
  endStartTries();
  latest++;
  localeSwitch = IDLE_SWITCH;
  state = stateFor(DEFAULT_LOCALE, {});
  listeners.clear();
  if (hasWindow()) window.removeEventListener("storage", onLocaleStorage);
  localeUnsaved = false;
  settled = false;
  chosenHere = false;
  try {
    window.localStorage.removeItem(LOCALE_STORAGE_KEY);
    window.localStorage.removeItem(LOCALE_VISITS_STORAGE_KEY);
    document.documentElement.lang = DEFAULT_LOCALE;
  } catch {
    // Nothing to reset.
  }
}
