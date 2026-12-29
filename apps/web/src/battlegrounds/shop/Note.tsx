// What a mark on the table means, in words beside it: on a mouse's rest, a finger's hold and the keyboard's focus. None
// of them presses the mark, so a hero power is read without being used. A mark that does nothing else opens it by a tap.

import { useCallback, useEffect, useId, useRef, useState, type CSSProperties, type FocusEvent, type MouseEvent, type PointerEvent, type ReactNode, type RefObject } from "react";

import { CLICK_SUPPRESS_MS, HOVER_DELAY_MS, LONG_PRESS_MS, LONG_PRESS_SLOP_PX } from "../../cards/inspect/constants.ts";
import { hoverPointer } from "../../cards/inspect/hoverGate.ts";
import { TouchBubble } from "../../game/badgeBubble.tsx";
import { bubblePlacement, useBubbleClose } from "../../game/useBubble.ts";
import { NOTE_GAP_PX } from "../config.ts";
import { bgTestid } from "../testids.ts";
import "./note.css";

type NoteHandlers<T extends HTMLElement> = {
  onPointerEnter: (event: PointerEvent<T>) => void;
  onPointerLeave: (event: PointerEvent<T>) => void;
  onPointerDown: (event: PointerEvent<T>) => void;
  onPointerMove: (event: PointerEvent<T>) => void;
  onPointerUp: () => void;
  onPointerCancel: () => void;
  onFocus: (event: FocusEvent<T>) => void;
  onBlur: () => void;
  onClickCapture: (event: MouseEvent<T>) => void;
  onContextMenu: (event: MouseEvent<T>) => void;
};

export type NoteState<T extends HTMLElement> = {
  /** On the mark, with `ref`. */
  handlers: NoteHandlers<T>;
  ref: RefObject<T | null>;
  open: boolean;
  /** The press of a mark whose tap reads it. */
  read: () => void;
  /** The note itself, drawn beside the mark. */
  draw: (words: ReactNode) => ReactNode;
};

/**
 * Beside a mark at the window's left edge, so the column it stands in stays in sight; else over or under it. A note
 * takes no press, so it cannot scroll: `bubblePlacement`'s height cap would only spill its words out of its box (#10108).
 */
function placeOf(rect: DOMRect, beside: boolean): CSSProperties {
  const { maxHeight: _maxHeight, ...placed } = bubblePlacement(rect);
  if (!beside || window.innerWidth < window.innerHeight) return placed;
  const { left: _left, ...rest } = placed;
  const up = rect.top + rect.height / 2 >= window.innerHeight / 2;
  return { ...rest, left: rect.right + NOTE_GAP_PX, ...(up ? { bottom: window.innerHeight - rect.bottom } : { top: rect.top }) };
}

export function useNote<T extends HTMLElement>({ beside = false }: { beside?: boolean } = {}): NoteState<T> {
  const [at, setAt] = useState<CSSProperties | null>(null);
  const ref = useRef<T | null>(null);
  const bubble = useRef<HTMLSpanElement | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const start = useRef<{ x: number; y: number } | null>(null);
  /** The click a hold's release makes is not a press on the mark. */
  const heldAt = useRef(0);
  const id = useId();
  const [refs] = useState(() => [ref, bubble]);
  const openAtPress = useRef(false);

  const close = useCallback((): void => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
    setAt(null);
  }, []);
  const show = useCallback((): void => {
    const rect = ref.current?.getBoundingClientRect();
    if (rect !== undefined) setAt(placeOf(rect, beside));
  }, [beside]);
  const wait = useCallback(
    (ms: number, after?: () => void): void => {
      if (timer.current !== null) clearTimeout(timer.current);
      timer.current = setTimeout(() => {
        show();
        after?.();
      }, ms);
    },
    [show],
  );
  useEffect(
    () => () => {
      if (timer.current !== null) clearTimeout(timer.current);
    },
    [],
  );
  useBubbleClose(at !== null, close, refs);

  const handlers: NoteHandlers<T> = {
    onPointerEnter: (event) => {
      if (hoverPointer(event.pointerType) && event.buttons === 0) wait(HOVER_DELAY_MS);
    },
    onPointerLeave: (event) => {
      if (hoverPointer(event.pointerType)) close();
    },
    onPointerDown: (event) => {
      openAtPress.current = at !== null && !hoverPointer(event.pointerType);
      close();
      if (hoverPointer(event.pointerType)) return;
      start.current = { x: event.clientX, y: event.clientY };
      wait(LONG_PRESS_MS, () => {
        heldAt.current = Date.now();
      });
    },
    onPointerMove: (event) => {
      const from = start.current;
      if (from === null || timer.current === null || hoverPointer(event.pointerType)) return;
      if (Math.hypot(event.clientX - from.x, event.clientY - from.y) > LONG_PRESS_SLOP_PX) {
        clearTimeout(timer.current);
        timer.current = null;
      }
    },
    onPointerUp: () => {
      if (timer.current !== null) clearTimeout(timer.current);
      timer.current = null;
      if (heldAt.current > 0) heldAt.current = Date.now();
    },
    onPointerCancel: close,
    onFocus: (event) => {
      if (event.currentTarget.matches(":focus-visible")) show();
    },
    onBlur: close,
    onClickCapture: (event) => {
      const held = Date.now() - heldAt.current < CLICK_SUPPRESS_MS;
      heldAt.current = 0;
      if (!held) return;
      event.preventDefault();
      event.stopPropagation();
    },
    onContextMenu: (event) => {
      if (start.current !== null) event.preventDefault();
    },
  };
  return {
    handlers,
    ref,
    open: at !== null,
    read: () => {
      if (openAtPress.current) close();
      else show();
    },
    draw: (words) => <TouchBubble at={at} bubbleId={id} bubbleRef={bubble} testid={bgTestid.note} className="bg-note" note={words} stopBubblePress />,
  };
}
