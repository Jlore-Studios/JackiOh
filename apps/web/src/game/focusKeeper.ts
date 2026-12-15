// R7363002: when the control a keyboard player's focus is on leaves (a card played, End turn disabled), the focus
// goes back into the newest `data-focus-home` it passed through, else End turn's housing, never to the page.
// A pointer's focus is left alone. Presentation only (CLAUDE.md rule 7).

import { useEffect, type RefObject } from "react";

/** Marks a place the focus may go back into. */
export const FOCUS_HOME = "data-focus-home";

/** The last focused controls kept. */
const TRAIL_MAX = 6;

const TABBABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

type Stop = { element: HTMLElement; home: HTMLElement | null; index: number };

/** Whether the last input was a key. */
let keyed = false;
let listening = false;

/** A press ends the keyboard's claim. */
function listen(): void {
  if (listening) return;
  listening = true;
  for (const type of ["pointerdown", "mousedown", "touchstart"] as const) {
    window.addEventListener(
      type,
      () => {
        keyed = false;
      },
      { capture: true, passive: true },
    );
  }
}

/** R2126000: a key on the board, told by the board's one document key handler (`Game.tsx`), so none is added. */
export function noteKeyInput(): void {
  keyed = true;
}

/** R7363003: whether the last input on the page was a key. */
export function lastInputWasKey(): boolean {
  listen();
  return keyed;
}

function tabbables(within: HTMLElement): HTMLElement[] {
  return [...within.querySelectorAll<HTMLElement>(TABBABLE)].filter((element) => element.closest("[hidden]") === null);
}

function focusable(element: HTMLElement, root: HTMLElement): boolean {
  if (!element.isConnected || !root.contains(element)) return false;
  if (element.closest("[hidden]") !== null) return false;
  if ("disabled" in element && (element as HTMLButtonElement).disabled) return false;
  return element.tabIndex >= 0 || element.getAttribute("tabindex") === "-1";
}

/** The trail's newest place, near where its control stood, else the turn's place. */
function landing(trail: readonly Stop[], root: HTMLElement): HTMLElement | null {
  for (let at = trail.length - 1; at >= 0; at -= 1) {
    const stop = trail[at];
    if (stop === undefined) continue;
    const home = stop.home;
    if (home === null || !home.isConnected || !root.contains(home)) continue;
    const near = tabbables(home);
    const pick = near[Math.min(stop.index, near.length - 1)];
    if (pick !== undefined) return pick;
    if (home.getAttribute("tabindex") === "-1") return home;
  }
  return root.querySelector<HTMLElement>(`[${FOCUS_HOME}][tabindex="-1"]`);
}

export function useFocusKeeper(root: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const board = root.current;
    if (board === null) return undefined;
    listen();
    const trail: Stop[] = [];

    const onFocusIn = (event: FocusEvent): void => {
      const target = event.target;
      if (!(target instanceof HTMLElement)) return;
      const home = target.closest<HTMLElement>(`[${FOCUS_HOME}]`);
      const index = home === null ? 0 : tabbables(home).indexOf(target);
      if (trail.at(-1)?.element === target) trail.pop();
      trail.push({ element: target, home, index: Math.max(0, index) });
      if (trail.length > TRAIL_MAX) trail.shift();
    };

    const keep = (): void => {
      if (!keyed) return;
      const last = trail.at(-1);
      if (last === undefined) return;
      const active = document.activeElement;
      const lost = active === null || active === document.body || (active === last.element && !focusable(last.element, board));
      if (!lost || focusable(last.element, board)) return;
      const to = landing(trail, board);
      if (to === null) return;
      to.focus({ preventScroll: true });
    };

    const observer = new MutationObserver(keep);
    observer.observe(board, { subtree: true, childList: true, attributes: true, attributeFilter: ["disabled", "tabindex", "hidden"] });
    // The browser's own focus fix-up can drop the focus after the change.
    const onFocusOut = (event: FocusEvent): void => {
      if (event.relatedTarget !== null) return;
      requestAnimationFrame(keep);
    };
    board.addEventListener("focusin", onFocusIn);
    board.addEventListener("focusout", onFocusOut);
    return () => {
      observer.disconnect();
      board.removeEventListener("focusin", onFocusIn);
      board.removeEventListener("focusout", onFocusOut);
    };
  }, [root]);
}
