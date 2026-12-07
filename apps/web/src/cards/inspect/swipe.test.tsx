// Issue #2121 (R2121000): a card or pile sheet closes on a touch swipe down, exactly as Close
// does; a prompt and the mulligan never do. Gestures are pointer events.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState, type ReactElement, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import Prompt from "../../game/Prompt.tsx";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { baseView, card, emptySide, pendingFor } from "../../test/fixtures.ts";
import { setReducedMotion } from "../../test/setup.ts";
import { must } from "../../test/stubServer.ts";
import { faceModel } from "../model.ts";
import { CardListSheet } from "./CardList.tsx";
import { SHEET_DISMISS_DISTANCE, SHEET_DISMISS_VELOCITY, SHEET_DRAG_SLOP_PX, SHEET_FLICK_WINDOW_MS } from "./constants.ts";
import { FaceDownSheet } from "./FaceDown.tsx";
import { InspectSheet } from "./InspectSheet.tsx";
import { SHEET_HANDLE_PROPS, useSheetSwipe } from "./useSheetSwipe.tsx";
import {
  INSPECT_CLOSE,
  INSPECT_FACE,
  INSPECT_FACE_DOWN,
  INSPECT_LIST_CARD,
  INSPECT_LIST_DETAIL,
  INSPECT_LIST_SHEET,
  INSPECT_SCRIM,
  INSPECT_SHEET,
} from "./testids.ts";

const lookup = lookupFromDefs(CATALOG);

function face(defId: string) {
  return faceModel({ defId, def: must(CATALOG[defId], defId), radiant: false });
}

const FACE_A = "core-002";
const FACE_B = "core-019";

/** An opener button plus the sheet while open, closing through the sheet's own `onClose`. */
function Host({ onClose, children }: { onClose: () => void; children: (close: () => void) => ReactNode }): ReactElement {
  const [open, setOpen] = useState(false);
  const close = (): void => {
    onClose();
    setOpen(false);
  };
  return (
    <CatalogContext.Provider value={lookup}>
      <button type="button" onClick={() => setOpen(true)}>
        Open
      </button>
      {open ? children(close) : null}
    </CatalogContext.Provider>
  );
}

const START_Y = 100;
const FAR = START_Y + 600 * SHEET_DISMISS_DISTANCE + 50;
const SHORT = START_Y + 75;

function touch(y: number, x = 100, pointerType = "touch") {
  return { pointerType, pointerId: 1, isPrimary: true, button: 0, clientX: x, clientY: y };
}

/** A second finger, not the one that pressed. */
function other(y: number) {
  return { ...touch(y), pointerId: 2, isPrimary: false };
}

