import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState, type ReactElement } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { formatDay, resetLocaleForTests, setLocale, t } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { PRACTICE_PRESETS } from "../../practice/decks.ts";
import type { SavedDecks } from "../../practice/PracticeSetup.tsx";
import type { Assault } from "../store.ts";
import { assaultTestid } from "../testids.ts";
import {
  CONSTANTS,
  CONTENT,
  DAY,
  RECORD,
  TOWER_CONSTANTS,
  TOWER_DAY,
  bindingFixtures,
  setupOf,
  towerRecord,
} from "../test/fixtures.ts";
import { DayScreen } from "./DayScreen.tsx";

vi.mock("../../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../test/fixtures.ts")).bindingFixtures,
}));

const NO_SAVED: SavedDecks = { kind: "none" };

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

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-23T12:00:00Z"));
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  bindingFixtures.assaultDayDeck.mockClear();
  vi.useRealTimers();
  resetLocaleForTests();
});

it("the tower names every level, its enemy and its commander marks", () => {
  render(<DayScreen assault={assault()} saved={NO_SAVED} />);

  expect(screen.getByTestId(assaultTestid.level(1))).toHaveTextContent("Packet Filter");
  expect(screen.getByText("Next week's Assault in 6 days, 12:00:00")).toBeInTheDocument();
  const commander = screen.getByTestId(assaultTestid.level(2));
  expect(commander).toHaveTextContent("Bastion Node");
  expect(commander).toHaveTextContent("Commander");
  expect(commander).toHaveTextContent("Checkpoint");
});

it("R9498000 the countdown shows days until the last day", () => {
  const countdown = (now: string, date = DAY.date): string => {
    vi.setSystemTime(new Date(now));
    const { unmount } = render(<DayScreen assault={assault({ day: { ...DAY, date } })} saved={NO_SAVED} />);
    const line = screen.getByText(/^Next week's Assault in /).textContent ?? "";
    unmount();
    return line.replace("Next week's Assault in ", "");
  };

  expect(countdown("2026-11-23T00:00:00Z")).toBe("7 days, 0:00:00");
  expect(countdown("2026-11-28T23:59:59Z")).toBe("1 day, 0:00:01");
  expect(countdown("2026-11-29T00:00:00Z")).toBe("24:00:00");
  expect(countdown("2026-11-29T00:00:01Z")).toBe("23:59:59");
  // An attempt the daily version kept from a Wednesday counts to the next Monday, not to seven days on.
  expect(countdown("2026-11-26T00:00:00Z", "2026-11-25")).toBe("4 days, 0:00:00");
});

it("R711000 the record, the strength and the start print in the reader's digits", () => {
  const restore = writeArabicDigits();
  try {
    const level = (upgrades: Assault["day"]["levels"][number]["upgrades"]): Assault["day"] => ({
      ...DAY,
      levels: DAY.levels.map((l) => (l.level === 2 ? { ...l, upgrades } : l)),
    });
    const { unmount } = render(
      <DayScreen assault={assault({ day: level([{ kind: "heroArmor", stacks: 1 }, { kind: "heroHealth", stacks: 12 }]) })} saved={NO_SAVED} />,
    );
    expect(screen.getByText(`${arabicDigits(2)} boosts`)).toBeInTheDocument();
    expect(screen.getByTestId(assaultTestid.record)).toHaveTextContent(`Best: level ${arabicDigits(1)}`);
    expect(screen.getByTestId(assaultTestid.start)).toHaveTextContent(`Start at level ${arabicDigits(2)}`);
    unmount();
  } finally {
    restore();
  }
});

it("the strength panel counts its boosts, singular at 1", () => {
  const level = (upgrades: Assault["day"]["levels"][number]["upgrades"]): Assault["day"] => ({
    ...DAY,
    levels: DAY.levels.map((l) => (l.level === 2 ? { ...l, upgrades } : l)),
  });
  const { unmount } = render(<DayScreen assault={assault({ day: level([{ kind: "heroArmor", stacks: 1 }]) })} saved={NO_SAVED} />);
  expect(screen.getByText("1 boost")).toBeInTheDocument();
  unmount();
  render(
    <DayScreen
      assault={assault({ day: level([{ kind: "heroArmor", stacks: 1 }, { kind: "heroHealth", stacks: 2 }]) })}
      saved={NO_SAVED}
    />,
  );
  expect(screen.getByText("2 boosts")).toBeInTheDocument();
});

it("the record shows best and checkpoints, and Start offers level 1 and the highest checkpoint", () => {
  const start = vi.fn(() => null);
  render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);

  expect(screen.getByTestId(assaultTestid.record)).toHaveTextContent("Best: level 1");
  expect(screen.getByTestId(assaultTestid.record)).toHaveTextContent("Checkpoints: 2");
  expect(screen.getByTestId(assaultTestid.startLevel(1))).toBeInTheDocument();
  expect(screen.getByTestId(assaultTestid.startLevel(2))).toBeChecked();
  expect(screen.getByTestId(assaultTestid.start)).toHaveTextContent("Start at level 2");

  fireEvent.click(screen.getByTestId(assaultTestid.start));
  expect(start).toHaveBeenCalledWith(expect.objectContaining({ date: DAY.date, startLevel: 2, source: "dayDeck" }));
  expect(within(screen.getByTestId(assaultTestid.history)).getByText(formatDay(DAY.date), { exact: false })).toBeInTheDocument();
});

