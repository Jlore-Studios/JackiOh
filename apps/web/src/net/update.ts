// R4605000: a tab open across a deploy notices the new build via `dist/version.json`'s entry name.
// Presentation only (rule 7). Only relative imports: Vite's config chain loads `navigate.ts`, which
// reads this, without the `@jackioh/*` aliases. The wake wiring lives in `main.tsx`.

import { fetchWithTimeout } from "./fetchWithTimeout.ts";
import { sessionStorageOrNull, setStored } from "./storage.ts";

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

/** Never throws, never hangs: no answer within `UPDATE_FETCH_TIMEOUT_MS` is null, as a failure is. */
export async function readDeployedEntry(): Promise<string | null> {
  try {
    // Headers and body share the helper's one wait, so a mid-body stall gives up at the same
    // deadline (as `net/api.ts` does); any throw, stall included, reads as no deployed entry.
    const { response, body: parsed } = await fetchWithTimeout<unknown>(
      VERSION_PATH,
      { cache: "no-store" },
      UPDATE_FETCH_TIMEOUT_MS,
      (answer) => answer.json(),
    );
    if (!response.ok) return null;
    if (typeof parsed !== "object" || parsed === null) return null;
    const entry = (parsed as { entry?: unknown }).entry;
    return typeof entry === "string" && entry.length > 0 ? entry : null;
  } catch {
    return null;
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
  const store = sessionStorageOrNull();
  if (store === null) return true;
  try {
    // A read that throws fails closed without writing: the entry may already be recorded, and
    // false would reload a broken-storage tab on every failure. `getStored` cannot serve here:
    // it folds "threw" into "missing", which would rewrite and reload instead of showing the panel.
    if (store.getItem(UPDATE_RELOAD_KEY) === entry) return true;
  } catch {
    return true;
  }
  // A missing or refusing store fails closed to true: false would reload a broken-storage tab
  // on every failure (`setStored` reads false when nothing was kept).
  return !setStored(UPDATE_RELOAD_KEY, entry, store);
}

/**
 * R4605000, R9308000: true when the deployed entry differs from the running one and this tab has made no reload for it,
 * which this notes: the caller shows the notice and calls `reloadPage`. `wanted` is asked once the read has answered, so
 * a screen already left is not reloaded and uses up nothing.
 */
export async function claimUpdateReload(wanted: () => boolean = () => true): Promise<boolean> {
  const deployed = await readDeployedEntry();
  const running = runningEntry();
  if (deployed === null || running === null || deployed === running) return false;
  if (!wanted()) return false;
  return !noteReloadedEntry(deployed);
}

/**
 * R9582000: whether the deployed build differs from the running one. It notes nothing, so it uses up no screen's
 * reload (`claimUpdateReload`): a panel that failed to load asks, and offers the player the reload.
 */
export async function buildOutdated(): Promise<boolean> {
  const deployed = await readDeployedEntry();
  const running = runningEntry();
  return deployed !== null && running !== null && deployed !== running;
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

/** R4605000: after a stale-chunk failure. R9308000: for a puzzle newer than the page. */
export function reloadPage(): void {
  window.location.reload();
}
