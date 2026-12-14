// One-card hover and long-press inspect (B22–B24). The caller renders `overlay` beside its trigger
// so the trigger's click capture cannot see it. Hover is settings-gated. A touch held on the trigger
// is its hover (R2617000): the preview, open while the finger stays down; with previews off, the
// sheet; with `onLongPress`, that callback. A hold suppresses its following click. Custom subjects
// render their overlay; `openSheet` opens a sheet directly.

import { useEffect, useLayoutEffect, useMemo, useRef, useSyncExternalStore } from "react";
import type { MouseEvent as ReactMouseEvent, PointerEvent as ReactPointerEvent, ReactElement } from "react";
import type { FaceModel } from "../model.ts";
import { startsOnTermTip } from "../TermTip.tsx";
import { readCardSettings, useCardSettings } from "../settings.ts";
import { readSettings as readPanelSettings, useSetting as usePanelSetting } from "../../settings/store.ts";
import type { Shortcut } from "../../shortcuts/shortcuts.ts";
import { CLICK_SUPPRESS_MS, HOVER_DELAY_MS, LONG_PRESS_MS, LONG_PRESS_SLOP_PX } from "./constants.ts";
import { HoverPreview } from "./HoverPreview.tsx";
import { InspectSheet } from "./InspectSheet.tsx";
import { rectOf, type PreviewPrefer, type Rect } from "./placement.ts";
import { closeHoverFor, closeInspect, inspectSnapshot, openInspect, subscribeInspect } from "./store.ts";
import "./inspect.css";

export type InspectOverlayState = { mode: "hover" | "sheet"; anchor: Rect; close: () => void };

/**
 * `note` is a line printed above the face, in the view's words (R371: "Face down — your opponent can't see this card");
 * `noteDetail` a second line under it (R1046: your own face-down play's reveal timing).
 */
export type InspectSubject = { key: string; face: FaceModel; note?: string; noteDetail?: string };

/** Anything else (a pile): the caller draws the overlay for each mode. */
export type InspectRenderSubject = { key: string; render: (state: InspectOverlayState) => ReactElement | null };

export type InspectOptions = {
  /** Default true: a mouse or pen hover opens the preview (also gated by settings.hoverPreviews). */
  hover?: boolean;
  /**
   * Default true: a touch long-press is the hover (R2617000), the preview while the finger stays
   * down, or the sheet while previews are off; it calls onLongPress instead when given.
   */
  longPress?: boolean;
  /** Default false. True: a mouse's or pen's main button held as long counts too (the hero portrait, R1449). */
  holdAnyPointer?: boolean;
  /**
   * R3893000: on touch devices, a hold opens the inspect sheet directly with full text,
   * bypassing onLongPress and hover previews, while mouse click-and-hold calls onLongPress.
   */
  touchSheet?: boolean;
  onLongPress?: (pointerId?: number | null, pointerType?: string) => boolean | void;
  /** A mouse right-click calls it and prevents the native menu. The deck builder's, and the hero
      portrait's, which acts only while nothing is targeted (R1449): the board's cards leave
      right-click to the drag cancel. */
  onContextMenu?: () => void;
  /** Which side the hover preview tries first; "beside" (B27's order) by default. */
  prefer?: PreviewPrefer;
  /** Default true: overlays show lines of code and the complexity level (E36, R5558000); matches pass false because they are hidden. */
  showLoc?: boolean;
  /** R2126000: the key that opens the inspect view from the focused trigger, which the hover preview names. */
  keyHint?: Shortcut;
};

export type InspectHandlers = {
  onPointerEnter: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerLeave: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerDown: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerMove: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerUp: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerCancel: (event: ReactPointerEvent<HTMLElement>) => void;
  onContextMenu: (event: ReactMouseEvent<HTMLElement>) => void;
  onClickCapture: (event: ReactMouseEvent<HTMLElement>) => void;
};

export type InspectBindings = {
  handlers: InspectHandlers;
  overlay: ReactElement | null;
  open: "hover" | "sheet" | null;
  /** Opens the sheet now on `element`; a no-op for a null subject. */
  openSheet: (element: Element) => void;
};

type Timer = ReturnType<typeof setTimeout>;

type Press = { x: number; y: number; pointerId: number; pointerType: string };

/** R3339000: whether the active device uses a coarse pointer (phone, touchscreen). */
export function isCoarsePointer(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia("(pointer: coarse)").matches;
}

/** idle; pending: a touch is down and its timer runs; fired: the long-press happened. */
type PressState = "idle" | "pending" | "fired";

function noop(): void {}

const NO_OPTIONS: InspectOptions = {};

const NOOP_HANDLERS: InspectHandlers = {
  onPointerEnter: noop,
  onPointerLeave: noop,
  onPointerDown: noop,
  onPointerMove: noop,
  onPointerUp: noop,
  onPointerCancel: noop,
  onContextMenu: noop,
  onClickCapture: noop,
};