it("the ladder marks every level beaten this week with a Beaten badge", () => {
  const levels = [...DAY.levels, ...DAY.levels.slice(0, 1).map((level) => ({ ...level, level: 3, enemy: "Quarantine Wall" }))];
  render(<DayScreen assault={assault({ day: { ...DAY, levels }, record: { ...RECORD, best: 2 } })} saved={NO_SAVED} />);

  for (const beaten of [1, 2]) {
    const row = screen.getByTestId(assaultTestid.level(beaten));
    expect(within(row).getByText("Beaten")).toBeInTheDocument();
    expect(row).toHaveAttribute("data-beaten", "true");
  }
  const unbeaten = screen.getByTestId(assaultTestid.level(3));
  expect(within(unbeaten).queryByText("Beaten")).toBeNull();
  expect(unbeaten).not.toHaveAttribute("data-beaten");
});

it("R711000 a language switch redraws the picked deck's heading and keeps the pick and the start", async () => {
  const first = PRACTICE_PRESETS[0];
  if (first === undefined) throw new Error("a practice preset is missing");
  const start = vi.fn(() => null);
  render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);

  fireEvent.click(screen.getByTestId(assaultTestid.option("preset", 0)));
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();

  await act(async () => {
    await setLocale("zh-CN");
  });
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();
  expect(screen.getByTestId(assaultTestid.deckPreset)).toHaveTextContent("人类先锋");
  expect(screen.getByRole("list", { name: /人类先锋/ })).toBeInTheDocument();

  fireEvent.click(screen.getByTestId(assaultTestid.start));
  expect(start).toHaveBeenLastCalledWith({ date: DAY.date, deck: first.cards, source: "preset", startLevel: 2 });

  await act(async () => {
    await setLocale("en");
  });
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();
  expect(screen.getByTestId(assaultTestid.deckPreset)).toHaveTextContent("Human Vanguard");
});

it("R711000 a language switch re-words a refused Assault start", async () => {
  // The fake words refusals when drawn, as the store does.
  const start = vi.fn(() => ({ say: () => t("A new week's Assault has begun. Look it over and start again.") }));
  render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);

  fireEvent.click(screen.getByTestId(assaultTestid.start));
  expect(start).toHaveBeenCalledTimes(1);
  expect(screen.getByTestId(assaultTestid.startRefusal)).toHaveTextContent("A new week's Assault has begun.");

  await act(async () => {
    await setLocale("zh-CN");
  });
  expect(screen.getByTestId(assaultTestid.startRefusal)).toHaveTextContent("新的一周的突袭已经开始");

  await act(async () => {
    await setLocale("en");
  });
  expect(screen.getByTestId(assaultTestid.startRefusal)).toHaveTextContent("A new week's Assault has begun.");
});

