// Carrying a card with a pointer, a finger as a mouse: `game/deckbuilder/DeckDrag.tsx`'s way, for Battlegrounds' table.
// A press on a `[data-bg-drag]` that travels DRAG_THRESHOLD_PX lifts it, a ghost follows the pointer, and it is let go
// at the smallest `[data-bg-drop]` whose box holds the point: the ghost is under the pointer, so a hit test would see
// that. A finger in the hand lifts a card only by moving more up or down than across, since across scrolls the hand
// (battlegrounds.css leaves it `touch-action: pan-x`). Escape, a cancel or a blur drops it back. It reads no rule
// (CLAUDE.md rule 7): what a drop asks for is `moves.ts`'s, and everything it does has a tap's path beside it.

import { useEffect, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import { closeInspect } from "../cards/index.ts";
import { DRAG_THRESHOLD_PX, ghostTranslate } from "../game/drag/model.ts";
import { readSettings } from "../settings/index.ts";
import { bgTestid } from "./testids.ts";

type Point = { x: number; y: number };
type Press = { pointerId: number; start: Point; from: HTMLElement; what: string };
type Flight = { pointerId: number; what: string; pointer: Point };

type BgDragProps = {
  /** `what` is the source's `data-bg-drag`, `where` the drop's `data-bg-drop`. */
  onDrop: (what: string, where: string) => void;
  /** The words the ghost carries. */
  nameOf: (what: string) => string;
  /** What is in the air now, or null once it is let go. */
  onLift?: (what: string | null) => void;
};

function sourceAt(target: EventTarget | null): HTMLElement | null {
  const source = target instanceof Element ? target.closest("[data-bg-drag]") : null;
  return source instanceof HTMLElement ? source : null;
}

function dropAt(point: Point): HTMLElement | null {
  let best: { drop: HTMLElement; area: number } | null = null;
  for (const drop of document.querySelectorAll<HTMLElement>("[data-bg-drop]")) {
    const { left, right, top, bottom, width, height } = drop.getBoundingClientRect();
    if (width <= 0 || height <= 0 || point.x < left || point.x > right || point.y < top || point.y > bottom) continue;
    if (best === null || width * height < best.area) best = { drop, area: width * height };
  }
  return best?.drop ?? null;
}

export default function BgDrag({ onDrop, nameOf, onLift }: BgDragProps): ReactElement | null {
  const [drawn, setDrawn] = useState<Flight | null>(null);
  const ghost = useRef<HTMLDivElement | null>(null);
  const latest = useRef({ onDrop, onLift });
  useLayoutEffect(() => {
    latest.current = { onDrop, onLift };
  });

  useEffect(() => {
    const root = document.documentElement;
    let press: Press | null = null;
    let flight: Flight | null = null;
    let over: HTMLElement | null = null;
    /** The click a drag's release makes is not a press on the card. */
    let swallowClick = false;

    function mark(next: HTMLElement | null): void {
      if (next === over) return;
      over?.removeAttribute("data-drop");
      next?.setAttribute("data-drop", "over");
      over = next;
    }

    function stop(): void {
      press = null;
      if (flight === null) return;
      flight = null;
      root.removeAttribute("data-dragging");
      mark(null);
      swallowClick = true;
      setDrawn(null);
      latest.current.onLift?.(null);
    }

    function onPointerDown(event: PointerEvent): void {
      if (flight !== null) {
        if (event.pointerId !== flight.pointerId) return;
        stop();
      }
      swallowClick = false;
      press = null;
      if (event.button !== 0 || !readSettings().dragToPlay) return;
      const from = sourceAt(event.target);
      if (from === null) return;
      press = { pointerId: event.pointerId, start: { x: event.clientX, y: event.clientY }, from, what: from.dataset["bgDrag"] ?? "" };
      // Never preventDefault: below the threshold this press is a click.
    }

    function onPointerMove(event: PointerEvent): void {
      const pointer = { x: event.clientX, y: event.clientY };
      if (flight !== null) {
        if (event.pointerId !== flight.pointerId) return;
        mark(dropAt(pointer));
        if (ghost.current !== null) ghost.current.style.translate = ghostTranslate(pointer);
        return;
      }
      if (press === null || event.pointerId !== press.pointerId) return;
      const across = Math.abs(pointer.x - press.start.x);
      const down = Math.abs(pointer.y - press.start.y);
      if (Math.hypot(across, down) < DRAG_THRESHOLD_PX) return;
      const { from, what } = press;
      press = null;
      const scrolls = event.pointerType === "touch" && from.closest("[data-bg-scrolls]") !== null && across >= down;
      if (scrolls || !from.isConnected) return;
      // An open preview would sit over the places to drop.
      closeInspect();
      root.setAttribute("data-dragging", "battlegrounds");
      try {
        from.setPointerCapture(event.pointerId);
      } catch {
        // jsdom has no pointer capture, and a pointer that is already gone cannot be captured.
      }
      flight = { pointerId: event.pointerId, what, pointer };
      mark(dropAt(pointer));
      setDrawn(flight);
      latest.current.onLift?.(what);
    }

    function onPointerUp(event: PointerEvent): void {
      if (flight === null) {
        press = null;
        return;
      }
      if (event.pointerId !== flight.pointerId) return;
      const { what } = flight;
      const where = dropAt({ x: event.clientX, y: event.clientY })?.dataset["bgDrop"];
      stop();
      if (where !== undefined) latest.current.onDrop(what, where);
    }

    function onPointerCancel(event: PointerEvent): void {
      if (flight === null || event.pointerId === flight.pointerId) stop();
    }

    function onKeyDown(event: KeyboardEvent): void {
      swallowClick = false;
      if (event.key !== "Escape" || flight === null) return;
      event.stopPropagation();
      stop();
    }

    function onClickCapture(event: MouseEvent): void {
      if (!swallowClick) return;
      swallowClick = false;
      event.stopPropagation();
      event.preventDefault();
    }

    /** A native drag of the card's art would send `pointercancel` mid-drag. */
    function onDragStart(event: DragEvent): void {
      if (sourceAt(event.target) !== null) event.preventDefault();
    }

    /** A finger that has lifted a card must not scroll the hand under it. */
    function onTouchMove(event: TouchEvent): void {
      if (flight !== null && event.cancelable) event.preventDefault();
    }

    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("pointermove", onPointerMove, true);
    window.addEventListener("pointerup", onPointerUp, true);
    window.addEventListener("pointercancel", onPointerCancel, true);
    window.addEventListener("click", onClickCapture, true);
    window.addEventListener("dragstart", onDragStart, true);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("touchmove", onTouchMove, { capture: true, passive: false });
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("pointermove", onPointerMove, true);
      window.removeEventListener("pointerup", onPointerUp, true);
      window.removeEventListener("pointercancel", onPointerCancel, true);
      window.removeEventListener("click", onClickCapture, true);
      window.removeEventListener("dragstart", onDragStart, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("touchmove", onTouchMove, true);
      window.removeEventListener("blur", stop);
      stop();
    };
  }, []);

  if (drawn === null) return null;
  return (
    <div ref={ghost} className="bg-ghost" data-testid={bgTestid.ghost} aria-hidden="true" style={{ translate: ghostTranslate(drawn.pointer) }}>
      {nameOf(drawn.what)}
    </div>
  );
}
