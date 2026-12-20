import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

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

function tower(over: Partial<TowerProps> = {}): void {
  render(
    <Tower
      day={TOWER_DAY}
      content={CONTENT}
      constants={TOWER_CONSTANTS}
      record={towerRecord(6, { checkpoints: [6] })}
      climber={7}
      {...over}
    />,
  );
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