const BEGUN = () => ({ say: () => t("A new week's Assault has begun. Look it over and start again.") });

it("a refused start's alert goes when the deck choice changes, with no new start attempted", () => {
  const start = vi.fn(BEGUN);
  render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);

  fireEvent.click(screen.getByTestId(assaultTestid.start));
  expect(screen.getByTestId(assaultTestid.startRefusal)).toBeInTheDocument();

  fireEvent.click(screen.getByTestId(assaultTestid.option("preset", 0)));
  expect(screen.queryByTestId(assaultTestid.startRefusal)).toBeNull();
  expect(start).toHaveBeenCalledTimes(1);
});

it("a refused start's alert goes when the start level changes, with no new start attempted", () => {
  const start = vi.fn(BEGUN);
  render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);

  fireEvent.click(screen.getByTestId(assaultTestid.start));
  expect(screen.getByTestId(assaultTestid.startRefusal)).toBeInTheDocument();

  fireEvent.click(screen.getByTestId(assaultTestid.startLevel(1)));
  expect(screen.queryByTestId(assaultTestid.startRefusal)).toBeNull();
  expect(start).toHaveBeenCalledTimes(1);
});

it("a refused start's alert stays while nothing it was about changes", () => {
  const start = vi.fn(BEGUN);
  const { rerender } = render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);

  fireEvent.click(screen.getByTestId(assaultTestid.start));
  rerender(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);
  expect(screen.getByTestId(assaultTestid.startRefusal)).toBeInTheDocument();
});

it("R4581000 a refusal given when the store moves the screen on to the new week still shows", () => {
  bindingFixtures.assaultDayDeck.mockImplementation((date: string) => [`deck-of-${date}`]);
  const next = "2026-11-30";
  const nextRecord = { date: next, best: 0, checkpoints: [], attempts: 0, repelledOn: null };
  // The store answers a stale Start with the refusal and moves its day on in the same click.
  function Store(): ReactElement {
    const [moved, setMoved] = useState(false);
    const start = () => {
      setMoved(true);
      return BEGUN();
    };
    const over = moved
      ? {
        day: { ...DAY, date: next, seed: `assault-${next}` },
        record: nextRecord,
        records: { [DAY.date]: RECORD, [next]: nextRecord },
      }
      : {};
    return <DayScreen assault={assault({ start, ...over })} saved={NO_SAVED} />;
  }
  render(<Store />);
  fireEvent.click(screen.getByTestId(assaultTestid.start));

  expect(screen.getByText(`This week's Assault · ${formatDay("2026-11-30")}`)).toBeInTheDocument();
  expect(screen.getByTestId(assaultTestid.startRefusal)).toBeInTheDocument();
  bindingFixtures.assaultDayDeck.mockReset().mockReturnValue(["core-001", "core-002"]);
});

it("R4581000 a refusal from the week before is gone after the screen rolls over to the new week", () => {
  bindingFixtures.assaultDayDeck.mockImplementation((date: string) => [`deck-of-${date}`]);
  const start = vi.fn(BEGUN);
  const { rerender } = render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);
  fireEvent.click(screen.getByTestId(assaultTestid.start));
  expect(screen.getByTestId(assaultTestid.startRefusal)).toBeInTheDocument();

  const next = "2026-11-30";
  const nextRecord = { date: next, best: 0, checkpoints: [], attempts: 0, repelledOn: null };
  rerender(
    <DayScreen
      assault={assault({
        start,
        day: { ...DAY, date: next, seed: `assault-${next}` },
        record: nextRecord,
        records: { [DAY.date]: RECORD, [next]: nextRecord },
      })}
      saved={NO_SAVED}
    />,
  );
  expect(screen.queryByTestId(assaultTestid.startRefusal)).toBeNull();
  expect(screen.getByTestId(assaultTestid.start)).toHaveTextContent("Start at level 1");
  expect(start).toHaveBeenCalledTimes(1);
  bindingFixtures.assaultDayDeck.mockReset().mockReturnValue(["core-001", "core-002"]);
});

