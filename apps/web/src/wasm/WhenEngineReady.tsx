// Draws a card's face only once the module and the scene tables are in (#4222): on a screen that never waits
// for them (the landing, the shop, #778) a face worked out before they arrive throws and takes the screen
// down to the route's error panel. The children are a function, so the face is not worked out while the
// parent renders.

import type { ReactElement, ReactNode } from "react";

import { useEngineReady } from "./useEngineReady.ts";

export type WhenEngineReadyProps = {
  children: () => ReactNode;
  fallback?: ReactNode;
};

export function WhenEngineReady({ children, fallback = null }: WhenEngineReadyProps): ReactElement {
  return <>{useEngineReady() ? children() : fallback}</>;
}
