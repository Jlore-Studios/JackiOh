// The one tavern shelf both shops draw: the own and the watched empty words, the closed
// sign, the frost and the gap between Units and wares, with drops only for the shop itself.

import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { resetLocaleForTests } from "../../i18n/i18n.ts";
import { bgTestid } from "../testids.ts";
import { TavernShelf } from "./TavernShelf.tsx";

const OWN_EMPTY = "You bought everything here.";
const WATCHED_EMPTY = "Player 3 bought everything here.";
const CLOSED = "The tavern is closed this round.";

function open(props: {
  units?: number;
  wares?: number;
  closed?: boolean;
  frozen?: boolean;
  empty?: string;
  drop?: boolean;
}): void {
  const { units = 0, wares = 0, closed = false, frozen = false, empty = OWN_EMPTY, drop = false } = props;
  const cells = (count: number, kind: string): string[] => Array.from({ length: count }, (_, index) => `${kind}-${String(index)}`);
  render(
    <TavernShelf units={units} wares={wares} closed={closed} frozen={frozen} empty={empty} drop={drop} wareCells={cells(wares, "ware").map((key) => <i key={key}>{key}</i>)}>
      {cells(units, "unit").map((key) => <b key={key}>{key}</b>)}
    </TavernShelf>,
  );
}

const tavern = (): HTMLElement => screen.getByTestId(bgTestid.tavern);

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("the shared tavern shelf", () => {
  it("the shared tavern shelf shows the own and the watched empty words with no data-closed", () => {
    for (const empty of [OWN_EMPTY, WATCHED_EMPTY]) {
      open({ empty });
      const sign = within(tavern()).getByText(empty);
      expect(sign).toHaveClass("bg-empty");
      expect(sign).not.toHaveAttribute("data-closed");
      cleanup();
    }
  });

  it("the shared tavern shelf shows the closed sign with data-closed", () => {
    open({ empty: OWN_EMPTY, closed: true });
    const sign = within(tavern()).getByText(CLOSED);
    expect(sign).toHaveClass("bg-empty");
    expect(sign).toHaveAttribute("data-closed", "true");
  });

  it("the shared tavern shelf draws the frost marker only when frozen", () => {
    for (const frozen of [true, false]) {
      open({ units: 1, wares: 1, frozen });
      expect(tavern().hasAttribute("data-frozen")).toBe(frozen);
      expect(tavern().querySelector(".bg-frost") !== null).toBe(frozen);
      cleanup();
    }
  });

  it("the shared tavern shelf stands the gap between the Units and the wares", () => {
    for (const [units, breaks] of [
      [5, false],
      [4, true],
      [1, true],
    ] as const) {
      open({ units, wares: 1 });
      const gap = tavern().querySelector(".bg-tavern__gap");
      expect(gap).not.toBeNull();
      expect(gap?.hasAttribute("data-break")).toBe(breaks);
      // Between the Units and the wares, not after them.
      const order = [...tavern().children].map((child) => child.tagName);
      expect(order).toEqual([...Array<string>(units).fill("B"), "SPAN", "I"]);
      cleanup();
    }
    open({ units: 1, wares: 0 });
    expect(tavern().querySelector(".bg-tavern__gap")).toBeNull();
    cleanup();
    open({ units: 0, wares: 1 });
    expect(tavern().querySelector(".bg-tavern__gap")).toBeNull();
  });

  it("the shared tavern shelf keeps the section chrome and takes drops only for the shop", () => {
    for (const drop of [true, false]) {
      open({ units: 2, wares: 1, frozen: true, drop });
      const section = tavern();
      expect(section.tagName).toBe("SECTION");
      expect(section).toHaveAttribute("aria-label", "Tavern");
      if (drop) expect(section).toHaveAttribute("data-bg-drop", "tavern");
      else expect(section).not.toHaveAttribute("data-bg-drop");
      expect(section.style.getPropertyValue("--bg-units")).toBe("2");
      expect(section.style.getPropertyValue("--bg-wares")).toBe("1");
      cleanup();
    }
  });
});
