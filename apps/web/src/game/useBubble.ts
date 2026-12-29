// The bubble a modifier badge (R169, #2321), a folded "+n" keyword list (#6896), the title-only badges
// (#6988, badgeBubble.tsx) and the hero tray's overflow list (#2877) open on a press: where it
// sits (`bubblePlacement`), when it opens and when it goes. One badge's state, shared so all read one way.
// The portal itself is the shared `TouchBubble` (badgeBubble.tsx); the modifier-list panel keeps its own
// panel and only adopts the close below (`useBubbleClose`).

import { useEffect, useId, useRef, useState, type CSSProperties, type FocusEvent, type RefObject } from "react";

/** The gutter the bubble keeps from the viewport's edges, and its gap from the badge (px). */
const EDGE = 16;
const GAP = 6;
/** The bubble's widest, before the viewport narrows it (px): a phone's 390 leaves 358. */
const BUBBLE_MAX = 320;

/**
 * Where a bubble sits: under its badge in the top half of the screen, over it in the bottom
 * half. The hero tray's overflow list (#2877) uses the hook, so it opens here too. The bubble's
 * height is capped at the room on that side (#10108), so a tall list scrolls in its own box
 * instead of crossing the viewport edge; a badge flush to the edge leaves room for none.
 */
export function bubblePlacement(badge: DOMRect): CSSProperties {
  const width = Math.min(BUBBLE_MAX, window.innerWidth - 2 * EDGE);
  const left = Math.max(EDGE, Math.min(badge.left, window.innerWidth - EDGE - width));
  const below = badge.top + badge.height / 2 < window.innerHeight / 2;
  return below
    ? { left, top: badge.bottom + GAP, maxWidth: width, maxHeight: Math.max(0, window.innerHeight - badge.bottom - GAP - EDGE) }
    : { left, bottom: window.innerHeight - badge.top + GAP, maxWidth: width, maxHeight: Math.max(0, badge.top - GAP - EDGE) };
}

export interface BubbleState<T extends HTMLElement> {
  /** The bubble's place while it is open, else null. */
  at: CSSProperties | null;
  open: boolean;
  bubbleId: string;
  /** The badge's ref and the bubble's. */
  badge: RefObject<T | null>;
  bubble: RefObject<HTMLSpanElement | null>;
  /** Opens the bubble beside the badge, or closes it when open. */
  toggle: () => void;
  /** Focus leaving for anything but the bubble (Tab away) closes it; a touch screen may never focus the badge, and there the tap elsewhere closes it instead. */
  onBlur: (event: FocusEvent<T>) => void;
}

/**
 * What closes an open bubble or bubble-like panel: a press outside every ref given, a resize or a
 * capturing scroll that does not come from inside one of them. The modifier-list panel adopts the press alone (`closeOn: "press"`) and keeps its own Escape key; every bubble
 * reaches it through `useBubble`.
 */
export function useBubbleClose(
  open: boolean,
  onClose: () => void,
  refs: readonly RefObject<HTMLElement | null>[],
  /** `press` closes on an outside press alone: for a panel that stays put (`position: fixed`), which a resize or a scroll elsewhere (the game log following its newest line) leaves where it was. */
  closeOn: "press" | "press-resize-scroll" = "press-resize-scroll",
): void {
  useEffect(() => {
    if (!open) return;
    function close(): void {
      onClose();
    }
    function inside(target: EventTarget | null): boolean {
      return target instanceof Node && refs.some((ref) => ref.current?.contains(target) === true);
    }
    function onPointer(event: PointerEvent): void {
      if (!(event.target instanceof Node)) return;
      if (inside(event.target)) return;
      close();
    }
    // The capture phase sees every descendant's scroll: one inside the panel or bubble itself (a long
    // modifier list scrolling in its own box) is the reader reading, not the page moving away.
    function onScroll(event: Event): void {
      if (inside(event.target)) return;
      close();
    }
    window.addEventListener("pointerdown", onPointer);
    if (closeOn === "press") {
      return () => {
        window.removeEventListener("pointerdown", onPointer);
      };
    }
    // The bubble is placed once; a scroll or a resize would leave it behind, so it goes.
    window.addEventListener("resize", close);
    window.addEventListener("scroll", onScroll, true);
    return () => {
      window.removeEventListener("pointerdown", onPointer);
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", onScroll, true);
    };
  }, [open, onClose, refs, closeOn]);
}

export function useBubble<T extends HTMLElement>(): BubbleState<T> {
  const [at, setAt] = useState<CSSProperties | null>(null);
  const bubbleId = useId();
  const badge = useRef<T>(null);
  const bubble = useRef<HTMLSpanElement>(null);
  const open = at !== null;

  useBubbleClose(open, () => setAt(null), [badge, bubble]);

  return {
    at,
    open,
    bubbleId,
    badge,
    bubble,
    toggle: () => {
      const rect = badge.current?.getBoundingClientRect();
      setAt(open || rect === undefined ? null : bubblePlacement(rect));
    },
    onBlur: (event) => {
      if (open && !(event.relatedTarget instanceof Node && bubble.current?.contains(event.relatedTarget) === true)) setAt(null);
    },
  };
}
