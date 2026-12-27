// R9712000: the Assault's screens and the Dungeon's setup end their scrolling region with the finishing row, which
// holds the button that moves the player on. jsdom lays nothing out, so this holds the structure the row needs to stick;
// e2e/cypress/component/finish-row.cy.tsx measures it in a browser.

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { Briefing } from "../assault/day/Briefing.tsx";
import { DayScreen } from "../assault/day/DayScreen.tsx";
import { AbandonedScreen, AfterLevelScreen, LostScreen, RepelledScreen } from "../assault/day/ResultScreens.tsx";
import type { Assault } from "../assault/store.ts";
import { CONSTANTS, CONTENT, DAY, RECORD, bindingFixtures, setupOf } from "../assault/test/fixtures.ts";
import { assaultTestid } from "../assault/testids.ts";
import { __resetDungeonForTests, type Dungeon } from "../dungeon/store.ts";
import { CONTENT as RUN_CONTENT, resetBindings, runState, unlocks } from "../dungeon/test/fixtures.ts";
import { dungeonTestid } from "../dungeon/testids.ts";
import { StartScreen } from "../dungeon/start/StartScreen.tsx";
import { TOAST_CLEAR_BOTTOM, windowToastStack } from "../toast/stack.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../assault/test/fixtures.ts")).bindingFixtures,
  ...(await import("../dungeon/test/fixtures.ts")).wasmBindings,
}));

function assault(over: Partial<Assault> = {}): Assault {
  return {
    constants: CONSTANTS,
    content: CONTENT,
    day: DAY,
    state: null,
    record: RECORD,
    records: { [DAY.date]: RECORD },
    looks: null,
    unkept: false,
    start: vi.fn(() => null),
    act: vi.fn(() => null),
    hold: vi.fn(),
    tryAgain: vi.fn(() => null),
    dismiss: vi.fn(),
    ...over,
  };
}

function dungeon(over: Partial<Dungeon> = {}): Dungeon {
  return {
    content: RUN_CONTENT,
    progress: { unlocks: unlocks(), embers: 0 },
    run: null,
    elapsedMs: null,
    resumedAt: null,
    timeMs: null,
    trail: [],
    notice: null,
    start: vi.fn(() => null),
    act: vi.fn(() => null),
    holdReport: vi.fn(),
    abandon: vi.fn(),
    buyLevel: vi.fn(() => null),
    ...over,
  };
}

const NOTHING = (): void => undefined;
const level = DAY.levels[1];
if (level === undefined) throw new Error("the fixtures' day has two levels");

/** Each screen with the accessible names of the ways on its row holds, the first of them the primary. */
const SCREENS: readonly { name: string; screen: () => ReactElement; ways: readonly string[] }[] = [
  {
    name: "the Assault's week, new",
    screen: () => <DayScreen assault={assault()} saved={{ kind: "none" }} />,
    ways: ["Start at level 2"],
  },
  {
    name: "the Assault's week, resumed",
    screen: () => {
      const { state } = bindingFixtures.assaultCreate(setupOf(), RECORD, DAY);
      return <DayScreen assault={assault({ state })} saved={{ kind: "none" }} onResume={NOTHING} />;
    },
    ways: ["Resume the fight"],
  },
  {
    name: "the Assault's briefing",
    screen: () => <Briefing content={CONTENT} level={level} onFight={NOTHING} onAbandon={NOTHING} />,
    ways: ["Fight", "Abandon attempt"],
  },
  {
    name: "a beaten level",
    screen: () => <AfterLevelScreen beaten={1} next={2} onContinue={NOTHING} />,
    ways: ["Continue"],
  },
  {
    name: "a lost attempt",
    screen: () => <LostScreen record={RECORD} onTryAgain={NOTHING} onBack={NOTHING} />,
    ways: ["Try again", "Back"],
  },
  {
    name: "a repelled week",
    screen: () => <RepelledScreen record={RECORD} turns={4} onBack={NOTHING} />,
    ways: ["Back to this week"],
  },
  {
    name: "an abandoned attempt",
    screen: () => <AbandonedScreen record={RECORD} onBack={NOTHING} />,
    ways: ["Back to this week"],
  },
  {
    name: "the Dungeon's setup",
    screen: () => <StartScreen dungeon={dungeon()} onEnter={NOTHING} />,
    ways: ["Start the run"],
  },
  {
    name: "the Dungeon's saved run",
    screen: () => <StartScreen dungeon={dungeon({ run: runState({ phase: { phase: "map" } }) })} onEnter={NOTHING} />,
    ways: ["Continue the run", "Abandon the run"],
  },
];

/** The last child of the screen's one scrolling region, which must be the finishing row. */
function finishRow(container: HTMLElement, name: string): HTMLElement {
  const row = container.querySelector(".one-screen__body")?.lastElementChild;
  if (!(row instanceof HTMLElement) || !row.classList.contains("finish-row")) throw new Error(`${name}: no row last`);
  return row;
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-23T12:00:00Z"));
  window.localStorage.clear();
  __resetDungeonForTests();
  resetBindings();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  __resetDungeonForTests();
});

describe("R9712000 the finishing row of the Assault's screens and the Dungeon's setup", () => {
  it("R9712000 the row is the last child of the scrolling region on each screen", () => {
    for (const { name, screen: draw, ways } of SCREENS) {
      const { container, unmount } = render(draw());
      const row = finishRow(container, name);
      for (const way of ways) expect(within(row).getByRole("button", { name: way }), `${name}: ${way}`).toBeInTheDocument();
      expect(within(row).getByRole("button", { name: ways[0] }), name).toHaveClass("button-primary");
      unmount();
    }
  });

  it("R9712000 a refused start's reason is in the row, before the button", () => {
    const refusal = { say: () => "That deck can't start." };
    const starts = [
      {
        screen: <DayScreen assault={assault({ start: vi.fn(() => refusal) })} saved={{ kind: "none" }} />,
        button: assaultTestid.start,
        reason: assaultTestid.startRefusal,
      },
      {
        screen: <StartScreen dungeon={dungeon({ start: vi.fn(() => refusal) })} onEnter={NOTHING} />,
        button: dungeonTestid.startRun,
        reason: dungeonTestid.setupRefusal,
        pick: dungeonTestid.preset("first-charge"),
      },
    ];
    for (const start of starts) {
      const { container, unmount } = render(start.screen);
      if (start.pick !== undefined) fireEvent.click(screen.getByTestId(start.pick));
      const button = screen.getByTestId(start.button);
      fireEvent.click(button);
      const reason = within(finishRow(container, start.button)).getByTestId(start.reason);
      expect(reason).toHaveTextContent("That deck can't start.");
      expect(reason.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
      unmount();
    }
  });

  it("R7325000 the toasts' stack stays clear of the row on the Assault's week screen", () => {
    const host = windowToastStack().host;
    vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(800);
    // Where the stack rests (the bottom right corner) and where the pinned row lies, across the window's foot.
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      if (this === host) return DOMRect.fromRect({ x: 896, y: 560, width: 360, height: 216 });
      if (this.classList.contains("finish-row")) return DOMRect.fromRect({ x: 0, y: 736, width: 1280, height: 64 });
      return DOMRect.fromRect({});
    });
    const { unmount } = render(<DayScreen assault={assault()} saved={{ kind: "none" }} />);
    expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("64px");
    unmount();
    expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("0px");
  });
});
