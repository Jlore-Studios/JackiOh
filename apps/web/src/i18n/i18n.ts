// The client's reader language (#711, R711000): which of LOCALES the screens are written in, and the lookup every
// user-visible sentence goes through. Presentation only (rule 7): no rule reads it, and nothing about it reaches the engine, the wire or the server.
// The English stays inline in `t()` and reads as itself where the language has no entry. The engine's and the server's English arrives complete
// from Rust, so a key holding `{name}` tokens also matches a filled-in sentence. A language is one `<tag>.json`, its card tables and one line of
// LOCALES, loaded on demand. Only the language button writes the choice down, never the browser's pick. The button stays until the device settles (R1916000).
// Never call `t()` at module scope: it would freeze the language the module loaded in.

import { useSyncExternalStore } from "react";
import { getStored, removeStored, setStored } from "../net/storage.ts";

export type PluralEntry = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };

export type Entry = string | PluralEntry;

export type Dictionary = Readonly<Record<string, Entry>>;

export type Params = Readonly<Record<string, string | number>>;

type LocaleSpec = {
  name: string;
  short: string;
  load: () => Promise<Dictionary>;
  day?: Intl.DateTimeFormatOptions;
};

/** Every language the client reads, in the order the button cycles them. */
export const LOCALES = {
  en: { name: "English", short: "EN", load: () => Promise.resolve({}) },
  "zh-CN": {
    name: "简体中文",
    short: "中文",
    // #4180, R711000: the card tables arrive with the dictionary, so the first paint is already Chinese; a dynamic `import()` keeps
    // `i18n ↔ chinese` acyclic (`chinese.ts` value-imports `getLocale`/`isZhCn` from here).
    load: async () => {
      const [dictionary] = await Promise.all([
        import("./zh-CN.json", { with: { type: "json" } }),
        import("../cards/chinese.ts").then((mod) => mod.loadCardTables()),
      ]);
      return dictionary.default;
    },
    day: { year: "numeric", month: "long", day: "numeric" },
  },
} as const satisfies Record<string, LocaleSpec>;

export type Locale = keyof typeof LOCALES;

export const DEFAULT_LOCALE: Locale = "en";

export const LOCALE_STORAGE_KEY = "jackioh.locale";

export const LOCALE_VISITS_STORAGE_KEY = "jackioh.locale.settledVisits";

/** Boots with no language change after which the device has settled and the language button leaves (R1916000). */
export const LANGUAGE_SETTLED_VISITS = 3;

const LOCALE_TAGS = Object.keys(LOCALES) as Locale[];

export function parseLocale(raw: unknown): Locale | null {
  return LOCALE_TAGS.find((tag) => tag === raw) ?? null;
}

export function bestLocale(languages: readonly string[]): Locale {
  for (const language of languages) {
    const lower = language.toLowerCase();
    const exact = LOCALE_TAGS.find((tag) => tag.toLowerCase() === lower);
    if (exact !== undefined) return exact;
    const primary = lower.split("-")[0];
    const near = LOCALE_TAGS.find((tag) => tag.toLowerCase().split("-")[0] === primary);
    if (near !== undefined) return near;
  }
  return DEFAULT_LOCALE;
}

type Pattern = { key: string; names: readonly string[]; regex: RegExp; literal: number };

type State = {
  locale: Locale;
  dictionary: Dictionary;
  patterns: readonly Pattern[] | null;
  seen: Map<string, string>;
};

function stateFor(locale: Locale, dictionary: Dictionary): State {
  return { locale, dictionary, patterns: null, seen: new Map() };
}

let state: State = stateFor(DEFAULT_LOCALE, {});
let latest = 0;
const listeners = new Set<() => void>();
/** Whether this boot found the device settled (R1916000); a language change clears it. */
let settled = false;

const TOKEN = /\{(\w+)\}/g;

/** The fewest words of its own a `{name}` key needs to match a finished sentence. */
const MIN_PATTERN_WORDS = 2;

/** The translation memo keeps only the most recent entries; a dropped one is recomputed on its next use. */
export const SEEN_TRANSLATIONS_MAX = 500;

