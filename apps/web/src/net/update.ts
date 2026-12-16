// R4605000: a tab open across a deploy notices the new build via `dist/version.json`'s entry name.
// Presentation only (rule 7). Imports nothing: Vite's config chain loads `navigate.ts`, which reads
// this, without the `@jackioh/*` aliases. The wake wiring lives in `main.tsx`.

/** A wake inside the window asks nothing. */
export const UPDATE_CHECK_MIN_MS = 10 * 60 * 1000;

/** Served `no-cache` (public/_headers). */
const VERSION_PATH = "/version.json";

/** The entry a chunk failure already reloaded for, so it reloads once. */
export const UPDATE_RELOAD_KEY = "jackioh:update-reloaded-entry";

let waiting: string | null = null;

let lastCheckMs = 0;

export function runningEntry(): string | null {
  if (typeof document === "undefined") return null;
  return document.querySelector('script[type="module"]')?.getAttribute("src") ?? null;
}

/** A read that gives no answer in this long counts as a failed one. */
export const UPDATE_FETCH_TIMEOUT_MS = 10_000;

async function fetchEntry(signal: AbortSignal): Promise<string | null> {
  const response = await fetch(VERSION_PATH, { cache: "no-store", signal });
  if (!response.ok) return null;
  const parsed: unknown = await response.json();
  if (typeof parsed !== "object" || parsed === null) return null;
  const entry = (parsed as { entry?: unknown }).entry;
  return typeof entry === "string" && entry.length > 0 ? entry : null;
}

/** Never throws, never hangs: no answer within `UPDATE_FETCH_TIMEOUT_MS` is null, as a failure is. */
export async function readDeployedEntry(): Promise<string | null> {
  const controller = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  // The timer is raced as well as aborting: a fetch that ignores its signal must still give up.
  const timedOut = new Promise<null>((resolve) => {
    timer = setTimeout(() => {
      controller.abort();
      resolve(null);
    }, UPDATE_FETCH_TIMEOUT_MS);
  });
  try {
    return await Promise.race([fetchEntry(controller.signal), timedOut]);
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

/** The next menu move then loads it. */
export function updateWaiting(): boolean {
  return waiting !== null;
}

/** R4605000: at most once per `UPDATE_CHECK_MIN_MS`, production builds only; failures change nothing. */
export async function checkForUpdate(now: number = Date.now(), mode: string = import.meta.env.MODE): Promise<boolean> {
  if (mode !== "production") return updateWaiting();
  if (now - lastCheckMs < UPDATE_CHECK_MIN_MS) return updateWaiting();
  lastCheckMs = now;
  const deployed = await readDeployedEntry();
  const running = runningEntry();
  if (deployed !== null && running !== null && deployed !== running) waiting = deployed;
  return updateWaiting();
}

/**
 * R4605000: true when a failure already reloaded for `entry`, so the boundary shows its panel. A storage
 * error fails closed to true: false would reload a broken-storage tab on every failure.
 */
export function noteReloadedEntry(entry: string): boolean {
  try {
    if (window.sessionStorage.getItem(UPDATE_RELOAD_KEY) === entry) return true;
    window.sessionStorage.setItem(UPDATE_RELOAD_KEY, entry);
    return false;
  } catch {
    return true;
  }
}

/** Test seam: a tab with no update waiting and no check behind it. */
export function resetUpdateForTests(): void {
  waiting = null;
  lastCheckMs = 0;
}

/** R4605000: a menu move with an update waiting, as a full load. */
export function fullLoadPage(path: string, replace: boolean): void {
  if (replace) window.location.replace(path);
  else window.location.assign(path);
}

/** R4605000: after a stale-chunk failure. */
export function reloadPage(): void {
  window.location.reload();
}
