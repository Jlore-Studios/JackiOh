// The one boot sequence behind `EngineGate` (main.tsx) and `useEngineLoad` (useEngineReady.ts): the
// WebAssembly module and the scene tables (#4222), asked for together once per attempt. Each caller keeps its own
// extras around it: the gate's screen preload (R6058000, R2630001), and the Chinese card tables, best-effort
// (#4180, R1301), so readiness here never waits on them. Neither download caches a failure (`wasm/index.ts`,
// `sceneLoader`), so a retry is a second call, and nothing is cached here either.

import { loadSceneData, sceneDataReady } from "../cards/art/sceneLoader.ts";
import { loadWasm, wasmLoaded } from "./index.ts";

export type EngineOutcome = "ready" | "failed";

/** True when the module is in and the scene tables are installed, so a screen opens ready with no loading flash. */
export function engineLoaded(): boolean {
  return wasmLoaded() && sceneDataReady();
}

/**
 * Asks for the module and the scene tables, then reports `ready` or, logging the cause, `failed`. It returns the
 * cancel to run on cleanup: once called, `settle` is never called for this attempt.
 */
export function startEngineLoad(settle: (outcome: EngineOutcome) => void): () => void {
  let live = true;
  void Promise.all([loadWasm(), loadSceneData()]).then(
    () => {
      if (live) settle("ready");
    },
    (cause: unknown) => {
      if (!live) return;
      console.error("the engine's WebAssembly module or the scene tables did not load", cause);
      settle("failed");
    },
  );
  return () => {
    live = false;
  };
}