function escapeRegex(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function patternsOf(dictionary: Dictionary): Pattern[] {
  const patterns: Pattern[] = [];
  for (const key of Object.keys(dictionary)) {
    const names: string[] = [];
    let source = "";
    let last = 0;
    let enclosed = true;
    for (const match of key.matchAll(TOKEN)) {
      const end = match.index + match[0].length;
      const inParentheses = key[match.index - 1] === "(" && key[end] === ")";
      enclosed &&= inParentheses;
      source += escapeRegex(key.slice(last, match.index)) + (inParentheses ? "([^()]+?)" : "(.+?)");
      names.push(match[1] ?? "");
      last = end;
    }
    // A key with fewer than two words of its own ("{n} cards") would half-translate any sentence that
    // ends the same way, so it answers only its own calls, unless each of its tokens is in parentheses.
    const own = (key.replace(TOKEN, " ").match(/\p{L}+/gu) ?? []).length;
    if (names.length > 0 && (own >= MIN_PATTERN_WORDS || (enclosed && own > 0))) {
      const regex = new RegExp(`^${source}${escapeRegex(key.slice(last))}$`, "s");
      patterns.push({ key, names, regex, literal: key.replace(TOKEN, "").length });
    }
  }
  // The most specific key first, before a shorter key that would also match the same sentence.
  return patterns.sort((a, b) => b.literal - a.literal);
}

function fill(text: string, params: Params): string {
  return text.replace(TOKEN, (token, name: string) => (Object.hasOwn(params, name) ? String(params[name]) : token));
}

export function words(entry: Entry, locale: Locale, params: Params | undefined): string {
  if (typeof entry === "string") return entry;
  return entry[new Intl.PluralRules(locale).select(Number(params?.["count"]))] ?? entry.other;
}

/** When a `{name}` key matches a complete English sentence, each value is looked up in turn, as the engine nests its sentences; a value is shorter than its sentence, so the lookup ends. */
function matched(english: string): string | null {
  state.patterns ??= patternsOf(state.dictionary);
  for (const pattern of state.patterns) {
    const found = pattern.regex.exec(english);
    if (found === null) continue;
    const values: Record<string, string> = {};
    pattern.names.forEach((name, index) => {
      values[name] = t(found[index + 1] ?? "");
    });
    const entry = state.dictionary[pattern.key];
    return entry === undefined ? null : fill(words(entry, state.locale, values), values);
  }
  return null;
}

/** The chosen language's words for this exact English sentence, `{name}`s filled from `params`; English when the language has none. */
export function t(english: string, params?: Params): string {
  const { dictionary } = state;
  if (Object.hasOwn(dictionary, english)) {
    const entry = dictionary[english];
    if (entry !== undefined) {
      const text = words(entry, state.locale, params);
      return params === undefined ? text : fill(text, params);
    }
  }
  if (params !== undefined) return fill(english, params);
  if (state.locale === DEFAULT_LOCALE) return english;
  const seen = state.seen.get(english);
  if (seen !== undefined) return seen;
  const found = matched(english) ?? english;
  if (state.seen.size >= SEEN_TRANSLATIONS_MAX) {
    // `Map` iterates in insertion order, so this drops the oldest entry.
    const oldest = state.seen.keys().next();
    if (!oldest.done) state.seen.delete(oldest.value);
  }
  state.seen.set(english, found);
  return found;
}

export function getLocale(): Locale {
  return state.locale;
}

export function isZhCn(): boolean {
  return state.locale === "zh-CN";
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

export function subscribeLocale(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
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
  let visits: number;
  try {
    visits = parseVisits(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)) + 1;
    window.localStorage.setItem(LOCALE_VISITS_STORAGE_KEY, String(visits));
  } catch {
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

async function apply(locale: Locale, remember: boolean): Promise<Locale> {
  const mine = ++latest;
  let dictionary: Dictionary;
  try {
    dictionary = await LOCALES[locale].load();
  } catch {
    // The dictionary's chunk did not arrive (offline): the language stays as it was.
    return state.locale;
  }
  // A later choice made while this one loaded has the last word.
  if (mine !== latest) return state.locale;
  state = stateFor(locale, dictionary);
  if (remember) {
    persist(locale);
    restartLocaleVisits();
  }
  try {
    document.documentElement.lang = locale;
  } catch {
    // No document (a worker): nothing to set.
  }
  notify();
  return locale;
}

export function setLocale(locale: Locale): Promise<Locale> {
  return apply(locale, true);
}

/** Before the first render: the device's choice, else the best match of `navigator.languages`, else English; resolves once the dictionary is in. */
export function initLocale(): Promise<Locale> {
  let languages: readonly string[] = [];
  try {
    languages = navigator.languages.length > 0 ? navigator.languages : [navigator.language];
  } catch {
    // No navigator: English.
  }
  return apply(readStored() ?? bestLocale(languages), false);
}

/** Forgets this device's choice, back to what a first visit picks, and starts the count again (R1916000): the settings panel's reset. */
export function resetLocale(): Promise<Locale> {
  removeStored(LOCALE_STORAGE_KEY);
  // R6984000: the reset drops the pending choice too, so nothing refused is owed to storage.
  localeUnsaved = false;
  restartLocaleVisits();
  return initLocale();
}

export function nextLocale(locale: Locale): Locale {
  return LOCALE_TAGS[(LOCALE_TAGS.indexOf(locale) + 1) % LOCALE_TAGS.length] ?? DEFAULT_LOCALE;
}

/** The language tag numbers and moments are written in: the reader's, or for English the browser's own. */
function formatTag(): string | undefined {
  return state.locale === DEFAULT_LOCALE ? undefined : state.locale;
}

export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(formatTag(), options).format(value);
}

export function formatSeconds(seconds: number): string {
  return new Intl.NumberFormat(formatTag(), { style: "unit", unit: "second", unitDisplay: "narrow", useGrouping: false }).format(seconds);
}

/** A moment (epoch ms, or a Date) as the reader's date and time. */
export function formatDateTime(at: Date | number, options?: Intl.DateTimeFormatOptions): string {
  return new Date(at).toLocaleString(formatTag(), options);
}

export function formatDay(iso: string): string {
  const spec: LocaleSpec = LOCALES[state.locale];
  const at = new Date(`${iso}T00:00:00Z`);
  if (spec.day === undefined || Number.isNaN(at.getTime())) return iso;
  return new Intl.DateTimeFormat(state.locale, { ...spec.day, timeZone: "UTC" }).format(at);
}

/** Test-only: how many entries the translation memo currently holds (#7641). */
export function seenTranslationCountForTests(): number {
  return state.seen.size;
}

export function resetLocaleForTests(): void {
  latest++;
  state = stateFor(DEFAULT_LOCALE, {});
  listeners.clear();
  localeUnsaved = false;
  settled = false;
  try {
    window.localStorage.removeItem(LOCALE_STORAGE_KEY);
    window.localStorage.removeItem(LOCALE_VISITS_STORAGE_KEY);
    document.documentElement.lang = DEFAULT_LOCALE;
  } catch {
    // Nothing to reset.
  }
}
