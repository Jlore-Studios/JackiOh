// One shared hover gate for the board and the collection (B22–B24, R3016000). A resting
// mouse or pen may open a card preview only while both "Hover previews" switches are on;
// touch never arms a hover. Handlers and timers outlive a render, so these read the stores
// live at each call. Presentation only (CLAUDE.md rule 7).

import { COARSE_POINTER_QUERY } from "../../breakpoints.ts";
import { readCardSettings } from "../settings.ts";
import { readSettings as readPanelSettings } from "../../settings/store.ts";

/** Both switches that govern the hover preview, read now (handlers and timers outlive a render). */
export function hoverAllowed(): boolean {
  return readCardSettings().hoverPreviews && readPanelSettings().hoverPreviews;
}

/** Mouse-like pointers arm a hover; touch does not. `undefined` (no pointer yet) counts as mouse-like. */
export function hoverPointer(pointerType: string | undefined): boolean {
  return pointerType === undefined || pointerType === "" || pointerType === "mouse" || pointerType === "pen";
}

/** R3339000: whether the active device uses a coarse pointer (phone, touchscreen). */
export function isCoarsePointer(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia(COARSE_POINTER_QUERY).matches;
}
