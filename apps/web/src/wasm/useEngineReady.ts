// Whether the module is in and the scene tables are installed (`loadSceneData`), for the engine-free screens
// that draw a card (the landing page's fan, the not-found page's card); the rest of their screen does not
// wait (#778). A screen behind `EngineGate` never needs this. #4180, R1301: the Chinese card tables load
// beside the module, best-effort, so a flagged view's card falls back to English until they arrive. #4222:
// a face drawn before the scene tables arrive throws, so readiness waits for both; a scene-chunk failure leaves
// the face undrawn rather than wrong. #7429: a failed load says so (`failed`) as `EngineGate` does, and `retry`
// asks again in every reader on the screen, since neither download caches a failure.

import { useCallback, useEffect, useState } from "react";

import { loadSceneData, sceneDataReady } from "../cards/art/sceneLoader.ts";
import { loadCardTables } from "../cards/chinese.ts";
import { loadWasm, wasmLoaded } from "./index.ts";

type Load = "loading" | "ready" | "failed";

export type EngineLoad = { ready: boolean; failed: boolean; retry: () => void };

/** Each mounted reader's way back from `failed`: one Try again re-asks for all of them. */
const retrying = new Set<() => void>();

export function useEngineLoad(): EngineLoad {
  const [load, setLoad] = useState<Load>(() => (wasmLoaded() && sceneDataReady() ? "ready" : "loading"));
  useEffect(() => {
    const again = (): void => {
      setLoad((now) => (now === "failed" ? "loading" : now));
    };
    retrying.add(again);
    return () => {
      retrying.delete(again);
    };
  }, []);
  useEffect(() => {
    if (load !== "loading") return undefined;
    let live = true;
    void Promise.all([loadWasm(), loadSceneData()]).then(
      () => {
        // Stryker disable next-line ConditionalExpression: React 19 drops an unmounted component's state update, so setting ready after the cleanup shows nothing.
        if (live) setLoad("ready");
      },
      (cause: unknown) => {
        if (!live) return;
        console.error("the engine's WebAssembly module or the scene tables did not load", cause);
        setLoad("failed");
      },
    );
    loadCardTables().then(
      () => undefined,
      () => undefined,
    );
    // Stryker disable next-line BlockStatement: React 19 drops an unmounted component's state update, so a cleanup that leaves live true shows nothing.
    return () => {
      // Stryker disable next-line BooleanLiteral: React 19 drops an unmounted component's state update, so leaving live true shows nothing.
      live = false;
    };
  }, [load]);
  const retry = useCallback(() => {
    for (const again of [...retrying]) again();
  }, []);
  return { ready: load === "ready", failed: load === "failed", retry };
}

/** For a reader that keeps a plain stand-in when the load fails (a rules text's words, the command menu's list). */
export function useEngineReady(): boolean {
  return useEngineLoad().ready;
}
