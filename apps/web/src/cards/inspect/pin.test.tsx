// R8685000: a touch hold kept PIN_HOLD_MS past its preview (R2617000) pins the card: its inspect sheet opens and
// stays after the lift. The preview says so while the hold runs; a shorter look still closes on the lift.
// R8845000: that longer hold is 5,000 ms, so the sheet opens 5,450 ms after the finger lands.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { testid } from "../../game/contract.ts";
import { renderBoard } from "../../test/board.tsx";
import { fullBoardView } from "../../test/fixtures.ts";
import { must } from "../../test/stubServer.ts";
import { faceModel } from "../model.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../settings.ts";
import { CLICK_SUPPRESS_MS, LONG_PRESS_MS, LONG_PRESS_SLOP_PX, PIN_HOLD_MS } from "./constants.ts";
import { closeInspect, useInspectTrigger, type InspectOptions } from "./index.ts";
import { INSPECT_HOVER, INSPECT_PIN, INSPECT_SHEET } from "./testids.ts";

const X = 100;
const Y = 100;

function touch(x = X, y = Y): PointerEventInit {
  return { clientX: x, clientY: y, pointerId: 1, isPrimary: true, button: 0, pointerType: "touch" };
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function open(): string[] {
  return [INSPECT_HOVER, INSPECT_SHEET].filter((id) => screen.queryByTestId(id) !== null);
}

function Trigger({ options, onClick }: { options?: InspectOptions; onClick?: () => void }): ReactElement {
  const def = must(CATALOG["core-043"], "core-043 in the catalog");
  const inspect = useInspectTrigger({ key: "pin", face: faceModel({ defId: "core-043", def, radiant: false }) }, options);
  return (
    <>
      <div data-testid="t" {...inspect.handlers} onClick={onClick}>
        {def.name}
      </div>
      {inspect.overlay}
    </>
  );
}

beforeEach(() => {
  vi.useFakeTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
});

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.useRealTimers();
});

describe("a long hold pins the card (R8685000)", () => {
  it("R8685000 a hold's preview says that holding on pins the card, and a mouse's hover preview does not", () => {
    render(<Trigger />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS);
    const pin = screen.getByTestId(INSPECT_PIN);
    expect(pin.textContent).toBe("Keep holding to pin the card");
    expect(pin.style.getPropertyValue("--pin-ms")).toBe(`${String(PIN_HOLD_MS)}ms`);
    fireEvent.pointerUp(trigger, touch());
    expect(open()).toEqual([]);

    fireEvent.pointerEnter(trigger, { pointerType: "mouse" });
    advance(LONG_PRESS_MS);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_PIN)).toBeNull();
  });

  it("R8685000 a hold kept PIN_HOLD_MS past its preview opens the sheet, which stays after the lift and swallows its click", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger onClick={onClick} />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS);
    expect(open()).toEqual([INSPECT_HOVER]);
    advance(PIN_HOLD_MS - 1);
    expect(open(), "not yet").toEqual([INSPECT_HOVER]);
    advance(1);
    expect(open()).toEqual([INSPECT_SHEET]);
    fireEvent.pointerUp(trigger, touch());
    fireEvent.click(trigger);
    expect(onClick).not.toHaveBeenCalled();
    expect(open(), "pinned past the lift").toEqual([INSPECT_SHEET]);
  });

  it("R8685000 a hold lifted before the pin closes its preview and opens nothing later", () => {
    render(<Trigger />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS + PIN_HOLD_MS - 1);
    fireEvent.pointerUp(trigger, touch());
    expect(open()).toEqual([]);
    advance(PIN_HOLD_MS);
    expect(open()).toEqual([]);
  });

  it("R8685000 a look held past CLICK_SUPPRESS_MS but short of the pin still swallows its lift's click", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger onClick={onClick} />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS + CLICK_SUPPRESS_MS + 1);
    expect(LONG_PRESS_MS + CLICK_SUPPRESS_MS + 1).toBeLessThan(LONG_PRESS_MS + PIN_HOLD_MS);
    fireEvent.pointerUp(trigger, touch());
    fireEvent.click(trigger);
    expect(onClick, "the lift's click").not.toHaveBeenCalled();
    fireEvent.click(trigger);
    expect(onClick, "the next tap").toHaveBeenCalledTimes(1);
  });

  it("R8685000 a drag past the slop or a cancel ends the hold before it pins", () => {
    render(<Trigger />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS);
    fireEvent.pointerMove(trigger, touch(X + LONG_PRESS_SLOP_PX + 1, Y));
    advance(PIN_HOLD_MS);
    expect(open(), "dragged").toEqual([]);

    fireEvent.pointerUp(trigger, touch());
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS);
    fireEvent.pointerCancel(trigger, touch());
    advance(PIN_HOLD_MS);
    expect(open(), "cancelled").toEqual([]);
  });

  it("R8685000 onLongPress keeps its hold, which never pins", () => {
    const onLongPress = vi.fn<() => void>();
    render(<Trigger options={{ onLongPress }} />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(LONG_PRESS_MS + PIN_HOLD_MS);
    expect(onLongPress).toHaveBeenCalledTimes(1);
    expect(open()).toEqual([]);
  });

  it("R8685000 a long hold on a board's hand card pins its sheet", () => {
    const view = fullBoardView();
    const card = must(Array.isArray(view.you.hand) ? view.you.hand[0] : null, "a hand card");
    renderBoard(view);
    const el = screen.getByTestId(testid.handCard(card.instanceId));
    fireEvent.pointerDown(el, touch());
    advance(LONG_PRESS_MS + PIN_HOLD_MS);
    fireEvent.pointerUp(el, touch());
    expect(open()).toEqual([INSPECT_SHEET]);
  });
});

