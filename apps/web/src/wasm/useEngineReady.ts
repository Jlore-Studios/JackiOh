// Whether the module is in and the scene tables are installed (`loadSceneData`), for the engine-free screens
// that draw a card (the landing page's fan, the not-found page's card); the rest of their screen does not
// wait (#778). A screen behind `EngineGate` never needs this. #4180, R1301: the Chinese card tables load
// beside the module, best-effort, so a flagged view's card falls back to English until they arrive. #4222:
// a face drawn before the scene tables arrive throws, so readiness waits for both; a scene-chunk failure leaves
// the face undrawn rather than wrong.

import { useEffect, useState } from "react";

import { loadSceneData, sceneDataReady } from "../cards/art/sceneLoader.ts";
import { loadCardTables } from "../cards/chinese.ts";
import { loadWasm, wasmLoaded } from "./index.ts";

export function useEngineReady(): boolean {
  const [ready, setReady] = useState(wasmLoaded() && sceneDataReady());
  useEffect(
    () => {
      if (ready) return undefined;
      let live = true;
      void Promise.all([loadWasm(), loadSceneData()]).then(
        () => {
          // Stryker disable next-line ConditionalExpression: React 19 drops an unmounted component's state update, so setting ready after the cleanup shows nothing.
          if (live) setReady(true);
        },
        () => undefined,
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
    },
    // Stryker disable next-line ArrayDeclaration: ready only ever goes from false to true, and once true the effect returns at once, so running it again on that change does nothing but the old cleanup, which leaves live false and shows nothing (above).
    [ready],
  );
  return ready;
}
