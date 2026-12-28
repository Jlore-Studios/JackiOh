// When the boot starts the engine (`main.tsx`). Every route starts its download at once, at a low priority (#778, #4714),
// but `/` (R9647000): there it waits until the page has painted and gone idle, or the visitor shows intent, whichever
// comes first. A caller that needs the module sooner asks `loadWasm()`, which starts the one download and releases the hold.

import { loadSceneData } from "../cards/art/sceneLoader.ts";
import { loadFlavourAfter } from "../cards/flavour.ts";
import { currentPath, onNavigated, paths } from "../net/navigate.ts";
import { engineHold, landingHold } from "./bootHold.ts";
import { startWasmLoad, whenWasmLoaded } from "./index.ts";

/** The longest a painted page that never goes idle waits for the engine: `requestIdleCallback`'s own `timeout`. */
export const ENGINE_IDLE_TIMEOUT_MS = 2_000;

/** What stands in for idle where the browser has no `requestIdleCallback` (Safari). */
export const ENGINE_IDLE_FALLBACK_MS = 200;

/** A press (a touch's too) or a key anywhere, and a pointer or the focus reaching something that can be pressed. */
const PRESS_EVENTS: readonly string[] = ["pointerdown", "keydown"];
const INTENT_EVENTS = [...PRESS_EVENTS, "pointerover", "focusin"];
const PRESSABLE = 'a[href], button, [role="button"], [data-route]';

/** `run` after two frames, the first of which paints what is drawn now, once the browser is idle. A hidden tab draws none. */
export function afterPaintAndIdle(run: () => void): void {
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      if (typeof window.requestIdleCallback === "function") {
        window.requestIdleCallback(run, { timeout: ENGINE_IDLE_TIMEOUT_MS });
      } else {
        setTimeout(run, ENGINE_IDLE_FALLBACK_MS);
      }
    });
  });
}

export function afterPageLoad(run: () => void): void {
  if (document.readyState === "complete") run();
  else window.addEventListener("load", run, { once: true });
}

/** Holds the engine back on `/` and starts it at the first of the three. */
function startFromLanding(drawn: Promise<unknown>): void {
  engineHold.hold();
  landingHold.hold();

  // Not `prefetchRoute`'s work: it does nothing under Save-Data, and a signed-out visitor's `/play` has no `EngineGate`.
  const listening = new AbortController();
  const onIntent = ({ type, target }: Event): void => {
    if (PRESS_EVENTS.includes(type) || (target instanceof Element && target.closest(PRESSABLE) !== null)) startWasmLoad("auto");
  };
  for (const type of INTENT_EVENTS) {
    window.addEventListener(type, onIntent, { capture: true, passive: true, signal: listening.signal });
  }
  engineHold.whenReleased(() => {
    listening.abort();
  });

  const stopWatching = onNavigated(() => {
    if (currentPath() === paths.landing) return;
    stopWatching();
    startWasmLoad("auto");
    landingHold.release();
  });

  void drawn.then(() => {
    afterPageLoad(() => {
      afterPaintAndIdle(() => {
        if (engineHold.held()) startWasmLoad();
      });
    });
  });
}

/**
 * The boot's start of the engine and what follows it: the scene tables beside the module (#4222), and the flavour
 * lines once it is in (#6128). `drawn` settles once the first screen is being drawn, which waits for its language.
 */
export function startEngineAtBoot(drawn: Promise<unknown>): void {
  if (currentPath() === paths.landing) startFromLanding(drawn);
  else startWasmLoad();
  engineHold.whenReleased(() => {
    void loadSceneData().catch(() => undefined);
  });
  landingHold.whenReleased(() => {
    loadFlavourAfter(whenWasmLoaded);
  });
}
