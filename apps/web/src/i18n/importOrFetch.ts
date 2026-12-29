// R9564000: a language's file that can be asked for again after its load failed. A browser may answer every later
// `import()` of a file that once failed from memory, without asking the network (Chrome 154 does; 159 asks again), so
// after a failure the same file is fetched from its own address instead: the build ships it both as a chunk and as JSON.
// The first such fetch to succeed is kept, so a later language switch does not download the dictionary again.

import { fetchWithTimeout, readArriving } from "../net/fetchWithTimeout.ts";
import { loadersByStem, type Loader } from "../patches/loaders.ts";

/** How long such a fetch may hear nothing before it is given up, so that the next ask sends a new one. */
export const REFETCH_SILENCE_MS = 8000;

async function fetchJson<T>(url: string): Promise<T> {
  const { response, body } = await fetchWithTimeout(url, {}, REFETCH_SILENCE_MS, readArriving);
  if (!response.ok) throw new Error(`${String(response.status)} for ${url}`);
  return JSON.parse(new TextDecoder().decode(body)) as T;
}

/** `imported` until it has failed once, then `address()`'s JSON: one fetch at a time, and the first to succeed is kept. */
export function importOrFetch<T>(imported: () => Promise<T>, address: () => string): () => Promise<T> {
  let failed = false;
  // The fetch in flight or the one that succeeded; a failed one is dropped, so the next ask sends another.
  let fetching: Promise<T> | null = null;
  return async () => {
    if (!failed) {
      try {
        return await imported();
      } catch (cause) {
        failed = true;
        throw cause;
      }
    }
    if (fetching === null) {
      fetching = fetchJson<T>(address());
      // Attached after the assignment, and before any caller's handler: the slot is empty when they see the failure.
      fetching.catch(() => {
        fetching = null;
      });
    }
    return fetching;
  };
}

/** The files of a lazy glob by stem, each `importOrFetch`ed: `addresses` is the same glob's `?url`s, eager, by the same paths. */
export function importsOrFetches(imports: Readonly<Record<string, Loader>>, addresses: Readonly<Record<string, string>>): Record<string, Loader> {
  return loadersByStem(
    Object.fromEntries(Object.entries(imports).map(([path, load]) => [path, importOrFetch(load, () => addresses[path] ?? "")])),
  );
}
