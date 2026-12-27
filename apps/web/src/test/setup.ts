// Vitest setup. `matchMedia` answers for the test, not for jsdom's window (BUILD M5-T4); each test starts on an empty read cache (R2125000).
// The engine (docs/v0.3.0/SURFACE.md §10.3) loads synchronously from the bytes `scripts/build-wasm.sh`
// writes, as jsdom cannot fetch a file URL, on a test file's first call to it (#9033). The lazily loaded tables
// install as their readers are imported (`lazyTablePlugin.ts`); a test that needs one missing empties it itself.

import "@testing-library/jest-dom/vitest";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeEach } from "vitest";

import { clearReadCache } from "../net/readCache.ts";
import { loadWasmOnDemandForTests, loadWasmSync } from "../wasm/index.ts";

// A path, not `new URL(…, import.meta.url)`: Vite rewrites that into an asset URL against the page's
// origin, which `readFileSync` refuses.
const ENGINE_BYTES = join(dirname(fileURLToPath(import.meta.url)), "../wasm/pkg/jackioh_wasm_bg.wasm");
let engineLoaded = false;

// #9033: most test files never call the engine, so none of them pays for it.
loadWasmOnDemandForTests(() => {
  loadWasmSync(readFileSync(ENGINE_BYTES));
  engineLoaded = true;
});

/** Whether this file's calls have loaded the engine yet. `wasmLoaded()` cannot say: asking it loads. */
export function setupLoadedEngine(): boolean {
  return engineLoaded;
}

const timers = new Set<ReturnType<typeof setTimeout>>();

/** Node's own `start`, which also notes each timer it starts. */
function noted<T extends typeof setTimeout | typeof setInterval>(start: T): T {
  const wrapped = (...args: Parameters<typeof setTimeout>): ReturnType<typeof setTimeout> => {
    const timer = start(...args);
    timers.add(timer);
    return timer;
  };
  // `util.promisify(setTimeout)` reads a symbol off it.
  return Object.defineProperties(wrapped, Object.getOwnPropertyDescriptors(start)) as unknown as T;
}

/** Stops every timer the file has started. One left running (a sync's grace period, `cards/proficiencySync.ts`) fires once Vitest has taken `window` away, and fails the run with every test passing (#9544). */
export function stopTimers(): void {
  for (const timer of timers) clearTimeout(timer);
  timers.clear();
}

globalThis.setTimeout = noted(globalThis.setTimeout);
globalThis.setInterval = noted(globalThis.setInterval);
afterAll(stopTimers);

let reducedMotion = false;

export const REDUCED_MOTION_QUERY = "(prefers-reduced-motion: reduce)";

/** Always reset it in an `afterEach`. */
export function setReducedMotion(on: boolean): void {
  reducedMotion = on;
}

/** As a tab switch does (#2160). A test that calls it saves the property's descriptor first and puts it back after. */
export function setVisibility(state: "hidden" | "visible"): void {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
  document.dispatchEvent(new Event("visibilitychange"));
}

/** After `setVisibility`, with no event: a test's `afterEach`. */
export function resetVisibility(): void {
  Reflect.deleteProperty(document, "visibilityState");
}

/** By its path from apps/web, whether vitest runs from apps/web or from the root (#2160). Vitest stubs CSS imports. */
export function readSheet(fromWeb: string): string {
  for (const candidate of [fromWeb, `apps/web/${fromWeb}`]) {
    const path = resolve(process.cwd(), candidate);
    if (existsSync(path)) return readFileSync(path, "utf8");
  }
  throw new Error(`${fromWeb} not found from ${process.cwd()}`);
}

function matches(query: string): boolean {
  return reducedMotion && query.replace(/\s+/g, "") === REDUCED_MOTION_QUERY.replace(/\s+/g, "");
}

// Over jsdom's own, which since jsdom 31 evaluates each query against its 1024 px window and which
// `setReducedMotion` cannot move. Here a query matches only when a test says so.
if (typeof window !== "undefined") {
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    writable: true,
    value: (query: string): MediaQueryList =>
      ({
        media: query,
        get matches() {
          return matches(query);
        },
        onchange: null,
        addListener: () => {},
        removeListener: () => {},
        addEventListener: () => {},
        removeEventListener: () => {},
        dispatchEvent: () => false,
      }) as unknown as MediaQueryList,
  });
}

// jsdom's `window.scrollTo` logs "Not implemented", and `navigate` scrolls each new screen to the top
// (#1756). `net/navigate.test.ts` spies on this no-op.
if (typeof window !== "undefined") {
  Object.defineProperty(window, "scrollTo", { configurable: true, writable: true, value: () => {} });
}

// A `PointerEvent` that drops `pointerType` makes every touch read as a mouse click (#2215).
function ensurePointerEvent(): void {
  const win = document.defaultView;
  if (win === null) return;
  const probe = typeof win.PointerEvent === "function" ? new win.PointerEvent("pointerdown", { pointerType: "touch" }) : null;
  if (probe !== null && probe.pointerType === "touch") return;

  class TestPointerEvent extends win.MouseEvent {
    readonly pointerType: string;
    readonly pointerId: number;
    readonly isPrimary: boolean;
    constructor(type: string, init: PointerEventInit = {}) {
      super(type, init);
      this.pointerType = init.pointerType ?? "";
      this.pointerId = init.pointerId ?? 1;
      this.isPrimary = init.isPrimary ?? true;
    }
  }
  for (const target of [win, globalThis]) {
    Object.defineProperty(target, "PointerEvent", { value: TestPointerEvent, configurable: true, writable: true });
  }
}

if (typeof window !== "undefined") ensurePointerEvent();

beforeEach(() => {
  clearReadCache();
  try {
    window.sessionStorage.clear();
  } catch {
    // Some tests stub storage getters to throw.
  }
});
