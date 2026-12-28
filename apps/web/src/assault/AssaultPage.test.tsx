// R711000: a refusal is worded when drawn, so a language switch re-words it. #8948: each screen opens at the page's
// top. The store is faked (`store.test.ts` tests it); the fakes word refusals when drawn too. The fight is a
// stand-in (`fight/FightScreen.test.tsx` tests it) that reports a win or leaves by its Menu when told to.

import { act as flush, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { AssaultState } from "@jackioh/run";

import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import type { AssaultFightScreenProps } from "./fight/FightScreen.tsx";
import { type Assault, useAssault } from "./store.ts";
import { assaultTestid } from "./testids.ts";
import { CONSTANTS, CONTENT, DAY, RECORD, setupOf } from "./test/fixtures.ts";
import AssaultPage from "./AssaultPage.tsx";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).bindingFixtures,
}));

vi.mock("./store.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  useAssault: vi.fn(),
}));

/** What `onAction` answered the stand-in fight. */
const answered = vi.hoisted(() => vi.fn());

vi.mock("./fight/FightScreen.tsx", () => ({
  AssaultFightScreen: ({ looks, onAction, onLeave }: AssaultFightScreenProps) => (
    <div>
      <output data-testid="stand-in-looks">{JSON.stringify(looks)}</output>
      <button type="button" onClick={() => { answered(onAction({ kind: "fightOver", won: true, turns: 4 })); }}>Stand-in win</button>
      <button type="button" onClick={onLeave}>Stand-in menu</button>
    </div>
  ),
}));

const mockedAssault = vi.mocked(useAssault);

function fakeAssault(over: Partial<Assault> = {}): Assault {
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

const briefing: AssaultState = { setup: setupOf(), level: 1, phase: "briefing", beaten: [], turns: 0 };
const lost: AssaultState = { setup: setupOf(), level: 2, phase: "lost", beaten: [1], turns: 5 };

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-23T12:00:00Z"));
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  resetLocaleForTests();
});