// #5005 (docs/implicit-states.md §16, H2): the screen's picks follow the store to the new week.
it("R4581000 a day screen moved on to a new week offers that week's deck and a start level its record holds", () => {
  bindingFixtures.assaultDayDeck.mockImplementation((date: string) => [`deck-of-${date}`]);
  const start = vi.fn(() => null);
  const { rerender } = render(<DayScreen assault={assault({ start })} saved={NO_SAVED} />);
  expect(screen.getByTestId(assaultTestid.startLevel(2))).toBeChecked();

  const next = "2026-11-30";
  const nextRecord = { date: next, best: 0, checkpoints: [], attempts: 0, repelledOn: null };
  const nextWeek = assault({
    start,
    day: { ...DAY, date: next, seed: `assault-${next}` },
    record: nextRecord,
    records: { [DAY.date]: RECORD, [next]: nextRecord },
  });
  rerender(<DayScreen assault={nextWeek} saved={NO_SAVED} />);
  fireEvent.click(screen.getByTestId(assaultTestid.start));

  expect(start).toHaveBeenLastCalledWith({ date: next, deck: [`deck-of-${next}`], source: "dayDeck", startLevel: 1 });
  bindingFixtures.assaultDayDeck.mockReset().mockReturnValue(["core-001", "core-002"]);
});

it("the history reads '1 attempt' for a single try and 'N attempts' for any other count", () => {
  const day = (date: string, attempts: number) => ({ date, best: 3, checkpoints: [], attempts, repelledOn: null });
  render(
    <DayScreen
      assault={assault({
        records: {
          [DAY.date]: RECORD,
          "2026-11-20": day("2026-11-20", 1),
          "2026-11-21": day("2026-11-21", 2),
          "2026-11-22": day("2026-11-22", 0),
        },
      })}
      saved={NO_SAVED}
    />,
  );
  const rows = within(screen.getByTestId(assaultTestid.history)).getAllByRole("listitem");
  const row = (date: string) => rows.find((r) => r.textContent?.startsWith(formatDay(date)))?.textContent;
  expect(row("2026-11-20")).toMatch(/· 1 attempt$/);
  expect(row("2026-11-21")).toMatch(/· 2 attempts$/);
  expect(row("2026-11-22")).toMatch(/· 0 attempts$/);
});

it("the heading and the History rows write their dates out in Chinese and in English", async () => {
  render(<DayScreen assault={assault()} saved={NO_SAVED} />);

  await act(async () => {
    await setLocale("zh-CN");
  });
  const localized = formatDay(DAY.date);
  expect(localized).not.toBe(DAY.date);
  expect(screen.getByText(`本周突袭 · ${localized}`)).toBeInTheDocument();
  expect(within(screen.getByTestId(assaultTestid.history)).getByText(localized, { exact: false })).toBeInTheDocument();
  expect(within(screen.getByTestId(assaultTestid.history)).queryByText(DAY.date, { exact: false })).toBeNull();

  await act(async () => {
    await setLocale("en");
  });
  const english = formatDay(DAY.date);
  expect(english).not.toBe(DAY.date);
  expect(english).not.toBe(localized);
  expect(screen.getByText(`This week's Assault · ${english}`)).toBeInTheDocument();
  expect(within(screen.getByTestId(assaultTestid.history)).getByText(english, { exact: false })).toBeInTheDocument();
  expect(within(screen.getByTestId(assaultTestid.history)).queryByText(DAY.date, { exact: false })).toBeNull();
});

