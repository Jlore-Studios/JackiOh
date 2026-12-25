// The browser specs' dev handle on a board the worker plays, `window.__jackiohPractice`: practice's (spec 13's
// replay check, the lessons) and a puzzle's (spec 64). Set only outside a production build, like `window.__jackioh`.

import { useEffect } from "react";

import type { PlayerId, PlayerView } from "@jackioh/shared";

import type { PracticeController } from "./controller.ts";
import type { PracticeDebug } from "./protocol.ts";

type PracticeDevHandle = {
  snapshot(): Promise<PracticeDebug>;
  readonly aiSeat: PlayerId | null;
  readonly thinking: boolean;
  readonly view: PlayerView | null;
};

declare global {
  interface Window {
    /** Set only when MODE !== "production". */
    __jackiohPractice?: PracticeDevHandle;
  }
}

export function usePracticeDevHandle(controller: PracticeController | null): void {
  useEffect(() => {
    if (import.meta.env.MODE === "production" || controller === null) return;
    const handle: PracticeDevHandle = {
      snapshot: () => controller.debug(),
      get aiSeat() {
        return controller.getState().aiSeat;
      },
      get thinking() {
        return controller.getState().thinking;
      },
      get view() {
        return controller.getState().snapshot?.view ?? null;
      },
    };
    window.__jackiohPractice = handle;
    return () => {
      if (window.__jackiohPractice === handle) delete window.__jackiohPractice;
    };
  }, [controller]);
}
