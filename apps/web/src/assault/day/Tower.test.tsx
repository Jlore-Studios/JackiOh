import { cleanup, render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { REDUCED_MOTION_QUERY } from "../../game/animations.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { assaultTestid } from "../testids.ts";
import { CONTENT, TOWER_CONSTANTS, TOWER_DAY, towerRecord } from "../test/fixtures.ts";
import { Tower, type TowerProps } from "./Tower.tsx";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  __resetSettingsForTests();
});

function towerElement(over: Partial<TowerProps> = {}): ReactElement {
  return (
    <Tower
      day={TOWER_DAY}
      content={CONTENT}
      constants={TOWER_CONSTANTS}
      record={towerRecord(6, { checkpoints: [6] })}
      climber={7}
      {...over}
    />
  );
}

function tower(over: Partial<TowerProps> = {}): ReturnType<typeof render> {
  return render(towerElement(over));
}

const floor = (level: number): HTMLElement => screen.getByTestId(assaultTestid.level(level));

describe("#8350 the tower's floors", () => {
  it("renders the 20 floors bottom to top with beaten, next, Commander, checkpoint and summit states from the record", () => {
    tower();
    const floors = within(screen.getByTestId(assaultTestid.tower)).getAllByRole("listitem");
    expect(floors).toHaveLength(20);
    // Written summit first, so the first floor drawn is the last of the list and level 1 stands at the foot.
    expect(floors.map((item) => item.dataset.testid)).toEqual(
      Array.from({ length: 20 }, (_, index) => assaultTestid.level(20 - index)),
    );

    for (let level = 1; level <= 20; level += 1) {
      const item = floor(level);
      expect(item.dataset.beaten === "true", `beaten ${String(level)}`).toBe(level <= 6);
      expect(item.dataset.next === "true", `next ${String(level)}`).toBe(level === 7);
      expect(item.dataset.commander === "true", `commander ${String(level)}`).toBe([5, 10, 15, 20].includes(level));
      expect(item.dataset.checkpoint === "true", `checkpoint ${String(level)}`).toBe([6, 11, 16].includes(level));
      expect(item.dataset.summit === "true", `summit ${String(level)}`).toBe(level === 20);
    }
  });

  it("keeps each floor's test id, data-beaten and readable text", () => {
    tower();
    expect(floor(1)).toHaveTextContent(/^Level 1: Enemy 1/u);
    expect(floor(1)).toHaveTextContent("Firewall");
    expect(floor(1)).toHaveTextContent("Beaten");
    expect(floor(5)).toHaveTextContent("Commander");
    expect(floor(6)).toHaveTextContent("Checkpoint");
    expect(floor(7)).not.toHaveTextContent("Beaten");
    expect(floor(7)).not.toHaveAttribute("data-beaten");
    expect(floor(20)).toHaveTextContent("Summit");
    expect(floor(20)).toHaveTextContent("Commander");
  });

  it("the climber stands on one floor, named for a reader, and the height readout says which", () => {
    tower();
    const climber = screen.getByTestId(assaultTestid.climber);
    expect(floor(7)).toContainElement(climber);
    expect(climber).toHaveAccessibleName("You are here");
    expect(screen.getAllByTestId(assaultTestid.climber)).toHaveLength(1);
    expect(screen.getByTestId(assaultTestid.towerHeight)).toHaveTextContent("Floor 7 of 20");
  });

  it("a day nobody has climbed stands at the foot of the tower", () => {
    tower({ record: towerRecord(0), climber: 0 });
    expect(screen.queryByTestId(assaultTestid.climber)).toBeNull();
    expect(screen.getByTestId(assaultTestid.towerHeight)).toHaveTextContent("At the foot of the tower");
  });

  it("a lost attempt shows the highest floor reached, and a repelled day puts the climber on the summit", () => {
    tower({ record: towerRecord(8, { checkpoints: [6] }), climber: 8, restartAt: 6 });
    expect(floor(8)).toContainElement(screen.getByTestId(assaultTestid.climber));
    expect(floor(6).dataset.restart).toBe("true");
    expect(floor(6)).toHaveTextContent("Try again starts here");
    cleanup();

    tower({ record: towerRecord(20, { repelledOn: 1 }), climber: 20 });
    expect(floor(20)).toContainElement(screen.getByTestId(assaultTestid.climber));
    expect(floor(20).dataset.beaten).toBe("true");
    expect(screen.getByTestId(assaultTestid.towerHeight)).toHaveTextContent("Floor 20 of 20");
    expect(document.querySelector("[data-next]")).toBeNull();
  });
});