/** Both switches that govern the hover preview, read now (handlers and timers outlive a render). */
function hoverAllowed(): boolean {
  return readCardSettings().hoverPreviews && readPanelSettings().hoverPreviews;
}

function hoverPointer(pointerType: string | undefined): boolean {
  return pointerType === undefined || pointerType === "" || pointerType === "mouse" || pointerType === "pen";
}

export function useInspectTrigger(
  subject: InspectSubject | InspectRenderSubject | null,
  options?: InspectOptions,
): InspectBindings {
  const key = subject === null ? null : subject.key;
  const settings = useCardSettings();
  const active = useSyncExternalStore(subscribeInspect, () => inspectSnapshot(key));

  // The latest props, for handlers and timers that outlive the render that made them.
  const live = useRef({ subject, options: options ?? NO_OPTIONS });
  useLayoutEffect(() => {
    live.current = { subject, options: options ?? NO_OPTIONS };
  });

  const timers = useRef<{ hover: Timer | null; press: Timer | null; suppress: Timer | null }>({
    hover: null,
    press: null,
    suppress: null,
  });
  const press = useRef<Press | null>(null);
  const pressState = useRef<PressState>("idle");
  const suppressClick = useRef(false);
  /** The key of the preview this hold opened, so its end never closes one a mouse's hover opened. */
  const holdPreview = useRef<string | null>(null);
  /** R5815000: the element the open preview is anchored to, so only a scroll that moves it closes the preview. */
  const anchorElement = useRef<Element | null>(null);

  const handlers = useMemo<InspectHandlers>(() => {
    const t = timers.current;

    const clearHoverTimer = (): void => {
      if (t.hover !== null) clearTimeout(t.hover);
      t.hover = null;
    };
    const clearPress = (): void => {
      if (t.press !== null) clearTimeout(t.press);
      t.press = null;
      press.current = null;
      if (pressState.current === "pending") pressState.current = "idle";
    };
    const disarmSuppressor = (): void => {
      if (t.suppress !== null) clearTimeout(t.suppress);
      t.suppress = null;
      suppressClick.current = false;
      if (pressState.current === "fired") pressState.current = "idle";
    };
    const armSuppressor = (): void => {
      if (t.suppress !== null) clearTimeout(t.suppress);
      suppressClick.current = true;
      t.suppress = setTimeout(disarmSuppressor, CLICK_SUPPRESS_MS);
    };
    const closeHoldPreview = (): void => {
      const opened = holdPreview.current;
      if (opened === null) return;
      holdPreview.current = null;
      closeHoverFor(opened);
    };

    return {
      onPointerEnter: (event) => {
        const { subject: current, options: opts } = live.current;
        if (current === null || opts.hover === false || !hoverAllowed()) return;
        if (!hoverPointer(event.pointerType)) return;
        clearHoverTimer();
        const element = event.currentTarget;
        const hoverKey = current.key;
        t.hover = setTimeout(() => {
          t.hover = null;
          const now = live.current;
          if (now.subject === null || now.subject.key !== hoverKey) return;
          if (now.options.hover === false || !hoverAllowed() || !element.isConnected) return;
          anchorElement.current = element;
          openInspect({ key: hoverKey, mode: "hover", anchor: rectOf(element) });
        }, HOVER_DELAY_MS);
      },

      onPointerLeave: () => {
        clearHoverTimer();
        const current = live.current.subject;
        if (current !== null) closeHoverFor(current.key);
      },

      onPointerDown: (event) => {
        clearHoverTimer();
        const { subject: current, options: opts } = live.current;
        if (current === null) return;
        closeHoverFor(current.key);
        holdPreview.current = null;
        disarmSuppressor();
        clearPress();
        const isCoarse = isCoarsePointer() || event.pointerType === "touch";
        const holds = event.pointerType === "touch" || isCoarse || (opts.holdAnyPointer === true && event.button === 0);
        if (!holds || opts.longPress === false) return;
        // R2098000: a press that starts on a glossary term showing its rule is that term's long press.
        if (startsOnTermTip(event.target)) return;
        const element = event.currentTarget;
        const pressKey = current.key;
        press.current = { x: event.clientX, y: event.clientY, pointerId: event.pointerId, pointerType: event.pointerType };
        pressState.current = "pending";
        t.press = setTimeout(() => {
          t.press = null;
          const now = live.current;
          if (now.subject === null || now.subject.key !== pressKey || !element.isConnected) {
            press.current = null;
            pressState.current = "idle";
            return;
          }
          const onLongPress = now.options.onLongPress;
          const pointerType = press.current?.pointerType ?? "";
          const isTouch = pointerType === "touch" || (pointerType === "" && isCoarsePointer());
          const effectivePointerType = isTouch ? "touch" : (pointerType || "mouse");
          pressState.current = "fired";
          armSuppressor();
          if (onLongPress !== undefined && (!isTouch || !now.options.touchSheet)) {
            const handled = onLongPress(press.current?.pointerId ?? null, effectivePointerType);
            if (handled !== false) return;
          }
          // R2617000, R3339000, R3893000: a hold is the hover; with previews off or touchSheet on it opens the sheet.
          const previewHold = !now.options.touchSheet && onLongPress === undefined && hoverAllowed();
          if (previewHold) {
            // `press` keeps the start point, so a drift past the slop still ends the look.
            holdPreview.current = pressKey;
            anchorElement.current = element;
            openInspect({ key: pressKey, mode: "hover", anchor: rectOf(element) });
          } else {
            openInspect({ key: pressKey, mode: "sheet", anchor: rectOf(element) });
          }
        }, LONG_PRESS_MS);
      },

      onPointerMove: (event) => {
        const start = press.current;
        if (start === null) return;
        if (event.pointerId !== start.pointerId) return;
        const dx = event.clientX - start.x;
        const dy = event.clientY - start.y;
        if (Math.hypot(dx, dy) <= LONG_PRESS_SLOP_PX) return;
        // Past the slop is a drag.
        closeHoldPreview();
        clearPress();
      },

      onPointerUp: () => {
        closeHoldPreview();
        press.current = null;
        if (pressState.current === "pending") clearPress();
        // The lift's click is on the way, so the swallow window runs from here.
        else if (pressState.current === "fired" && suppressClick.current) armSuppressor();
      },

      onPointerCancel: () => {
        closeHoldPreview();
        clearPress();
        clearHoverTimer();
      },

      onContextMenu: (event) => {
        // Newer browsers send contextmenu as a PointerEvent.
        const native: Event = event.nativeEvent;
        const nativeType = "pointerType" in native ? (native as PointerEvent).pointerType : undefined;
        if (pressState.current !== "idle" || nativeType === "touch") {
          event.preventDefault();
          return;
        }
        const { subject: current, options: opts } = live.current;
        if (current === null || opts.onContextMenu === undefined) return;
        event.preventDefault();
        clearHoverTimer();
        closeHoverFor(current.key);
        opts.onContextMenu();
      },

      onClickCapture: (event) => {
        if (!suppressClick.current) return;
        event.preventDefault();
        event.stopPropagation();
        disarmSuppressor();
      },
    };
  }, []);

  const openSheet = useMemo(
    () =>
      (element: Element): void => {
        const current = live.current.subject;
        if (current === null) return;
        openInspect({ key: current.key, mode: "sheet", anchor: rectOf(element) });
      },
    [],
  );

  useEffect(() => {
    const t = timers.current;
    return () => {
      if (t.hover !== null) clearTimeout(t.hover);
      if (t.press !== null) clearTimeout(t.press);
      if (t.suppress !== null) clearTimeout(t.suppress);
      t.hover = null;
      t.press = null;
      t.suppress = null;
      press.current = null;
      pressState.current = "idle";
      suppressClick.current = false;
      holdPreview.current = null;
    };
  }, []);

  // A card that unmounts, or changes key, takes its overlay with it.
  useEffect(() => {
    if (key === null) return;
    return () => closeInspect(key);
  }, [key]);

  const mode = active === null ? null : active.mode;
  const panelHover = usePanelSetting("hoverPreviews");
  const hoverPreviews = settings.hoverPreviews && panelHover;

  // The page closes open previews; captured scroll includes a scrolled zone. R5815000: only a scroll of a box that
  // holds the card closes it, since that moves the card from under its preview; the log keeping its newest line in
  // view does not, or a resting pointer's preview would close whenever a line arrives.
  useEffect(() => {
    if (key === null || mode !== "hover") return;
    if (!hoverPreviews) {
      closeHoverFor(key);
      return;
    }
    const close = (): void => closeHoverFor(key);
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === "Escape") close();
    };
    const onScroll = (event: Event): void => {
      const anchor = anchorElement.current;
      if (anchor !== null && event.target instanceof Node && !event.target.contains(anchor)) return;
      close();
    };
    const onVisibility = (): void => {
      if (document.visibilityState === "hidden") close();
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("blur", close);
    window.addEventListener("scroll", onScroll, true);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("scroll", onScroll, true);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [key, mode, hoverPreviews]);

  let overlay: ReactElement | null = null;
  if (subject !== null && active !== null) {
    const closeKey = subject.key;
    const close = (): void => closeInspect(closeKey);
    if ("render" in subject) {
      overlay = subject.render({ mode: active.mode, anchor: active.anchor, close });
    } else {
      const face = options?.showLoc === false ? { ...subject.face, loc: null, complexity: null } : subject.face;
      overlay =
        active.mode === "hover" ? (
          <HoverPreview face={face} anchor={active.anchor} prefer={options?.prefer} note={subject.note} noteDetail={subject.noteDetail} keyHint={options?.keyHint} />
        ) : (
          <InspectSheet face={face} onClose={close} note={subject.note} noteDetail={subject.noteDetail} />
        );
    }
  }

  return { handlers: subject === null ? NOOP_HANDLERS : handlers, overlay, open: mode, openSheet };
}