// Literal times, not the constants: these fail if the hold's length changes.
describe("the pin takes a longer hold (R8747000)", () => {
  it("R8747000 a touch held 2,850 ms still shows only the preview", () => {
    render(<Trigger />);
    fireEvent.pointerDown(screen.getByTestId("t"), touch());
    advance(2850);
    expect(open()).toEqual([INSPECT_HOVER]);
  });

  it("R8747000 a hold lifted at 2,000 ms closes its preview, opens nothing later and swallows its click", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger onClick={onClick} />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(2000);
    expect(open()).toEqual([INSPECT_HOVER]);
    fireEvent.pointerUp(trigger, touch());
    fireEvent.click(trigger);
    expect(onClick, "the lift's click").not.toHaveBeenCalled();
    expect(open()).toEqual([]);
    advance(5450);
    expect(open(), "nothing later").toEqual([]);
  });

  it("R8747000 the preview still opens at 450 ms", () => {
    render(<Trigger />);
    fireEvent.pointerDown(screen.getByTestId("t"), touch());
    advance(449);
    expect(open(), "not yet").toEqual([]);
    advance(1);
    expect(open()).toEqual([INSPECT_HOVER]);
  });
});

describe("the pin takes a five-second hold (R8845000)", () => {
  it("R8845000 a touch held 5,449 ms shows only the preview, and at 5,450 ms the sheet opens and stays after the lift", () => {
    render(<Trigger />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(5449);
    expect(open(), "not yet").toEqual([INSPECT_HOVER]);
    advance(1);
    expect(open()).toEqual([INSPECT_SHEET]);
    fireEvent.pointerUp(trigger, touch());
    expect(open(), "pinned past the lift").toEqual([INSPECT_SHEET]);
  });

  it("R8845000 a hold lifted at 4,000 ms closes its preview, opens nothing later and swallows its click", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger onClick={onClick} />);
    const trigger = screen.getByTestId("t");
    fireEvent.pointerDown(trigger, touch());
    advance(4000);
    expect(open()).toEqual([INSPECT_HOVER]);
    fireEvent.pointerUp(trigger, touch());
    fireEvent.click(trigger);
    expect(onClick, "the lift's click").not.toHaveBeenCalled();
    expect(open()).toEqual([]);
    advance(5450);
    expect(open(), "nothing later").toEqual([]);
  });

  it("R8845000 the pin takes 5000 ms after a preview that opens at 450 ms", () => {
    expect(PIN_HOLD_MS).toBe(5000);
    expect(LONG_PRESS_MS).toBe(450);
    render(<Trigger />);
    fireEvent.pointerDown(screen.getByTestId("t"), touch());
    advance(450);
    expect(screen.getByTestId(INSPECT_PIN).style.getPropertyValue("--pin-ms")).toBe("5000ms");
  });
});