describe("#8350 the climb", () => {
  it("after a won level the climber stands one floor higher, climbing in", () => {
    tower({ record: towerRecord(7), climber: 8, climbedFrom: 7 });
    expect(floor(8)).toContainElement(screen.getByTestId(assaultTestid.climber));
    expect(floor(7)).not.toContainElement(screen.getByTestId(assaultTestid.climber));
    expect(screen.getByTestId(assaultTestid.climber)).toHaveAttribute("data-motion", "climb");
  });

  it("with the settings' Reduce motion the climber is placed with no animation", () => {
    writeSettings({ reduceMotion: true });
    tower({ record: towerRecord(7), climber: 8, climbedFrom: 7 });
    expect(floor(8)).toContainElement(screen.getByTestId(assaultTestid.climber));
    expect(screen.getByTestId(assaultTestid.climber)).toHaveAttribute("data-motion", "still");
  });

  it("with the system's reduced motion the climber is placed with no animation", () => {
    vi.spyOn(window, "matchMedia").mockImplementation(
      (query: string) =>
        ({
          media: query,
          matches: query === REDUCED_MOTION_QUERY,
          addEventListener: () => undefined,
          removeEventListener: () => undefined,
        }) as unknown as MediaQueryList,
    );
    tower({ record: towerRecord(7), climber: 8, climbedFrom: 7 });
    expect(screen.getByTestId(assaultTestid.climber)).toHaveAttribute("data-motion", "still");
  });

  it("a climber that did not move does not animate", () => {
    tower({ climbedFrom: 7 });
    expect(screen.getByTestId(assaultTestid.climber)).toHaveAttribute("data-motion", "still");
  });
});