describe("R711000 a refused Assault action or try-again follows a language switch", () => {
  it("R711000 a language switch re-words a refused Assault action and a refused try-again", async () => {
    const actVerb = vi.fn(() => ({ say: () => t("The attempt is over.") }));
    mockedAssault.mockReturnValue(fakeAssault({ state: briefing, act: actVerb }));
    render(<AssaultPage />);
    expect(screen.getByTestId(assaultTestid.page)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(assaultTestid.fightStart));
    expect(actVerb).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("The attempt is over.");

    await flush(async () => {
      await setLocale("zh-CN");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("这次尝试已经结束");

    await flush(async () => {
      await setLocale("en");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("The attempt is over.");
    cleanup();

    const tryAgain = vi.fn(() => ({ say: () => t("No attempt is in progress.") }));
    mockedAssault.mockReturnValue(fakeAssault({ state: lost, tryAgain }));
    render(<AssaultPage />);

    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(tryAgain).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("No attempt is in progress.");

    await flush(async () => {
      await setLocale("zh-CN");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("当前没有进行中的尝试");

    await flush(async () => {
      await setLocale("en");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("No attempt is in progress.");
  });
});

describe("R1581000 the Tower's menus are one screen", () => {
  it("R1581000 a refusal on a menu screen is drawn inside the screen, above its scrolling region", () => {
    const refused = () => ({ say: () => t("The attempt is over.") });
    const expectAboveRegion = (): void => {
      const line = screen.getByTestId(assaultTestid.refusal);
      expect(line.parentElement).toHaveClass("app-shell", "one-screen");
      expect(line.nextElementSibling).toHaveClass("one-screen__frame");
      expect(line.closest(".one-screen__body")).toBeNull();
    };

    mockedAssault.mockReturnValue(fakeAssault({ state: briefing, act: vi.fn(refused) }));
    render(<AssaultPage />);
    fireEvent.click(screen.getByTestId(assaultTestid.fightStart));
    expectAboveRegion();
    cleanup();

    mockedAssault.mockReturnValue(fakeAssault({ state: lost, tryAgain: vi.fn(refused) }));
    render(<AssaultPage />);
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expectAboveRegion();
  });
});

describe("R4733000 the attempt's refusal of a fight's report", () => {
  it("R4733000 the page hands the fight the attempt's refusal and draws no second line", () => {
    const refusal = { say: () => t("The attempt is over.") };
    mockedAssault.mockReturnValue(fakeAssault({ state: { ...briefing, phase: "fight" }, act: vi.fn(() => refusal) }));
    render(<AssaultPage />);
    fireEvent.click(screen.getByRole("button", { name: "Stand-in win" }));
    expect(answered.mock.calls).toEqual([[refusal]]);
    expect(screen.queryByTestId(assaultTestid.refusal)).toBeNull();
  });
});

describe("#8948 the Tower's screens and the page's scroll", () => {
  const fightOf = (level: number): AssaultState => ({ ...briefing, level, phase: "fight" });
  const atBriefing = (level: number): AssaultState => ({ ...briefing, level });
  const repelled: AssaultState = { setup: setupOf(), level: 2, phase: "repelled", beaten: [1, 2], turns: 9 };
  const abandoned: AssaultState = { ...briefing, phase: "abandoned" };

  function mount(state: AssaultState | null, over: Partial<Assault> = {}) {
    const scrollTo = vi.spyOn(window, "scrollTo").mockImplementation(() => undefined);
    mockedAssault.mockReturnValue(fakeAssault({ state, ...over }));
    const view = render(<AssaultPage />);
    const show = (next: AssaultState | null): void => {
      mockedAssault.mockReturnValue(fakeAssault({ state: next, ...over }));
      view.rerender(<AssaultPage />);
    };
    return { scrollTo, show };
  }

  const click = (name: string): void => {
    fireEvent.click(screen.getByRole("button", { name }));
  };

  it("#8948 each Tower screen opens at the page's top", () => {
    const { scrollTo, show } = mount(null);
    const opens = (step: string, move: () => void): void => {
      scrollTo.mockClear();
      move();
      expect(scrollTo.mock.calls, step).toEqual([[0, 0]]);
    };

    opens("day to briefing", () => { show(atBriefing(1)); });
    opens("briefing to fight", () => { show(fightOf(1)); });
    opens("fight to after-level", () => {
      // The store has moved on to level 2's briefing by the time the report returns.
      mockedAssault.mockReturnValue(fakeAssault({ state: atBriefing(2) }));
      click("Stand-in win");
    });
    expect(screen.getByRole("heading", { name: "Level 1 beaten" })).toBeInTheDocument();
    opens("after-level to briefing", () => { click("Continue"); });
    expect(screen.getByTestId(assaultTestid.briefing)).toBeInTheDocument();

    show(fightOf(2));
    opens("fight to lost", () => { show(lost); });
    opens("lost to briefing", () => { show(atBriefing(1)); });

    show(fightOf(2));
    opens("fight to repelled", () => { show(repelled); });
    opens("a result back to the day", () => { show(null); });

    show(atBriefing(1));
    opens("briefing to abandoned", () => { show(abandoned); });

    show(fightOf(1));
    opens("fight to day", () => { click("Stand-in menu"); });
    expect(screen.getByTestId(assaultTestid.resume)).toBeInTheDocument();
    opens("day to fight", () => { fireEvent.click(screen.getByTestId(assaultTestid.resume)); });
    expect(screen.getByRole("button", { name: "Stand-in menu" })).toBeInTheDocument();
  });

  it("#8948 the same Tower screen drawn again leaves the page's scroll alone", () => {
    const refused = () => ({ say: () => t("The attempt is over.") });
    const act = vi.fn(refused);
    const atFight = mount(atBriefing(1), { act });
    fireEvent.click(screen.getByTestId(assaultTestid.fightStart));
    expect(screen.getByTestId(assaultTestid.refusal)).toBeInTheDocument();
    atFight.show(atBriefing(1));
    expect(act).toHaveBeenCalledTimes(1);
    expect(atFight.scrollTo).not.toHaveBeenCalled();
    cleanup();

    const tryAgain = vi.fn(refused);
    const atLost = mount(lost, { tryAgain });
    click("Try again");
    expect(screen.getByTestId(assaultTestid.refusal)).toBeInTheDocument();
    atLost.show({ ...lost });
    expect(tryAgain).toHaveBeenCalledTimes(1);
    expect(atLost.scrollTo).not.toHaveBeenCalled();
  });
});

it("R9486000 the fight is given the attempt's looks", () => {
  const looks = { portrait: "gary", cosmetics: null };
  const state: AssaultState = { setup: setupOf({ source: "saved" }), level: 1, phase: "fight", beaten: [], turns: 0 };
  mockedAssault.mockReturnValue(fakeAssault({ state, looks }));
  render(<AssaultPage />);
  expect(screen.getByTestId("stand-in-looks")).toHaveTextContent(JSON.stringify(looks));
});
