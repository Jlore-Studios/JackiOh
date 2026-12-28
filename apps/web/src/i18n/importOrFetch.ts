// R9564000: a language's file that can be asked for again after its load failed. A browser may answer every later
// `import()` of a file that once failed from memory, without asking the network (Chrome 154 does; 159 asks again), so
// after a failure the same file is fetched from its own address instead: the build ships it both as a chunk and as JSON.

import { fetchWithTimeout, readArriving } from "../net/fetchWithTimeout.ts";
import { loadersByStem, type Loader } from "../patches/loaders.ts";

/** How long such a fetch may hear nothing before it is given up, so that the next ask sends a new one. */
export const REFETCH_SILENCE_MS = 8000;

/** `imported` until it has failed once, then `address()`'s JSON. */
export function importOrFetch<T>(imported: () => Promise<T>, address: () => string): () => Promise<T> {
  let failed = false;
  return async () => {
    if (!failed) {
      try {
        return await imported();
      } catch (cause) {
        failed = true;
        throw cause;
      }
    }
    const url = address();
    const { response, body } = await fetchWithTimeout(url, {}, REFETCH_SILENCE_MS, readArriving);
    if (!response.ok) throw new Error(`${String(response.status)} for ${url}`);
    return JSON.parse(new TextDecoder().decode(body)) as T;
  };
}

/** The files of a lazy glob by stem, each `importOrFetch`ed: `addresses` is the same glob's `?url`s, eager, by the same paths. */
export function importsOrFetches(imports: Readonly<Record<string, Loader>>, addresses: Readonly<Record<string, string>>): Record<string, Loader> {
  return loadersByStem(
    Object.fromEntries(Object.entries(imports).map(([path, load]) => [path, importOrFetch(load, () => addresses[path] ?? "")])),
  );
}