it("R7047000 the day screen says an open attempt is not being kept", () => {
  const state = { setup: setupOf(), level: 1, phase: "briefing" as const, beaten: [], turns: 0 };
  const { rerender } = render(<DayScreen assault={assault({ state, unkept: true })} saved={NO_SAVED} onResume={vi.fn()} />);

  const notice = screen.getByTestId(assaultTestid.attemptUnkept);
  expect(notice).toHaveTextContent("This device couldn't keep your attempt, so a reload will lose it.");
  expect(notice).toHaveAttribute("role", "status");

  // Working storage, and no open attempt, say nothing.
  rerender(<DayScreen assault={assault({ state, unkept: false })} saved={NO_SAVED} onResume={vi.fn()} />);
  expect(screen.queryByTestId(assaultTestid.attemptUnkept)).toBeNull();
  rerender(<DayScreen assault={assault()} saved={NO_SAVED} onResume={vi.fn()} />);
  expect(screen.queryByTestId(assaultTestid.attemptUnkept)).toBeNull();
});

it("#8350 the day screen draws the 20-floor tower from the record, the climber on the next floor", () => {
  const record = towerRecord(6, { checkpoints: [6] });
  render(
    <DayScreen
      assault={assault({ constants: TOWER_CONSTANTS, day: TOWER_DAY, record, records: { [TOWER_DAY.date]: record } })}
      saved={NO_SAVED}
    />,
  );
  expect(screen.getAllByTestId(/^assault-level-\d+$/u)).toHaveLength(20);
  expect(screen.getByTestId(assaultTestid.level(6))).toHaveAttribute("data-beaten", "true");
  expect(screen.getByTestId(assaultTestid.level(7))).not.toHaveAttribute("data-beaten");
  expect(screen.getByTestId(assaultTestid.level(7))).toContainElement(screen.getByTestId(assaultTestid.climber));
  expect(screen.getByTestId(assaultTestid.towerHeight)).toHaveTextContent("Floor 7 of 20");
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("The Tower");
});

it("#8350 an open attempt's climber stands on its level", () => {
  const record = towerRecord(9);
  render(
    <DayScreen
      assault={assault({
        constants: TOWER_CONSTANTS,
        day: TOWER_DAY,
        record,
        records: { [TOWER_DAY.date]: record },
        state: { setup: setupOf(), level: 10, phase: "fight", beaten: [], turns: 0 },
      })}
      saved={NO_SAVED}
      onResume={() => undefined}
    />,
  );
  expect(screen.getByTestId(assaultTestid.level(10))).toContainElement(screen.getByTestId(assaultTestid.climber));
});

it("R9486000 Start sends a saved deck's looks, and none for a preset or the day's deck", () => {
  const preset = PRACTICE_PRESETS[0];
  if (preset === undefined) throw new Error("practice has a preset");
  const cosmetics = { table: "table-neon-grid", field: null, cardBack: null };
  const saved: SavedDecks = {
    kind: "ready",
    decks: [
      { id: "a", name: "Dressed", cards: preset.cards, portrait: "gary", cosmetics },
      { id: "b", name: "Plain", cards: preset.cards, portrait: null },
    ],
  };
  const start = vi.fn<Assault["start"]>(() => null);
  render(<DayScreen assault={assault({ start })} saved={saved} />);
  const startWith = (option: string): void => {
    fireEvent.click(screen.getByTestId(option));
    fireEvent.click(screen.getByTestId(assaultTestid.start));
  };

  startWith(assaultTestid.option("saved", 0));
  expect(start.mock.lastCall?.[0]).toMatchObject({ source: "saved", looks: { portrait: "gary", cosmetics } });
  // A saved deck with no picks is still a saved deck's looks: no portrait is `vanilla`, not a drawn face.
  startWith(assaultTestid.option("saved", 1));
  expect(start.mock.lastCall?.[0]).toMatchObject({ source: "saved", looks: { portrait: null, cosmetics: null } });
  startWith(assaultTestid.option("preset", 0));
  expect(start.mock.lastCall?.[0]).not.toHaveProperty("looks");
  startWith(assaultTestid.option("day", 0));
  expect(start.mock.lastCall?.[0]).not.toHaveProperty("looks");
});
