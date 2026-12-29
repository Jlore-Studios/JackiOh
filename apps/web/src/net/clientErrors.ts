// #3619: boundary errors, uncaught errors and rejections go to `POST /api/client-errors` (`client.error`).
// Rule 7: five whitelisted fields (trigger, message, trimmed stack, route pattern, catalog version); no
// hand, board, state or address; the token rides in the header only, for the per-account limit.
// Skipped as noise: chunk-load failures (the reload panel covers them), non-`Error`s, and stacks with no
// file of ours. A repeat sends once; a failed report is dropped, never reported.

import { CLIENT_ERROR_MESSAGE_MAX_CHARS, CLIENT_ERROR_STACK_MAX_CHARS } from "@jackioh/server-config";

import { catalogVersion, wasmLoaded } from "../wasm/index.ts";
import { apiRequest } from "./api.ts";
import { messageOf } from "./errors.ts";
import { currentPath, onNavigated, paths, screenOf } from "./navigate.ts";
import { readSession } from "./session.ts";

/** So a render loop cannot flood the server. */
export const CLIENT_ERROR_REPORTS_PER_PAGE = 3;
/** The error dedup keeps only the most recent signatures; a dropped one simply re-sends on its next use. */
export const CLIENT_ERROR_SEEN_MAX = 200;
/** Stack lines, before the server's character cap. */
export const CLIENT_ERROR_STACK_LINES = 10;
export const CLIENT_ERROR_PATH = "/api/client-errors";

/** What stands before a path's last segment when that is an id or code, reported as `/<prefix>/:id`. */
export const ID_ROUTES: readonly string[] = [
  "match",
  "series",
  "watch",
  "duos",
  "lobby",
  "daily",
  "almanac",
  "battlegrounds/lobby",
  "battlegrounds/game",
];

/** What a browser says when a lazy chunk or its stylesheet will not load (Chrome, Firefox, Safari, Vite). */
const CHUNK_LOAD_FAILURE =
  /dynamically imported module|Importing a module script failed|ChunkLoadError|Loading (CSS )?chunk .* failed|Unable to preload CSS/i;

export type ClientErrorTrigger = "boundary" | "error" | "unhandledrejection";

let sent = 0;
const seen = new Set<string>();
let installed = false;
/** The screen the budget was last reset for (`screenOf`); a query, fragment or card's address alone is the same one. */
let lastPath: string | null = null;
let stopNavigation: (() => void) | null = null;

/** Each screen gets its own budget of three; a repeated identical error still sends only once. */
function handleNavigationChange(): void {
  const now = screenOf(currentPath());
  if (now === lastPath) return;
  lastPath = now;
  sent = 0;
}

export function isChunkLoadFailure(cause: unknown): boolean {
  return CHUNK_LOAD_FAILURE.test(messageOf(cause));
}

/** Whether the stack names a file served from this origin: Chrome's `at f (https://…)` and Safari's `f@https://…`. */
export function hasOurFrame(stack: string): boolean {
  return stack.includes(`${window.location.origin}/`);
}

const staticRoutes: ReadonlySet<string> = new Set(
  Object.values(paths).flatMap((value) => (typeof value === "string" ? [value] : [])),
);

/** So an id or room code never leaves the browser. */
export function routeOf(path: string): string {
  if (staticRoutes.has(path)) return path;
  const prefix = path.split("/").filter((part) => part.length > 0).slice(0, -1).join("/");
  return ID_ROUTES.includes(prefix) ? `/${prefix}/:id` : "unknown";
}

function cut(text: string, max: number): string {
  return Array.from(text).slice(0, max).join("");
}

function loadedCatalogVersion(): string | null {
  try {
    return wasmLoaded() ? catalogVersion() : null;
  } catch {
    return null;
  }
}

/** Never throws. */
export function reportClientError(trigger: ClientErrorTrigger, cause: unknown): void {
  try {
    if (!(cause instanceof Error) || isChunkLoadFailure(cause)) return;
    const stack = cause.stack ?? "";
    if (stack.length === 0 || !hasOurFrame(stack)) return;
    // A held Back reports its popped address before the leave guard puts the guarded one back
    // (`navigate.ts`'s `heldPop`), so the listener above may have anchored the budget to a screen
    // never shown. Re-check the screen lazily: the budget follows the screen of the latest report.
    const now = screenOf(currentPath());
    if (now !== lastPath) {
      lastPath = now;
      sent = 0;
    }
    if (sent >= CLIENT_ERROR_REPORTS_PER_PAGE) return;
    const frame = stack.split("\n").find((line) => line.includes(`${window.location.origin}/`)) ?? "";
    const signature = `${cause.message}\n${frame}`;
    if (seen.has(signature)) return;
    if (seen.size >= CLIENT_ERROR_SEEN_MAX) {
      // `Set` iterates in insertion order, so this drops the oldest signature.
      const oldest = seen.values().next();
      if (!oldest.done) seen.delete(oldest.value);
    }
    seen.add(signature);
    sent += 1;

    const version = loadedCatalogVersion();
    const body = {
      trigger,
      message: cut(cause.message, CLIENT_ERROR_MESSAGE_MAX_CHARS),
      stack: cut(stack.split("\n").slice(0, CLIENT_ERROR_STACK_LINES).join("\n"), CLIENT_ERROR_STACK_MAX_CHARS),
      route: routeOf(currentPath()),
      ...(version === null ? {} : { catalogVersion: version }),
    };
    apiRequest(CLIENT_ERROR_PATH, {
      method: "POST",
      token: readSession()?.accessToken ?? null,
      body,
      keepalive: true,
    }).catch(() => undefined);
  } catch {
    // A report that cannot be made is not reported.
  }
}

export function installClientErrorReports(): void {
  if (installed) return;
  installed = true;
  lastPath = screenOf(currentPath());
  stopNavigation = onNavigated(handleNavigationChange);
  window.addEventListener("error", (event) => {
    reportClientError("error", event.error);
  });
  window.addEventListener("unhandledrejection", (event) => {
    reportClientError("unhandledrejection", event.reason);
  });
}

/** Test-only: how many signatures the error dedup currently holds (#7641). */
export function seenClientErrorCountForTests(): number {
  return seen.size;
}

export function resetClientErrorReportsForTests(): void {
  sent = 0;
  seen.clear();
  installed = false;
  stopNavigation?.();
  stopNavigation = null;
  lastPath = null;
}
