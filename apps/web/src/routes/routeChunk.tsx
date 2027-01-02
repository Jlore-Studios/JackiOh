// #2116, R2116000: one lazy screen's `import()`, so a prefetch and the route make one request.
// `Screen` exists because a plain `lazy()` shows the fallback even over a resolved import. Only code is
// fetched, never game state (CLAUDE.md rule 7).
//
// This lives apart from `chunks.tsx` so a non-route chunk (the Friends drawer, #4444) can share the
// pattern without importing the route map: `chunks.tsx` reaches `dev/hotseat.tsx`, whose
// `window.__jackioh` declaration would collide with `e2e/support/types.ts` in the component specs.

import { lazy, useState, type ComponentType, type ReactElement } from "react";

import { savingData } from "../net/saveData.ts";
import { readSession } from "../net/session.ts";

type ScreenModule<P> = { default: ComponentType<P> };

export type RouteChunk<P extends object> = {
  /** One import, shared; a failed or stalled one is forgotten, so the next call asks again. */
  load: () => Promise<ScreenModule<P>>;
  /** Drawn at once when its code is in, else through `lazy()`. */
  Screen: (props: P) => ReactElement;
};

/**
 * #10972: a chunk `import()` that sends nothing in this long fails like one that rejected, so its
 * panel shows Try again instead of hanging. A code download's deadline, as `ENGINE_DOWNLOAD_TIMEOUT_MS`
 * and `UPDATE_FETCH_TIMEOUT_MS` are (not the dictionary's shorter one). The timer clears on settle,
 * so a healthy load downloads exactly as before.
 */
export const ROUTE_CHUNK_LOAD_TIMEOUT_MS = 10_000;

export function routeChunk<P extends object>(importScreen: () => Promise<ScreenModule<P>>): RouteChunk<P> {
  let pending: Promise<ScreenModule<P>> | null = null;
  let arrived: ComponentType<P> | null = null;
  const load = (): Promise<ScreenModule<P>> => {
    if (pending !== null) return pending;
    // Called before the timer starts, as before: a synchronous throw leaves nothing behind.
    const screen = importScreen();
    let settled = false;
    pending = new Promise<ScreenModule<P>>((resolve, reject) => {
      const timer = setTimeout(() => {
        settled = true;
        pending = null;
        reject(new Error(`Loading chunk screen failed: stalled for ${String(ROUTE_CHUNK_LOAD_TIMEOUT_MS)} ms`));
      }, ROUTE_CHUNK_LOAD_TIMEOUT_MS);
      screen.then(
        (module) => {
          // A chunk that lands after the timeout is dropped, as `loadWithin` drops one (#10972).
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          arrived = module.default;
          resolve(module);
        },
        (cause: unknown) => {
          // Swallowed after the timeout: the attempt already rejected, and nothing awaits it.
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          pending = null;
          reject(cause);
        },
      );
    });
    return pending;
  };
  const Lazy = lazy(load);
  function Screen(props: P): ReactElement {
    // Chosen once per mount: a screen that swapped from `Lazy` to its module mid-life would remount.
    const [Shown] = useState<ComponentType<P>>(() => arrived ?? Lazy);
    return <Shown {...props} />;
  }
  return { load, Screen };
}

/**
 * #10799, R2116000: one intent warm's shared routine, beside `routeChunk` so a
 * non-route chunk shares it without the route map. Fires once per page, skipped
 * while the browser asks to save data, and with no session when one is required.
 * A fired warm is the panel's to report: the flag is set on fire, not on success.
 */
export function makeChunkPrefetch(
  chunk: { load: () => Promise<unknown> },
  options: { requireSession: boolean },
): { prefetch: () => void; resetForTests: () => void } {
  let prefetched = false;
  const prefetch = (): void => {
    if (prefetched) return;
    if (savingData()) return;
    if (options.requireSession && readSession() === null) return;
    prefetched = true;
    void chunk.load().catch(() => undefined);
  };
  const resetForTests = (): void => {
    prefetched = false;
  };
  return { prefetch, resetForTests };
}