describe("#8812 the tower's scroll", () => {
  // jsdom lays nothing out, so this is a scroller of its own: floors of one height stacked summit first in a list
  // that starts down the page, whose rectangles move with its scroll, which is clamped to its range as a browser's is.
  const LIST_TOP = 100;
  const PADDING = 8;
  const FLOOR = 40;
  const PITCH = 44;
  const CONTENT_HEIGHT = 2 * PADDING + 19 * PITCH + FLOOR;
  let viewHeight = 448;
  let scrolled = new WeakMap<Element, number>();
  const scrollIntoView = vi.fn();

  const isList = (element: Element): boolean => element.getAttribute("data-testid") === assaultTestid.tower;

  const rect = (top: number, height: number): DOMRect =>
    ({ x: 0, y: top, left: 0, right: 300, width: 300, top, bottom: top + height, height }) as DOMRect;

  beforeEach(() => {
    viewHeight = 448;
    scrolled = new WeakMap();
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      if (isList(this)) return rect(LIST_TOP, viewHeight);
      const list = this.parentElement;
      if (list === null || !isList(list)) return rect(0, 0);
      const index = Array.from(list.children).indexOf(this);
      return rect(LIST_TOP + PADDING + index * PITCH - list.scrollTop, FLOOR);
    });
    Object.defineProperty(HTMLElement.prototype, "scrollHeight", {
      configurable: true,
      get(this: HTMLElement) {
        return isList(this) ? CONTENT_HEIGHT : 0;
      },
    });
    Object.defineProperty(HTMLElement.prototype, "scrollTop", {
      configurable: true,
      get(this: HTMLElement) {
        return scrolled.get(this) ?? 0;
      },
      set(this: HTMLElement, value: number) {
        const most = isList(this) ? CONTENT_HEIGHT - viewHeight : Number.POSITIVE_INFINITY;
        scrolled.set(this, Math.min(Math.max(value, 0), most));
      },
    });
    Object.defineProperty(Element.prototype, "scrollIntoView", { configurable: true, value: scrollIntoView });
  });

  afterEach(() => {
    scrollIntoView.mockReset();
    Reflect.deleteProperty(HTMLElement.prototype, "scrollHeight");
    Reflect.deleteProperty(HTMLElement.prototype, "scrollTop");
    Reflect.deleteProperty(Element.prototype, "scrollIntoView");
  });

  const list = (): HTMLElement => screen.getByTestId(assaultTestid.tower);

  function expectInView(level: number): void {
    const view = list().getBoundingClientRect();
    const own = floor(level).getBoundingClientRect();
    expect(own.top, `top of level ${String(level)}`).toBeGreaterThanOrEqual(view.top);
    expect(own.bottom, `bottom of level ${String(level)}`).toBeLessThanOrEqual(view.bottom);
  }

  function expectCentred(level: number): void {
    const view = list().getBoundingClientRect();
    const own = floor(level).getBoundingClientRect();
    expect((own.top + own.bottom) / 2).toBe((view.top + view.bottom) / 2);
  }

  it("#8812 with nobody on the tower the list opens at its foot, level 1 in view", () => {
    tower({ record: towerRecord(0), climber: 0, restartAt: 1 });
    expect(list().scrollTop).toBe(CONTENT_HEIGHT - viewHeight);
    expectInView(1);
  });

  it("#8812 a lost attempt opens with the climber's floor and the restart floor both in view", () => {
    // About four floors tall: centring floor 8 alone would cut off floor 6, so the list moves down.
    viewHeight = 4 * PITCH;
    tower({ record: towerRecord(8, { checkpoints: [6] }), climber: 8, restartAt: 6 });
    expectInView(8);
    expectInView(6);
    cleanup();

    // Level 6 lost after its checkpoint was set: the restart floor is above the climber, so the list moves up.
    viewHeight = 2.5 * PITCH;
    tower({ record: towerRecord(5, { checkpoints: [6] }), climber: 5, restartAt: 6 });
    expectInView(5);
    expectInView(6);
  });

  it("#8812 when both floors cannot fit, the climber's floor is centred", () => {
    viewHeight = 150;
    tower({ record: towerRecord(9, { checkpoints: [6] }), climber: 9, restartAt: 6 });
    expectCentred(9);
  });

  it("#8812 with the climber on the summit the list stays at its top", () => {
    tower({ record: towerRecord(20, { repelledOn: 1 }), climber: 20 });
    expect(list().scrollTop).toBe(0);
    expectInView(20);
  });

  it("#8812 a climber that moves is centred from wherever the list was scrolled", () => {
    viewHeight = 4 * PITCH;
    const { rerender } = tower({ climber: 7 });
    list().scrollTop = 300;
    rerender(towerElement({ climber: 12 }));
    expectCentred(12);
  });

  it("#8812 a re-render with the same floors leaves the player's scroll alone", () => {
    const { rerender } = tower({ climber: 7, restartAt: 6 });
    list().scrollTop = 30;
    rerender(towerElement({ climber: 7, restartAt: 6, record: towerRecord(7, { checkpoints: [6] }) }));
    expect(list().scrollTop).toBe(30);
  });

  it("#8812 the tower never calls scrollIntoView or scrolls the page", () => {
    const scrollTo = vi.spyOn(window, "scrollTo").mockImplementation(() => undefined);
    document.documentElement.scrollTop = 120;
    document.body.scrollTop = 120;

    const { rerender } = tower({ climber: 2, restartAt: 1 });
    rerender(towerElement({ climber: 8, restartAt: 6 }));
    rerender(towerElement({ climber: 0 }));

    expect(scrollIntoView).not.toHaveBeenCalled();
    expect(scrollTo).not.toHaveBeenCalled();
    expect(document.documentElement.scrollTop).toBe(120);
    expect(document.body.scrollTop).toBe(120);
  });
});
