// The one inspect overlay the page may show (B23), and the plumbing every overlay shares.
// One module-level `{ key, mode, anchor }`: each trigger's snapshot is null unless the open overlay
// is its own, so opening one card's preview re-renders that card alone. A mounted CardDetail
// registers its close callback here, so `closeInspect()` reaches it.

import { useLayoutEffect, useRef } from "react";
import type { MouseEvent as ReactMouseEvent, RefObject, SyntheticEvent } from "react";
import { useTopBackLayer } from "../../net/backLayers.ts";
import { CLICK_SUPPRESS_MS } from "./constants.ts";
import type { Rect } from "./placement.ts";
// R3221000: every modal overlay's `.inspect-scrim` takes the dialogs' colour from their sheet, which each
// overlay, all of them reading this module, loads here.
import "../../game/dialog.css";

type InspectMode = "hover" | "sheet";
/** `pinMs`: R8685000, a touch hold's preview, which turns into the sheet after that many ms more of the hold. */
type ActiveInspect = { readonly key: string; readonly mode: InspectMode; readonly anchor: Rect; readonly pinMs?: number };

let active: ActiveInspect | null = null;
let detail: { readonly key: string; readonly close: () => void } | null = null;
const listeners = new Set<() => void>();

function emit(): void {
  for (const listener of [...listeners]) listener();
}

export function subscribeInspect(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Stable while nothing changes. */
export function inspectSnapshot(key: string | null): ActiveInspect | null {
  return key !== null && active !== null && active.key === key ? active : null;
}

export function openInspect(next: ActiveInspect): void {
  closeInspect();
  active = next;
  emit();
}

export function closeInspect(key?: string): void {
  const open = detail;
  if (open !== null && (key === undefined || open.key === key)) {
    detail = null;
    open.close();
  }
  if (active !== null && (key === undefined || active.key === key)) {
    active = null;
    emit();
  }
}

export function closeHoverFor(key: string): void {
  if (active !== null && active.key === key && active.mode === "hover") {
    active = null;
    emit();
  }
}

export function registerDetail(key: string, close: () => void): () => void {
  const entry = { key, close };
  detail = entry;
  return () => {
    if (detail === entry) detail = null;
  };
}

function stop(event: SyntheticEvent): void {
  event.stopPropagation();
}

/**
 * Spread on every overlay's root. React bubbles portal events through the React tree, so without
 * these a click on Close would reach the Zone's or the Card's onClick (B25).
 */
export const OVERLAY_ROOT_PROPS = {
  onClick: stop,
  onDoubleClick: stop,
  onPointerDown: stop,
  onPointerUp: stop,
  onPointerCancel: stop,
  onMouseDown: stop,
  onMouseUp: stop,
  onKeyDown: stop,
  onKeyUp: stop,
  onContextMenu: stop,
  onDragStart: stop,
  onDragEnter: stop,
  onDragOver: stop,
  onDragLeave: stop,
  onDrop: stop,
  onDragEnd: stop,
} as const;

function restoreFocus(element: HTMLElement | null): void {
  if (element !== null && element.isConnected) element.focus();
}

type ModalOverlay = {
  /** Gives focus back, then calls the caller's onClose. */
  close: () => void;
  /**
   * Spread on the overlay's `.inspect-layer` root: `OVERLAY_ROOT_PROPS`, and `data-under` while a layer
   * opened after it is on top. R3221000: the overlay draws at the dialogs' layer, over a menu's dialog it
   * opens from (the card view's Card text), and comes down under a dialog that opens over it (a result
   * that ends the game while a card's detail is open), so the dialog that takes the keys is the one seen.
   */
  layerProps: typeof OVERLAY_ROOT_PROPS & { "data-under"?: "" };
  dismissProps: {
    onPointerDown: () => void;
    onClick: (event: ReactMouseEvent<HTMLElement>) => void;
  };
};

const TABBABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), ' +
  'textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

