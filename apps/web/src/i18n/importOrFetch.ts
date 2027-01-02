// R9564000: a language's file that can be asked for again after its load failed. A browser may answer every later
// `import()` of a file that once failed from memory, without asking the network (Chrome 154 does; 159 asks again), so
// after a failure the same file is fetched from its own address instead: the build ships it both as a chunk and as JSON.
// The first such fetch to succeed is kept, so a later language switch does not download the dictionary again. JSON of the
// wrong shape is a failure too.

import { fetchWithTimeout, readArriving } from "../net/fetchWithTimeout.ts";
import { loadersByStem, type Loader } from "../patches/loaders.ts";
import { isRecord } from "../wire/json.ts";
import type { Dictionary } from "./i18n.ts";

/** How long such a fetch may hear nothing before it is given up, so that the next ask sends a new one. */
export const REFETCH_SILENCE_MS = 8000;

/** Whether a parsed file is what its loader asked for. */
export type Fits = (value: unknown) => boolean;

/** What every language file is, card tables and the book among them: an object that is no error envelope. */
export function isLanguageFile(value: unknown): value is Record<string, unknown> {
  return isRecord(value) && !Object.hasOwn(value, "error");
}

/** A language file of sentences: each a string, or plural forms that are all strings, `other` among them. */
export function isDictionary(value: unknown): value is Dictionary {
  return (
    isLanguageFile(value) &&
    Object.values(value).every(
      (entry) =>
        typeof entry === "string" ||
        (isRecord(entry) && typeof entry["other"] === "string" && Object.values(entry).every((form) => typeof form === "string")),
    )
  );
}

function checked<T>(value: T, fits: Fits, from: string): T {
  if (!fits(value)) throw new Error(`no language file from ${from}`);
  return value;
}

async function fetchJson<T>(url: string, fits: Fits): Promise<T> {
  const { response, body } = await fetchWithTimeout(url, {}, REFETCH_SILENCE_MS, readArriving);
  if (!response.ok) throw new Error(`${String(response.status)} for ${url}`);
  return checked(JSON.parse(new TextDecoder().decode(body)) as T, fits, url);
}

/** `imported` until it has failed once, then `address()`'s JSON: one fetch at a time, and the first to succeed is kept. */
export function importOrFetch<T>(imported: () => Promise<T>, address: () => string, fits: Fits = isLanguageFile): () => Promise<T> {
  let failed = false;
  // The fetch in flight or the one that succeeded; a failed one is dropped, so the next ask sends another.
  let fetching: Promise<T> | null = null;
  return async () => {
    if (!failed) {
      try {
        return checked(await imported(), fits, "its import");
      } catch (cause) {
        failed = true;
        throw cause;
      }
    }
    if (fetching === null) {
      fetching = fetchJson<T>(address(), fits);
      // Attached after the assignment, and before any caller's handler: the slot is empty when they see the failure.
      fetching.catch(() => {
        fetching = null;
      });
    }
    return fetching;
  };
}

/** The files of a lazy glob by stem, each `importOrFetch`ed: `addresses` is the same glob's `?url`s, eager, by the same paths. */
export function importsOrFetches(
  imports: Readonly<Record<string, Loader>>,
  addresses: Readonly<Record<string, string>>,
  fits: Fits = isLanguageFile,
): Record<string, Loader> {
  return loadersByStem(
    Object.fromEntries(Object.entries(imports).map(([path, load]) => [path, importOrFetch(load, () => addresses[path] ?? "", fits)])),
  );
}