/** jsdom has no layout: every sheet is 600 high before the press, unless a test gives it another height. */
function size(sheet: HTMLElement, height = 600): void {
  Object.defineProperty(sheet, "offsetHeight", { configurable: true, value: height });
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

/** Focus the opener, then click it: the sheet's close has a focus to give back. */
function openSheet(): HTMLElement {
  const opener = screen.getByRole("button", { name: "Open" });
  opener.focus();
  fireEvent.click(opener);
  return opener;
}

function press(target: Element, y: number, x = 100, pointerType = "touch"): void {
  fireEvent.pointerDown(target, touch(y, x, pointerType));
}

function drag(target: Element, y: number, x = 100, pointerType = "touch"): void {
  fireEvent.pointerMove(target, touch(y, x, pointerType));
}

function lift(target: Element, y: number, x = 100, pointerType = "touch"): void {
  fireEvent.pointerUp(target, touch(y, x, pointerType));
}

/** A slow drag: hold, move, stop, lift, so only the distance can close the sheet. */
function slowDragTo(target: Element, y: number, x = 100): void {
  advance(1000);
  drag(target, y, x);
  advance(SHEET_FLICK_WINDOW_MS + 1);
  lift(target, y, x);
}

function pileEntries() {
  return [
    { key: "e1", face: face(FACE_A) },
    { key: "e2", face: face(FACE_B) },
  ];
}

function sheetOf(testid: string, height = 600): HTMLElement {
  const sheet = screen.getByTestId(testid);
  size(sheet, height);
  return sheet;
}

/** How far the sheet is drawn down (inspect.css's `--sheet-drag`). */
function offsetOf(sheet: HTMLElement): string {
  return sheet.style.getPropertyValue("--sheet-drag");
}

/**
 * The hook on a bare sheet, its scrim left out when `scrim` is false. `swipeOf` is the hook, so a test can hand
 * it one loaded afresh.
 */
function BareSheet({
  swipeOf,
  onClose,
  scrim = true,
  children,
}: {
  swipeOf: typeof useSheetSwipe;
  onClose: () => void;
  scrim?: boolean;
  children?: ReactNode;
}): ReactElement {
  const { sheetRef, scrimRef, handlers } = swipeOf(onClose);
  return (
    <>
      {scrim ? <div ref={scrimRef} data-testid={INSPECT_SCRIM} /> : null}
      <div
        ref={sheetRef}
        data-testid={INSPECT_SHEET}
        onPointerDown={handlers.onPointerDown}
        onPointerMove={handlers.onPointerMove}
        onPointerUp={handlers.onPointerUp}
        onPointerCancel={handlers.onPointerCancel}
        onClickCapture={handlers.onClickCapture}
      >
        {children}
      </div>
    </>
  );
}

/** What a run throws, or reports to the window as React does for a handler that throws and jsdom for a listener. */
function thrownBy(run: () => void): unknown[] {
  const errors: unknown[] = [];
  const onError = (event: ErrorEvent): void => {
    errors.push(event.error);
    event.preventDefault();
  };
  window.addEventListener("error", onError);
  try {
    run();
  } catch (cause) {
    errors.push(cause);
  } finally {
    window.removeEventListener("error", onError);
  }
  return errors;
}

/** A finger's touchmove at `y`, cancelable and holding its touch as a browser's does: whether the pan was held off. */
function touchMove(target: Element, y: number): boolean {
  const event = new Event("touchmove", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "touches", { value: [{ clientY: y }] });
  target.dispatchEvent(event);
  return event.defaultPrevented;
}

/** Whether a bare sheet `height` high closes on a press, a move `dy` down `moveMs` later, and a lift `liftMs` after it. */
function closesOn(moveMs: number, dy: number, liftMs: number, height = 600): boolean {
  const onClose = vi.fn();
  render(<BareSheet swipeOf={useSheetSwipe} onClose={onClose} />);
  const sheet = sheetOf(INSPECT_SHEET, height);
  press(sheet, START_Y);
  advance(moveMs);
  drag(sheet, START_Y + dy);
  advance(liftMs);
  lift(sheet, START_Y + dy);
  cleanup();
  return onClose.mock.calls.length > 0;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  setReducedMotion(false);
  __resetSettingsForTests();
  window.localStorage.clear();
});

