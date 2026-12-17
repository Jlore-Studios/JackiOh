// The browser's storage, or null where reading it throws (a sandboxed frame, storage disabled, a
// test without a window), so every caller degrades to "nothing stored" the same way; and the reads,
// writes and removals every module makes through it (#2160).

export function localStorageOrNull(): Storage | null {
  try {
    return window.localStorage ?? null;
  } catch {
    return null;
  }
}

export function sessionStorageOrNull(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

/** `key`'s value in `store` (`localStorage` unless named), or null when it holds none or cannot be read. */
export function getStored(key: string, store: Pick<Storage, "getItem"> | null = localStorageOrNull()): string | null {
  try {
    return store?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

/**
 * The JSON text `raw` through `project`, or a fresh `fallback()` when it is null, malformed, or a
 * JSON value that is no object (#8042). Every per-reader validation stays in `project`, which also
 * throws into the fallback. Holds the skeleton for a value that arrives as text rather than from
 * a store read (a storage event's `newValue`).
 */
export function parseStoredJson<T>(
  raw: string | null,
  project: (parsed: Record<string, unknown>) => T,
  fallback: () => T,
): T {
  try {
    if (raw === null) return fallback();
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return fallback();
    return project(parsed as Record<string, unknown>);
  } catch {
    // Malformed JSON or a refusing projection: nothing is remembered.
    return fallback();
  }
}

/**
 * `key`'s JSON value through `project`, or a fresh `fallback()` when the store holds nothing,
 * cannot be read, holds malformed JSON, or holds a JSON value that is no object (#8042). Every
 * per-reader validation stays in `project`, which also throws into the fallback; this owns only
 * the skeleton the stored-value readers each hand-rolled.
 */
export function readStoredJson<T>(
  key: string,
  project: (parsed: Record<string, unknown>) => T,
  fallback: () => T,
  store: Pick<Storage, "getItem"> | null = localStorageOrNull(),
): T {
  return parseStoredJson(getStored(key, store), project, fallback);
}

/**
 * Keeps `value` at `key` in `store` (`localStorage` unless named). False when it was not kept (no
 * storage, blocked, or full); a caller that ignores that keeps the value in memory for this page.
 */
export function setStored(key: string, value: string, store: Storage | null = localStorageOrNull()): boolean {
  if (store === null) return false;
  try {
    store.setItem(key, value);
    return true;
  } catch {
    return false;
  }
}

/** Forgets `key` in `store` (`localStorage` unless named); storage that cannot be reached held nothing. */
export function removeStored(key: string, store: Storage | null = localStorageOrNull()): void {
  try {
    store?.removeItem(key);
  } catch {
    // Blocked storage held nothing to forget.
  }
}