function tabbablesIn(dialog: Element): HTMLElement[] {
  return [...dialog.querySelectorAll<HTMLElement>(TABBABLE)].filter(
    // `TABBABLE` takes a button for its tag alone: one out of the tab order (a pack resting on its altar) is not a stop.
    (element) => element.tabIndex >= 0 && !element.hasAttribute("hidden") && element.closest("[hidden], [inert]") === null,
  );
}

/**
 * Keeps Tab inside `dialog`, wrapping: both overlays are portalled to the end of <body>, so one Tab
 * from Close would walk into the page under the scrim (B25). Focus on the dialog itself (the pack
 * scene's root holds it from the open, #1757) counts as outside.
 */
function trapTab(event: KeyboardEvent, dialog: Element): void {
  const tabbables = tabbablesIn(dialog);
  const first = tabbables[0];
  const last = tabbables[tabbables.length - 1];
  if (first === undefined || last === undefined) {
    event.preventDefault();
    return;
  }
  const active = document.activeElement;
  const outside = active === null || active === dialog || !dialog.contains(active);
  if (event.shiftKey && (outside || active === first)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (outside || active === last)) {
    event.preventDefault();
    first.focus();
  }
}

/**
 * What the sheet and the detail share: focus in and back, Tab, Escape, the scrim, Close and Back
 * (R2127000). A pointer click begun before the overlay opened is ignored until CLICK_SUPPRESS_MS: after
 * a long-press, the lifting finger's click lands on the new scrim. While `closable` is false (the pack
 * scene while its open request is out, #1757), nothing closes it, as that dialog's disabled Close does.
 */
export function useModalOverlay(
  onClose: () => void,
  focusRef: RefObject<HTMLElement | null>,
  closable = true,
): ModalOverlay {
  const onCloseRef = useRef(onClose);
  const closableRef = useRef(closable);
  const restoreRef = useRef<HTMLElement | null>(null);
  const pressedRef = useRef(false);
  const openedAtRef = useRef(0);

  useLayoutEffect(() => {
    onCloseRef.current = onClose;
    closableRef.current = closable;
  });

  const close = (): void => {
    if (!closableRef.current) return;
    restoreFocus(restoreRef.current);
    onCloseRef.current();
  };
  // R3221000: the keys go to the top layer alone, so a dialog opened over this one takes them first.
  const { isTop, onTop } = useTopBackLayer(close, closable);

  useLayoutEffect(() => {
    const previous = document.activeElement;
    restoreRef.current = previous instanceof HTMLElement && previous !== document.body ? previous : null;
    openedAtRef.current = Date.now();
    // preventScroll: a dialog that scrolls on a short screen opens at its top, whichever of its
    // controls takes the focus (R3221000 moved every Close to the ✕ at the top right).
    focusRef.current?.focus({ preventScroll: true });
    const onKeyDown = (event: KeyboardEvent): void => {
      if (!isTop()) return;
      if (event.key === "Tab") {
        const dialog = focusRef.current?.closest('[role="dialog"]');
        if (dialog !== null && dialog !== undefined) trapTab(event, dialog);
        return;
      }
      if (event.key !== "Escape") return;
      if (!closableRef.current) return;
      // R279, R2098000: Escape over an open reference's or term's tooltip closes the tooltip alone (CardRef.tsx, TermTip.tsx).
      const dialog = focusRef.current?.closest('[role="dialog"]') ?? null;
      if (dialog !== null && dialog.querySelector('[data-ref-open="true"], [data-tip-open="true"]') !== null) return;
      restoreFocus(restoreRef.current);
      onCloseRef.current();
    };
    // Capture, so Escape and Tab are seen before the overlay root stops the event from bubbling.
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      restoreFocus(restoreRef.current);
    };
  }, [focusRef, isTop]);

  return {
    close,
    layerProps: onTop ? OVERLAY_ROOT_PROPS : { ...OVERLAY_ROOT_PROPS, "data-under": "" },
    dismissProps: {
      onPointerDown: () => {
        pressedRef.current = true;
      },
      onClick: (event) => {
        const deliberate =
          pressedRef.current || event.detail === 0 || Date.now() - openedAtRef.current >= CLICK_SUPPRESS_MS;
        pressedRef.current = false;
        if (deliberate) close();
      },
    },
  };
}