describe("R2121000 a sheet closes on a swipe down", () => {
  it("R2121000 a drag past SHEET_DISMISS_DISTANCE closes the sheet and gives focus back", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    const opener = openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y);
    slowDragTo(faceEl, FAR);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(opener);
    expect(sheet.isConnected).toBe(false);
    cleanup();

    const onListClose = vi.fn();
    render(
      <Host onClose={onListClose}>
        {(close) => <CardListSheet title="Your graveyard" entries={pileEntries()} onClose={close} />}
      </Host>,
    );
    const listOpener = openSheet();
    sheetOf(INSPECT_LIST_SHEET);
    const tile = screen.getAllByTestId(INSPECT_LIST_CARD)[0];
    if (tile === undefined) throw new Error("no pile tile");
    press(tile, START_Y);
    slowDragTo(tile, FAR);
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(onListClose).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(listOpener);

    openSheet();
    sheetOf(INSPECT_LIST_SHEET);
    const head = document.querySelector<HTMLElement>(".inspect-list-sheet .inspect-list-head");
    if (head === null) throw new Error("no pile header");
    press(head, START_Y);
    slowDragTo(head, FAR);
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(onListClose).toHaveBeenCalledTimes(2);
    cleanup();

    const onFacedownClose = vi.fn();
    render(
      <Host onClose={onFacedownClose}>
        {(close) => <FaceDownSheet cost={2} onClose={close} />}
      </Host>,
    );
    const facedownOpener = openSheet();
    const facedown = sheetOf(INSPECT_FACE_DOWN);
    press(facedown, START_Y);
    slowDragTo(facedown, FAR);
    expect(screen.queryByTestId(INSPECT_FACE_DOWN)).toBeNull();
    expect(onFacedownClose).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(facedownOpener);
  });

  it("R2121000 the sheet follows the finger and the scrim fades; a short slow drag springs back", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    const scrim = screen.getByTestId(INSPECT_SCRIM);
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y);
    advance(1000);
    drag(faceEl, SHORT);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("75px");
    expect(sheet.dataset.swipe).toBe("dragging");
    expect(scrim.dataset.swipe).toBe("dragging");
    expect(scrim.style.opacity).toBe(String(1 - 75 / 600));
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(faceEl, SHORT);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(sheet.dataset.swipe).toBeUndefined();
    expect(scrim.dataset.swipe).toBeUndefined();
    expect(scrim.style.opacity).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
  });

  it("R2121000 a fast flick closes it", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    sheetOf(INSPECT_SHEET);
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y);
    advance(10);
    drag(faceEl, START_Y + 60);
    lift(faceEl, START_Y + 60);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });

  it("R2121000 up or sideways does nothing", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y);
    drag(faceEl, START_Y - 80);
    drag(faceEl, FAR);
    lift(faceEl, FAR);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    press(faceEl, START_Y);
    drag(faceEl, START_Y + 20, 180);
    lift(faceEl, START_Y + 20, 180);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
  });

  it("R2121000 while the content is scrolled down a drag scrolls it instead; the grip still drags", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    sheet.scrollTop = 120;
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y);
    slowDragTo(faceEl, FAR);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    const scrolled = new Event("touchmove", { bubbles: true, cancelable: true });
    faceEl.dispatchEvent(scrolled);
    expect(scrolled.defaultPrevented).toBe(false);

    const grip = sheet.querySelector<HTMLElement>("[data-sheet-handle]");
    if (grip === null) throw new Error("no sheet grip");
    press(grip, START_Y);
    advance(1000);
    drag(grip, FAR);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("200px");
    const held = new Event("touchmove", { bubbles: true, cancelable: true });
    faceEl.dispatchEvent(held);
    expect(held.defaultPrevented).toBe(true);
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(grip, FAR);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(onClose).toHaveBeenCalledTimes(1);
    cleanup();

    const onListClose = vi.fn();
    render(
      <Host onClose={onListClose}>
        {(close) => <CardListSheet title="Your graveyard" entries={pileEntries()} onClose={close} />}
      </Host>,
    );
    openSheet();
    sheetOf(INSPECT_LIST_SHEET);
    const grid = document.querySelector<HTMLElement>(".inspect-list-grid--sheet");
    if (grid === null) throw new Error("no pile grid");
    grid.scrollTop = 120;
    const tile = screen.getAllByTestId(INSPECT_LIST_CARD)[0];
    if (tile === undefined) throw new Error("no pile tile");
    press(tile, START_Y);
    slowDragTo(tile, FAR);
    expect(onListClose).not.toHaveBeenCalled();
    const tileMove = new Event("touchmove", { bubbles: true, cancelable: true });
    tile.dispatchEvent(tileMove);
    expect(tileMove.defaultPrevented).toBe(false);

    const head = document.querySelector<HTMLElement>(".inspect-list-sheet .inspect-list-head");
    if (head === null) throw new Error("no pile header");
    press(head, START_Y);
    advance(1000);
    drag(head, FAR);
    const headMove = new Event("touchmove", { bubbles: true, cancelable: true });
    tile.dispatchEvent(headMove);
    expect(headMove.defaultPrevented).toBe(true);
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(head, FAR);
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(onListClose).toHaveBeenCalledTimes(1);
  });

  it("R2121000 a mouse never drags a sheet", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y, 100, "mouse");
    advance(1000);
    drag(faceEl, FAR, 100, "mouse");
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(faceEl, FAR, 100, "mouse");
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
  });

  it("R2121000 the lift after a drag that springs back clicks nothing", () => {
    render(
      <Host onClose={() => undefined}>
        {(close) => <CardListSheet title="Your graveyard" entries={pileEntries()} onClose={close} />}
      </Host>,
    );
    openSheet();
    sheetOf(INSPECT_LIST_SHEET);
    const tile = screen.getAllByTestId(INSPECT_LIST_CARD)[0];
    if (tile === undefined) throw new Error("no pile tile");
    press(tile, START_Y);
    slowDragTo(tile, SHORT);
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_LIST_DETAIL)).toBeNull();
    fireEvent.click(tile, { detail: 1 });
    expect(screen.queryByTestId(INSPECT_LIST_DETAIL)).toBeNull();
    fireEvent.click(tile, { detail: 1 });
    expect(screen.getByTestId(INSPECT_LIST_DETAIL)).toBeInTheDocument();
  });

  it("R2121000 under Reduce motion nothing follows, and a swipe past the threshold closes at once", () => {
    setReducedMotion(true);
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    const scrim = screen.getByTestId(INSPECT_SCRIM);
    const faceEl = screen.getByTestId(INSPECT_FACE);
    press(faceEl, START_Y);
    advance(1000);
    drag(faceEl, FAR);
    expect(sheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(scrim.style.opacity).toBe("");
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(faceEl, FAR);
    expect(onClose).toHaveBeenCalledTimes(1);

    openSheet();
    const again = sheetOf(INSPECT_SHEET);
    const faceAgain = screen.getByTestId(INSPECT_FACE);
    press(faceAgain, START_Y);
    slowDragTo(faceAgain, SHORT);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(again.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
    cleanup();

    setReducedMotion(false);
    writeSettings({ reduceMotion: true });
    const onPanelClose = vi.fn();
    render(
      <Host onClose={onPanelClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const panelSheet = sheetOf(INSPECT_SHEET);
    const panelScrim = screen.getByTestId(INSPECT_SCRIM);
    const panelFace = screen.getByTestId(INSPECT_FACE);
    press(panelFace, START_Y);
    advance(1000);
    drag(panelFace, FAR);
    expect(panelSheet.style.getPropertyValue("--sheet-drag")).toBe("");
    expect(panelScrim.style.opacity).toBe("");
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(panelFace, FAR);
    expect(onPanelClose).toHaveBeenCalledTimes(1);

    openSheet();
    sheetOf(INSPECT_SHEET);
    const shortFace = screen.getByTestId(INSPECT_FACE);
    press(shortFace, START_Y);
    slowDragTo(shortFace, SHORT);
    expect(onPanelClose).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
  });

  it("R2121000 a Prompt and the mulligan can't be swiped away", () => {
    const onAction = vi.fn();
    render(
      <Prompt
        view={baseView({
          pending: pendingFor("discover", [
            { key: "mode:core-043", label: "Flood", defId: "core-043" },
            { key: "mode:core-055", label: "Archivist", defId: "core-055" },
            { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
          ]),
        })}
        onAction={onAction}
      />,
    );
    const modal = screen.getByTestId("prompt-modal");
    press(modal, START_Y);
    slowDragTo(modal, FAR);
    expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
    expect(onAction).not.toHaveBeenCalled();
    expect(modal.querySelector("[data-sheet-handle]")).toBeNull();
    expect(modal.style.getPropertyValue("--sheet-drag")).toBe("");
    cleanup();

    render(
      <Prompt
        view={baseView({
          you: emptySide("p1", {
            hand: [
              card({ instanceId: "h1", defId: FACE_A }),
              card({ instanceId: "h2", defId: FACE_B }),
            ],
          }),
          pending: pendingFor(
            "mulligan",
            [
              { key: "h1", label: "One", instanceId: "h1" },
              { key: "h2", label: "Two", instanceId: "h2" },
            ],
            { min: 0, max: 2 },
          ),
        })}
        onAction={onAction}
      />,
    );
    const mulligan = screen.getByTestId("prompt-modal");
    expect(mulligan.getAttribute("data-prompt-kind")).toBe("mulligan");
    press(mulligan, START_Y);
    slowDragTo(mulligan, FAR);
    expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
    expect(onAction).not.toHaveBeenCalled();
    expect(mulligan.querySelector("[data-sheet-handle]")).toBeNull();
    expect(mulligan.style.getPropertyValue("--sheet-drag")).toBe("");
  });

  it("R2121000 the sheets stay inside the safe-area insets and pan only off a handle", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "inspect.css"), "utf8").replace(
      /\/\*[\s\S]*?\*\//g,
      "",
    );
    const sheet = /\n\.inspect-sheet \{([^}]*)\}/.exec(css)?.[1];
    if (sheet === undefined) throw new Error("no top-level .inspect-sheet");
    expect(sheet).toContain("safe-area-inset-top");
    expect(sheet).toContain("--sheet-drag");
    const list = /\n\.inspect-list-sheet \{([^}]*)\}/.exec(css)?.[1];
    if (list === undefined) throw new Error("no top-level .inspect-list-sheet");
    for (const inset of [
      "safe-area-inset-top",
      "safe-area-inset-right",
      "safe-area-inset-bottom",
      "safe-area-inset-left",
    ]) {
      expect(list).toContain(inset);
    }
    expect(list).toContain("--sheet-drag");
    const handle = /\[data-sheet-handle\] \{([^}]*)\}/.exec(css)?.[1];
    if (handle === undefined) throw new Error("no [data-sheet-handle] block");
    expect(handle).toContain("touch-action: none");
  });

  it("R2121000 the hook as a page load builds it drags from the grip while the sheet is scrolled", async () => {
    // The handle's selector and the property the drag writes are built as the module loads, so it is loaded
    // afresh inside the test (`vi.resetModules()`): Stryker runs a mutant of a value built at load only against
    // the tests that load its module (#3518), which this file's own import is not.
    vi.resetModules();
    const fresh = await import("./useSheetSwipe.tsx");
    const onClose = vi.fn();
    render(
      <BareSheet swipeOf={fresh.useSheetSwipe} onClose={onClose}>
        <fresh.SheetGrip />
      </BareSheet>,
    );
    const sheet = sheetOf(INSPECT_SHEET);
    sheet.scrollTop = 120;
    const grip = sheet.querySelector("[data-sheet-handle]");
    if (grip === null) throw new Error("no sheet grip");
    press(grip, START_Y);
    advance(1000);
    drag(grip, FAR);
    expect(offsetOf(sheet)).toBe(`${String(FAR - START_Y)}px`);
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(grip, FAR);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("R2121000 a press on a portalled child never drags the sheet, even on a handle", () => {
    const onClose = vi.fn();
    render(
      <BareSheet swipeOf={useSheetSwipe} onClose={onClose}>
        {createPortal(<span data-testid="portalled" {...SHEET_HANDLE_PROPS} />, document.body)}
      </BareSheet>,
    );
    const sheet = sheetOf(INSPECT_SHEET);
    const portalled = screen.getByTestId("portalled");
    expect(sheet.contains(portalled)).toBe(false);
    press(portalled, START_Y);
    advance(1000);
    drag(portalled, FAR);
    expect(offsetOf(sheet)).toBe("");
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(portalled, FAR);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("R2121000 a sheet with no scrim still follows, springs back and closes, throwing nothing", () => {
    const onClose = vi.fn();
    render(<BareSheet swipeOf={useSheetSwipe} onClose={onClose} scrim={false} />);
    const sheet = sheetOf(INSPECT_SHEET);
    expect(
      thrownBy(() => {
        press(sheet, START_Y);
        advance(1000);
        drag(sheet, SHORT);
      }),
    ).toEqual([]);
    expect(offsetOf(sheet)).toBe(`${String(SHORT - START_Y)}px`);
    expect(
      thrownBy(() => {
        advance(SHEET_FLICK_WINDOW_MS + 1);
        lift(sheet, SHORT);
      }),
    ).toEqual([]);
    expect(offsetOf(sheet)).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    expect(
      thrownBy(() => {
        press(sheet, START_Y);
        slowDragTo(sheet, FAR);
      }),
    ).toEqual([]);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("R2121000 only a finger that may still drag the sheet down, or drags it, holds off the browser's pan", () => {
    render(<BareSheet swipeOf={useSheetSwipe} onClose={vi.fn()} />);
    const sheet = sheetOf(INSPECT_SHEET);
    press(sheet, START_Y);
    // Inside the slop: down may yet drag, so the pan waits; up or level is the content's.
    expect(touchMove(sheet, START_Y - 5)).toBe(false);
    expect(touchMove(sheet, START_Y)).toBe(false);
    expect(touchMove(sheet, START_Y + 5)).toBe(true);
    // Sideways first: the whole gesture is left alone, down or not.
    drag(sheet, START_Y + 5, 100 + 4 * SHEET_DRAG_SLOP_PX);
    expect(touchMove(sheet, START_Y + 20)).toBe(false);
    lift(sheet, START_Y + 20, 100 + 4 * SHEET_DRAG_SLOP_PX);
    // Dragging: every move is the sheet's, up included.
    press(sheet, START_Y);
    drag(sheet, SHORT);
    expect(touchMove(sheet, START_Y - 5)).toBe(true);
  });

  it("R2121000 a sheet closed on ✕ mid-press leaves no listener behind", () => {
    const onClose = vi.fn();
    render(
      <Host onClose={onClose}>
        {(close) => <InspectSheet face={face(FACE_A)} onClose={close} />}
      </Host>,
    );
    openSheet();
    const sheet = sheetOf(INSPECT_SHEET);
    press(sheet, START_Y);
    expect(touchMove(sheet, START_Y + 5)).toBe(true);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(sheet.isConnected).toBe(false);
    expect(touchMove(sheet, START_Y + 5)).toBe(false);
  });

  it("R2121000 only the pressing finger moves, lifts or cancels the drag", () => {
    const onClose = vi.fn();
    render(<BareSheet swipeOf={useSheetSwipe} onClose={onClose} />);
    const sheet = sheetOf(INSPECT_SHEET);
    const held = `${String(SHORT - START_Y)}px`;
    press(sheet, START_Y);
    advance(1000);
    drag(sheet, SHORT);
    expect(offsetOf(sheet)).toBe(held);
    fireEvent.pointerMove(sheet, other(FAR));
    expect(offsetOf(sheet)).toBe(held);
    fireEvent.pointerUp(sheet, other(FAR));
    expect(offsetOf(sheet)).toBe(held);
    fireEvent.pointerCancel(sheet, other(FAR));
    expect(offsetOf(sheet)).toBe(held);
    expect(onClose).not.toHaveBeenCalled();
    // The browser took the pressing finger: the sheet springs back and the drag is over.
    fireEvent.pointerCancel(sheet, touch(SHORT));
    expect(offsetOf(sheet)).toBe("");
    expect(sheet.dataset.swipe).toBeUndefined();
    drag(sheet, FAR);
    lift(sheet, FAR);
    expect(offsetOf(sheet)).toBe("");
    expect(onClose).not.toHaveBeenCalled();
    // A cancel with no drag (a press the content's scroll took) throws nothing.
    expect(
      thrownBy(() => {
        fireEvent.pointerCancel(sheet, touch(FAR));
      }),
    ).toEqual([]);
  });

  it("R2121000 a move commits only past SHEET_DRAG_SLOP_PX, as far sideways as down is sideways, and a drag follows back inside the slop", () => {
    const onClose = vi.fn();
    render(<BareSheet swipeOf={useSheetSwipe} onClose={onClose} />);
    const sheet = sheetOf(INSPECT_SHEET);
    press(sheet, START_Y);
    drag(sheet, START_Y + SHEET_DRAG_SLOP_PX);
    expect(offsetOf(sheet)).toBe("");
    drag(sheet, START_Y + SHEET_DRAG_SLOP_PX + 1);
    expect(offsetOf(sheet)).toBe(`${String(SHEET_DRAG_SLOP_PX + 1)}px`);
    // Committed: back inside the slop, the sheet still follows.
    drag(sheet, START_Y + 2);
    expect(offsetOf(sheet)).toBe("2px");
    lift(sheet, START_Y + 2);
    expect(offsetOf(sheet)).toBe("");

    press(sheet, START_Y);
    drag(sheet, START_Y + SHEET_DRAG_SLOP_PX, 100 + SHEET_DRAG_SLOP_PX);
    drag(sheet, FAR);
    expect(offsetOf(sheet)).toBe("");
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(sheet, FAR);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("R2121000 a flick closes when it is lifted within SHEET_FLICK_WINDOW_MS of its last move, and a slower or later lift springs back", () => {
    const flick = { ms: 10, dy: 60 };
    expect(flick.dy / flick.ms).toBeGreaterThan(SHEET_DISMISS_VELOCITY);
    expect(flick.dy).toBeLessThan(600 * SHEET_DISMISS_DISTANCE);
    expect(closesOn(flick.ms, flick.dy, 0)).toBe(true);
    expect(closesOn(flick.ms, flick.dy, SHEET_FLICK_WINDOW_MS)).toBe(true);
    expect(closesOn(flick.ms, flick.dy, SHEET_FLICK_WINDOW_MS + 1)).toBe(false);
    // At half SHEET_DISMISS_VELOCITY, lifted at once.
    expect(closesOn((2 * flick.dy) / SHEET_DISMISS_VELOCITY, flick.dy, 0)).toBe(false);
    // A move in the press's own ms has no speed to measure.
    expect(closesOn(0, SHORT - START_Y, 0)).toBe(false);
  });

  it("R2121000 a sheet let go exactly at the distance or exactly at the speed springs back, and one past either closes", () => {
    const at = 600 * SHEET_DISMISS_DISTANCE;
    // Moved slowly and lifted past the flick window: only the distance decides.
    expect(closesOn(1000, at, SHEET_FLICK_WINDOW_MS + 1)).toBe(false);
    expect(closesOn(1000, at + 1, SHEET_FLICK_WINDOW_MS + 1)).toBe(true);
    // Short of the distance and lifted at once: only the speed decides.
    const ms = 100;
    expect(SHEET_DISMISS_VELOCITY * ms + 1).toBeLessThan(at);
    expect(closesOn(ms, SHEET_DISMISS_VELOCITY * ms, 0)).toBe(false);
    expect(closesOn(ms, SHEET_DISMISS_VELOCITY * ms + 1, 0)).toBe(true);
  });

  it("R2121000 a sheet with no height keeps its scrim unfaded, and only a flick closes it", () => {
    const onClose = vi.fn();
    render(<BareSheet swipeOf={useSheetSwipe} onClose={onClose} />);
    const sheet = sheetOf(INSPECT_SHEET, 0);
    const scrim = screen.getByTestId(INSPECT_SCRIM);
    press(sheet, START_Y);
    advance(1000);
    drag(sheet, FAR);
    expect(offsetOf(sheet)).toBe(`${String(FAR - START_Y)}px`);
    expect(scrim.style.opacity).toBe("1");
    advance(SHEET_FLICK_WINDOW_MS + 1);
    lift(sheet, FAR);
    expect(onClose).not.toHaveBeenCalled();
    cleanup();
    expect(closesOn(10, 60, 0, 0)).toBe(true);
  });

  it("R2121000 only the click a spring-back lifts into is swallowed", () => {
    const onTap = vi.fn();
    render(
      <BareSheet swipeOf={useSheetSwipe} onClose={vi.fn()}>
        <button type="button" onClick={onTap}>
          Tap
        </button>
      </BareSheet>,
    );
    sheetOf(INSPECT_SHEET);
    const button = screen.getByRole("button", { name: "Tap" });
    const springBack = (): void => {
      press(button, START_Y);
      slowDragTo(button, SHORT);
    };
    // Before any press, a click is the player's.
    expect(fireEvent.click(button, { detail: 1 })).toBe(true);
    expect(onTap).toHaveBeenCalledTimes(1);
    // The click a spring-back lifts into goes nowhere, its default prevented.
    springBack();
    expect(fireEvent.click(button, { detail: 1 })).toBe(false);
    expect(onTap).toHaveBeenCalledTimes(1);
    // A spring-back no click followed: the next tap's click is the player's.
    springBack();
    press(button, START_Y);
    lift(button, START_Y);
    expect(fireEvent.click(button, { detail: 1 })).toBe(true);
    expect(onTap).toHaveBeenCalledTimes(2);
    // A keyboard's click (detail 0) after a spring-back is the player's too.
    springBack();
    expect(fireEvent.click(button, { detail: 0 })).toBe(true);
    expect(onTap).toHaveBeenCalledTimes(3);
  });
});
