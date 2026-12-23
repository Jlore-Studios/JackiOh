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
 * `key`'s text in `store` (`localStorage` unless named), keeping the three states `getStored` folds
 * into null: the value, `null` when the store holds none, `undefined` when it cannot be read (no
 * storage, or `getItem` threw). For callers whose fallback depends on telling empty from unreadable.
 */
export function getStoredRaw(
  key: string,
  store: Pick<Storage, "getItem"> | null = localStorageOrNull(),
): string | null | undefined {
  try {
    return store === null ? undefined : store.getItem(key);
  } catch {
    return undefined;
  }
}

/** `readStoredJson` for text already in hand (a storage event's `newValue`). */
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
 * per-reader validation stays in `project`, which also throws into the fallback.
 */
export function readStoredJson<T>(
  key: string,
  project: (parsed: Record<string, unknown>) => T,
  fallback: () => T,
  store: Pick<Storage, "getItem"> | null = localStorageOrNull(),
): T {
  return parseStoredJson(getStored(key, store), project, fallback);
}

/** `key`'s JSON object as it was stored, for a caller that checks its shape itself; null for all `readStoredJson` falls back on. */
export function readJson(key: string): unknown {
  return readStoredJson<unknown>(
    key,
    (parsed) => parsed,
    () => null,
  );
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
