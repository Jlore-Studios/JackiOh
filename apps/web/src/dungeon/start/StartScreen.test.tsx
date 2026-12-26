// B14–B19 (DR14 part D, #2705): the start screen. The run's rules are `crates/run`'s, so the run bindings are the
// fixtures' scripted ones and the `Dungeon` records what the screen sends. Time is frozen at a known UTC day so the
// daily seed is the one the fixtures' `runDailySeed` makes.

import { useState, type ReactElement } from "react";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DUNGEON_PROGRESS_KEY } from "../config.ts";
import { resetLocaleForTests, setLocale, t } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import {
  CARD_POOL,
  DB_EMPTY,
  DB_FILTER_CLEAR,
  DB_RESULT_COUNT,
  DB_SEARCH,
  filterTypeId,
  poolCardId,
} from "../../game/deckbuilder/testids.ts";
import { __resetDungeonForTests, type Dungeon } from "../store.ts";
import { dungeonTestid } from "../testids.ts";
import {
  CONTENT,
  EXTRACTABLE,
  LOCKED,
  STARTERS,
  resetBindings,
  runState,
  seedFrom,
  unlocks,
  wasmBindings,
} from "../test/fixtures.ts";
import { expectOnePageTitle } from "../../test/pageTitle.ts";
import { StartScreen } from "./StartScreen.tsx";

vi.mock("../../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../test/fixtures.ts")).wasmBindings,
}));

const TODAY = "2026-11-01";

function dungeonOf(over: Partial<Dungeon> = {}): Dungeon {
  return {
    content: CONTENT,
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

function show(dungeon: Dungeon = dungeonOf(), onEnter: () => void = vi.fn()): { dungeon: Dungeon; onEnter: () => void } {
  render(<StartScreen dungeon={dungeon} onEnter={onEnter} />);
  return { dungeon, onEnter };
}

const byId = (id: string): HTMLElement => screen.getByTestId(id);

function pick(): void {
  fireEvent.click(screen.getByTestId(dungeonTestid.preset("first-charge")));
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-01T12:00:00Z"));
  window.localStorage.clear();
  __resetDungeonForTests();
  resetBindings();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  __resetDungeonForTests();
  resetLocaleForTests();
});

describe("B14 the modes", () => {
  it("B14 Sandbox and disabled Campaign", async () => {
    show();

    expect(byId(dungeonTestid.modeSandbox)).toBeChecked();
    expect(byId(dungeonTestid.modeSandbox)).toBeEnabled();
    expect(byId(dungeonTestid.modeCampaign)).toBeDisabled();
    expect(byId(dungeonTestid.modeCampaign)).not.toBeChecked();
    expect(byId(dungeonTestid.campaignNote).textContent).toBe("Not open yet.");

    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(byId(dungeonTestid.campaignNote).textContent).toBe("尚未开放。");
  });
});

describe("R711000 the start screen's counts", () => {
  it("R711000 the level, the slot counts and the relic counts print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      show();
      expect(byId(dungeonTestid.level)).toHaveTextContent(`Starting deck level ${arabicDigits(1)}`);
      expect(byId(dungeonTestid.slot("Common"))).toHaveTextContent(`${arabicDigits(5)} × Common`);
      expect(byId(dungeonTestid.relicCount)).toHaveTextContent(
        `Relics: ${arabicDigits(0)} of ${arabicDigits(3)}`,
      );
    } finally {
      restore();
    }
  });
});

describe("R3223000 the start screen's title", () => {
  it("R3223000 the screen has one visible h1, the PageTitle", () => {
    show();
    expectOnePageTitle("Dungeon run");
    expect(screen.queryByRole("heading", { name: "JackiOh" })).toBeNull();
  });
});

describe("B15 the seed", () => {
  it("B15 daily random and typed seeds", () => {
    show();

    // The day's run first, from today's date (UTC) and the day's first run number.
    expect(byId(dungeonTestid.seedDaily)).toBeChecked();
    expect(wasmBindings.runDailySeed).toHaveBeenLastCalledWith(TODAY, 1);
    expect(byId(dungeonTestid.seedValue)).toHaveTextContent(`Seed: ${seedFrom(`daily:${TODAY}:1`)}`);

    // A random seed is drawn from a random number, and drawn again on every press.
    const drawn = (): string[] => wasmBindings.runSeed.mock.calls.map(([source]) => source).filter((source) => source !== "length");
    const before = drawn().length;
    fireEvent.click(byId(dungeonTestid.seedRandom));
    expect(byId(dungeonTestid.seedRandom)).toBeChecked();
    expect(drawn()).toHaveLength(before + 1);
    const first = byId(dungeonTestid.seedValue).textContent;
    expect(first).toBe(`Seed: ${seedFrom(drawn().at(-1) ?? "")}`);
    fireEvent.click(byId(dungeonTestid.seedRandom));
    expect(drawn()).toHaveLength(before + 2);
    expect(byId(dungeonTestid.seedValue).textContent).toBe(`Seed: ${seedFrom(drawn().at(-1) ?? "")}`);
    expect(byId(dungeonTestid.seedValue).textContent).not.toBe(first);

    // A typed seed is six capital letters: anything else is refused, and the run cannot start on it.
    pick();
    fireEvent.click(byId(dungeonTestid.seedTyped));
    const input = byId(dungeonTestid.seedInput);
    for (const wrong of ["ABC", "abcdef", "ABCDEFG", "AB1DEF", "AB DEF"]) {
      fireEvent.change(input, { target: { value: wrong } });
      expect(byId(dungeonTestid.seedError)).toHaveTextContent("A seed is 6 capital letters, A to Z.");
      expect(byId(dungeonTestid.startRun)).toBeDisabled();
    }
    fireEvent.change(input, { target: { value: "QWERTY" } });
    expect(screen.queryByTestId(dungeonTestid.seedError)).toBeNull();
    expect(byId(dungeonTestid.seedValue)).toHaveTextContent("Seed: QWERTY");
    expect(byId(dungeonTestid.startRun)).toBeEnabled();
  });

  it("B15 the run starts on the seed chosen", () => {
    const { dungeon } = show();
    pick();

    fireEvent.click(byId(dungeonTestid.startRun));
    expect(dungeon.start).toHaveBeenLastCalledWith({
      seed: seedFrom(`daily:${TODAY}:1`),
      starter: STARTERS,
      artifacts: [],
      curses: [],
    });

    fireEvent.click(byId(dungeonTestid.seedTyped));
    fireEvent.change(byId(dungeonTestid.seedInput), { target: { value: "QWERTY" } });
    fireEvent.click(byId(dungeonTestid.startRun));
    expect(dungeon.start).toHaveBeenLastCalledWith(expect.objectContaining({ seed: "QWERTY" }));
  });

  it("B15 the day's number moves on when the day's earlier runs were started on this device", () => {
    window.localStorage.setItem(
      DUNGEON_PROGRESS_KEY,
      JSON.stringify({ v: 1, unlocks: unlocks(), embers: 0, daily: { date: TODAY, started: 2 } }),
    );
    show();

    expect(wasmBindings.runDailySeed).toHaveBeenLastCalledWith(TODAY, 3);
    expect(byId(dungeonTestid.seedValue)).toHaveTextContent(`Seed: ${seedFrom(`daily:${TODAY}:3`)}`);
  });
});

describe("B16 the starting deck", () => {
  it("B16 slots, preset decks and an empty deck", () => {
    // The run refuses a deck of the wrong size, as `run_check_setup` does.
    wasmBindings.runCheckSetup.mockImplementation(
      (setup) => `a starting deck holds 10 cards, not ${String(setup.starter.length)}`,
    );
    show();

    // The level's slots, from the ladder the run states: level 1 has no Epic, Legendary or Mythic slot.
    expect(byId(dungeonTestid.slot("Common"))).toHaveTextContent("5 × Common");
    expect(byId(dungeonTestid.slot("Rare"))).toHaveTextContent("4 × Rare");
    expect(byId(dungeonTestid.slot("Anything"))).toHaveTextContent("1 × Anything");
    expect(screen.queryByTestId(dungeonTestid.slot("Epic"))).toBeNull();
    expect(wasmBindings.runConstants).toHaveBeenCalled();

    const presets = byId(dungeonTestid.presets);
    for (const [id, name, theme] of [
      ["first-charge", "First Charge", "Cheap Units that hit fast and hit hard."],
      ["spell-tricks", "Spell tricks", "Spells and helpers that out-trick the enemy."],
      ["hold-the-line", "Hold the line", "Tough bodies that hold the line, then win late."],
    ] as Array<[string, string, string]>) {
      const tile = within(presets).getByTestId(dungeonTestid.preset(id));
      expect(tile).toHaveTextContent(name);
      expect(tile).toHaveTextContent(theme);
      expect(tile).toHaveAttribute("aria-pressed", "false");
    }

    // The deck is empty and out of the size the run states; the run cannot start on it.
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 0 of 10");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Common 0 of 5");
    expect(byId(dungeonTestid.startRun)).toBeDisabled();
  });

  it("presets: picking a preset fills the deck, and starting then starts a run with that deck", () => {
    wasmBindings.runCheckSetup.mockImplementation((setup) =>
      setup.starter.length === 10 ? null : `a starting deck holds 10 cards, not ${String(setup.starter.length)}`,
    );
    const { dungeon } = show();
    const tile = byId(dungeonTestid.preset("first-charge"));
    fireEvent.click(tile);

    // The deck holds the preset's ten, and the tile reads picked; the run no longer refuses it.
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 10 of 10");
    expect(tile).toHaveAttribute("aria-pressed", "true");
    for (const id of STARTERS) expect(byId(dungeonTestid.card(id))).toBeInTheDocument();
    expect(screen.queryByTestId(dungeonTestid.setupRefusal)).toBeNull();

    // The deck stays tweakable: one card put back through the deck list...
    fireEvent.click(byId(dungeonTestid.card(STARTERS[1] ?? "")));
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 9 of 10");
    expect(tile).toHaveAttribute("aria-pressed", "false");

    // ...and taken again through the browser's detail view.
    fireEvent.click(screen.getByTestId(poolCardId(STARTERS[1] ?? "")));
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 10 of 10");

    fireEvent.click(byId(dungeonTestid.startRun));
    // The re-added card is last: the deck holds the preset's ten in the order they were taken.
    expect(dungeon.start).toHaveBeenLastCalledWith({
      seed: seedFrom(`daily:${TODAY}:1`),
      starter: [...STARTERS.filter((id) => id !== STARTERS[1]), STARTERS[1]],
      artifacts: [],
      curses: [],
    });
  });

  it("builder: the browser offers only unlocked cards, and search and filters narrow the pool", () => {
    show();

    // Only the unlocked cards are offered, in the pool's own grid.
    const pool = byId(CARD_POOL);
    for (const id of STARTERS) expect(within(pool).getByTestId(poolCardId(id))).toBeInTheDocument();
    expect(screen.queryByTestId(poolCardId(EXTRACTABLE))).toBeNull();
    expect(screen.queryByTestId(poolCardId(LOCKED))).toBeNull();
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "10");

    fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: "felinor" } });
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "2");
    expect(screen.getByTestId(poolCardId("traininggrounds-017"))).toBeInTheDocument();
    expect(screen.getByTestId(poolCardId("traininggrounds-023"))).toBeInTheDocument();
    expect(screen.queryByTestId(poolCardId("traininggrounds-001"))).toBeNull();

    // A type chip narrows it too; clearing brings every unlocked card back.
    fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: "" } });
    fireEvent.click(screen.getByTestId(filterTypeId("Spell")));
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "1");
    expect(screen.getByTestId(poolCardId("traininggrounds-011"))).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "10");

    fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: "xyznothing" } });
    expect(screen.getByTestId(DB_EMPTY)).toHaveTextContent("No card matches these filters.");
  });

  it("R5737000 slots meter shows the run's fill, and a refused deck shows runCheckSetup's reason", () => {
    wasmBindings.runCheckSetup.mockImplementation((setup) =>
      setup.starter.length === 10 ? null : `a starting deck holds 10 cards, not ${String(setup.starter.length)}`,
    );
    show();
    pick();

    // The meter reads the run's own fill: seven Commons and three Rares fill level 1's slots exactly,
    // the sixth and seventh Commons sitting in a Rare and the Anything slot.
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Common 5 of 5");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Rare 4 of 4");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Anything 1 of 1");

    // The run's refusal is shown as it says it, and the run does not start.
    fireEvent.click(byId(dungeonTestid.card(STARTERS[0] ?? "")));
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 9 of 10");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Common 5 of 5");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Anything 0 of 1");
    expect(byId(dungeonTestid.setupRefusal)).toHaveTextContent("a starting deck holds 10 cards, not 9");
    expect(byId(dungeonTestid.startRun)).toBeDisabled();
  });

  it("R5737000 a deck with too many cards of a rank reads that rank over its count beside the run's refusal", async () => {
    const real = await vi.importActual<typeof import("../../wasm/index.ts")>("../../wasm/index.ts");
    wasmBindings.runCheckSetup.mockImplementation(real.runCheckSetup);
    // Every card a Rare: level 1's four Rare slots and its Anything slot take five, and the other five
    // need a slot of Rare or better that the level lacks.
    const content = { ...CONTENT, pool: CONTENT.pool.map((card) => ({ ...card, rarity: "Rare" as const })) };
    show(dungeonOf({ content }));
    pick();

    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Rare 9 of 4");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Anything 1 of 1");
    expect(byId(dungeonTestid.slotsMeter)).toHaveTextContent("Common 0 of 5");
    expect(byId(dungeonTestid.setupRefusal)).toHaveTextContent("10 cards need a slot of Rare or better, and level 1 has 5");
    expect(byId(dungeonTestid.startRun)).toBeDisabled();
  });

  describe("#9310 the deck size, slot and relic points refusals read in Chinese, and unchanged in English", () => {
    const rares = { ...CONTENT, pool: CONTENT.pool.map((card) => ({ ...card, rarity: "Rare" as const })) };
    const cases = [
      {
        content: CONTENT,
        make: () => {
          pick();
          fireEvent.click(byId(dungeonTestid.card(STARTERS[0] ?? "")));
        },
        english: "a starting deck holds 10 cards, not 9",
        chinese: "起始牌组需要 10 张牌，现有 9 张",
      },
      {
        content: rares,
        make: pick,
        english: "10 cards need a slot of Rare or better, and level 1 has 5",
        chinese: "有 10 张牌需要稀有或更高的卡位，而 1 级只有 5 个",
      },
      {
        content: CONTENT,
        make: () => {
          pick();
          // Diamond's 5 and platinum's 4.
          fireEvent.click(byId(dungeonTestid.relic("sun-idol")));
          fireEvent.click(byId(dungeonTestid.relic("moon-idol")));
        },
        english: "the relics are worth 9 points, over 8",
        chinese: "遗物价值 9 点，超过了 8 点",
      },
    ];

    it.each(cases)("#9310 $english", async ({ content, make, english, chinese }) => {
      const real = await vi.importActual<typeof import("../../wasm/index.ts")>("../../wasm/index.ts");
      wasmBindings.runCheckSetup.mockImplementation(real.runCheckSetup);
      for (const [locale, words] of [
        ["en", english],
        ["zh-CN", chinese],
      ] as const) {
        await setLocale(locale);
        show(dungeonOf({ content }));
        make();
        expect(byId(dungeonTestid.setupRefusal).textContent).toBe(words);
        cleanup();
      }
    });
  });

  it("B16 a deck that stands starts the run, and one the run then refuses says why", () => {
    wasmBindings.runCheckSetup.mockImplementation((setup) =>
      setup.starter.length === 10 ? null : `a starting deck holds 10 cards, not ${String(setup.starter.length)}`,
    );
    const start = vi.fn<Dungeon["start"]>(() => ({ say: () => "Finish or abandon the run in progress first." }));
    const onEnter = vi.fn();
    show(dungeonOf({ start }), onEnter);
    pick();
    expect(screen.queryByTestId(dungeonTestid.setupRefusal)).toBeNull();
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 10 of 10");

    // The deck is as many cards as it holds: another is not taken, and the run is asked for nothing.
    fireEvent.click(byId(dungeonTestid.startRun));
    expect(byId(dungeonTestid.setupRefusal)).toHaveTextContent("Finish or abandon the run in progress first.");
    expect(onEnter).not.toHaveBeenCalled();

    start.mockReturnValue(null);
    fireEvent.click(byId(dungeonTestid.startRun));
    expect(onEnter).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(dungeonTestid.setupRefusal)).toBeNull();
  });

  it("B16 an extracted card joins the cards offered, and the run refuses more than the deck's size", () => {
    wasmBindings.runCheckSetup.mockImplementation((setup) =>
      setup.starter.length === 10 ? null : `a starting deck holds 10 cards, not ${String(setup.starter.length)}`,
    );
    show(dungeonOf({ progress: { unlocks: unlocks({ cards: [EXTRACTABLE, STARTERS[0] ?? ""] }), embers: 0 } }));

    // An extracted card is offered beside the starters, and a card that is both is offered once.
    expect(screen.getByTestId(poolCardId(EXTRACTABLE))).toBeInTheDocument();
    expect(screen.queryByTestId(poolCardId(LOCKED))).toBeNull();
    expect(screen.getAllByTestId(poolCardId(STARTERS[0] ?? ""))).toHaveLength(1);
    pick();
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 10 of 10");

    // An eleventh card is taken through the browser, and the run refuses the deck word for word.
    fireEvent.click(screen.getByTestId(poolCardId(EXTRACTABLE)));
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 11 of 10");
    expect(byId(dungeonTestid.setupRefusal)).toHaveTextContent("a starting deck holds 10 cards, not 11");
    expect(byId(dungeonTestid.startRun)).toBeDisabled();
    fireEvent.click(byId(dungeonTestid.card(EXTRACTABLE)));
    expect(byId(dungeonTestid.chosenCount)).toHaveTextContent("Cards: 10 of 10");
    expect(screen.queryByTestId(dungeonTestid.setupRefusal)).toBeNull();
  });

  it("B16 relics are shown with their points out of the most, at most three, and offer only those unlocked", () => {
    show();

    // The starting relics a run may take: a combat or an economic one that starts unlocked; no enemy's,
    // no blessing, and not the one a final boss has still to give.
    for (const id of ["lucky-coin", "steel-tooth", "sun-idol", "moon-idol"]) {
      expect(byId(dungeonTestid.relic(id))).toBeInTheDocument();
    }
    for (const id of ["locked-sigil", "war-banner", "blessing-of-dawn"]) {
      expect(screen.queryByTestId(dungeonTestid.relic(id))).toBeNull();
    }
    expect(byId(dungeonTestid.relic("sun-idol"))).toHaveTextContent("Points: 5");
    expect(byId(dungeonTestid.relicCount)).toHaveTextContent("Relics: 0 of 3");
    expect(byId(dungeonTestid.relicPoints)).toHaveTextContent("Relic points: 0 of 8");

    fireEvent.click(byId(dungeonTestid.relic("lucky-coin")));
    fireEvent.click(byId(dungeonTestid.relic("steel-tooth")));
    fireEvent.click(byId(dungeonTestid.relic("sun-idol")));
    expect(byId(dungeonTestid.relicCount)).toHaveTextContent("Relics: 3 of 3");
    // Their points are the tiers' (1 + 3 + 5), shown over the eight; the run says whether that stands.
    expect(byId(dungeonTestid.relicPoints)).toHaveTextContent("Relic points: 9 of 8");
    expect(byId(dungeonTestid.relic("moon-idol"))).toBeDisabled();

    fireEvent.click(byId(dungeonTestid.relic("sun-idol")));
    expect(byId(dungeonTestid.relicPoints)).toHaveTextContent("Relic points: 4 of 8");
    expect(byId(dungeonTestid.relic("moon-idol"))).toBeEnabled();
  });

  it("B16 an extracted relic is offered, and the relics taken go to the run", () => {
    wasmBindings.runCheckSetup.mockReturnValue(null);
    const { dungeon } = show(dungeonOf({ progress: { unlocks: unlocks({ artifacts: ["locked-sigil"] }), embers: 0 } }));
    pick();

    fireEvent.click(byId(dungeonTestid.relic("locked-sigil")));
    fireEvent.click(byId(dungeonTestid.relic("lucky-coin")));
    expect(byId(dungeonTestid.relicPoints)).toHaveTextContent("Relic points: 3 of 8");
    fireEvent.click(byId(dungeonTestid.startRun));
    expect(dungeon.start).toHaveBeenCalledWith(expect.objectContaining({ artifacts: ["locked-sigil", "lucky-coin"] }));
  });
});

describe("B17 the curses", () => {
  it("B17 curse tiers stack", () => {
    wasmBindings.runCheckSetup.mockReturnValue(null);
    const { dungeon } = show();
    pick();

    expect(byId(dungeonTestid.cursePoints)).toHaveTextContent("Curse points: 0");
    expect(byId(dungeonTestid.curse("heavy-hands"))).toHaveTextContent("Points: 2");
    expect(byId(dungeonTestid.curse("frail"))).toHaveTextContent("Points: 3");

    fireEvent.click(byId(dungeonTestid.curse("heavy-hands")));
    expect(byId(dungeonTestid.cursePoints)).toHaveTextContent("Curse points: 2");
    // A second curse stacks on the first, and both stay taken.
    fireEvent.click(byId(dungeonTestid.curse("frail")));
    expect(byId(dungeonTestid.cursePoints)).toHaveTextContent("Curse points: 5");
    expect(byId(dungeonTestid.curse("heavy-hands"))).toHaveAttribute("aria-pressed", "true");
    expect(byId(dungeonTestid.curse("frail"))).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(byId(dungeonTestid.startRun));
    expect(dungeon.start).toHaveBeenCalledWith(expect.objectContaining({ curses: ["heavy-hands", "frail"] }));

    fireEvent.click(byId(dungeonTestid.curse("heavy-hands")));
    expect(byId(dungeonTestid.cursePoints)).toHaveTextContent("Curse points: 3");
  });
});

describe("B18 the starting deck's level", () => {
  it("B18 Embers buy the next level", () => {
    const buyLevel = vi.fn<Dungeon["buyLevel"]>(() => null);
    show(dungeonOf({ progress: { unlocks: unlocks(), embers: 30 }, buyLevel }));

    expect(byId(dungeonTestid.embers)).toHaveTextContent("Embers: 30");
    expect(byId(dungeonTestid.level)).toHaveTextContent("Starting deck level 1");
    // The price is the run's own for the level (`runLevelCost`).
    expect(wasmBindings.runLevelCost).toHaveBeenCalledWith(1);
    expect(byId(dungeonTestid.buyLevel)).toHaveTextContent("Raise to level 2 for 10 Embers");

    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(buyLevel).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(dungeonTestid.buyRefusal)).toBeNull();
  });

  it("B18 a purchase the store refuses says why, and the top level has nothing more to buy", () => {
    const buyLevel = vi.fn<Dungeon["buyLevel"]>(() => ({ say: () => "You need 10 Embers to raise your starting deck." }));
    const view = render(<StartScreen dungeon={dungeonOf({ buyLevel })} onEnter={vi.fn()} />);

    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(byId(dungeonTestid.buyRefusal)).toHaveTextContent("You need 10 Embers to raise your starting deck.");

    view.rerender(<StartScreen dungeon={dungeonOf({ progress: { unlocks: unlocks({ level: 6 }), embers: 500 } })} onEnter={vi.fn()} />);
    expect(screen.queryByTestId(dungeonTestid.buyLevel)).toBeNull();
    expect(screen.getByText("Your starting deck is at its top level.")).toBeInTheDocument();
    expect(byId(dungeonTestid.slot("Anything"))).toHaveTextContent("2 × Anything");
    expect(screen.queryByTestId(dungeonTestid.slot("Common"))).toBeNull();
  });
});

describe("R6707000 the not-enough-Embers alert", () => {
  const refuse = (): Dungeon["buyLevel"] => vi.fn<Dungeon["buyLevel"]>(() => ({ say: () => "You need 10 Embers to raise your starting deck." }));

  it("R6707000 a refused raise's alert goes when the Embers or the level change and stays while they do not", () => {
    const buyLevel = refuse();
    const at = (embers: number, level = 1): ReactElement => (
      <StartScreen dungeon={dungeonOf({ progress: { unlocks: unlocks({ level }), embers }, buyLevel })} onEnter={vi.fn()} />
    );
    const view = render(at(5));

    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(byId(dungeonTestid.buyRefusal)).toBeInTheDocument();

    // The same Embers and level: the alert stays.
    view.rerender(at(5));
    expect(byId(dungeonTestid.buyRefusal)).toBeInTheDocument();

    // More Embers: it goes, and does not come back when the Embers return to what it was given at.
    view.rerender(at(12));
    expect(screen.queryByTestId(dungeonTestid.buyRefusal)).toBeNull();
    view.rerender(at(5));
    expect(screen.queryByTestId(dungeonTestid.buyRefusal)).toBeNull();

    // The same Embers at another level: a refusal given at level 1 goes at level 3.
    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(byId(dungeonTestid.buyRefusal)).toBeInTheDocument();
    view.rerender(at(5, 3));
    expect(screen.queryByTestId(dungeonTestid.buyRefusal)).toBeNull();
  });

  it("R6707000 a raise that succeeds shows no alert", () => {
    const buyLevel = vi.fn<Dungeon["buyLevel"]>(() => null);
    show(dungeonOf({ progress: { unlocks: unlocks(), embers: 30 }, buyLevel }));

    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(buyLevel).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(dungeonTestid.buyRefusal)).toBeNull();
  });

  it("R6707000 abandoning a run that pays Embers drops the not-enough-Embers alert", () => {
    const saved = dungeonOf({ run: runState({ phase: { phase: "map" } }), progress: { unlocks: unlocks(), embers: 5 }, buyLevel: refuse() });
    // The store's abandon settles the run: the lost run pays Embers and the saved run is gone.
    function Page(): ReactElement {
      const [dungeon, setDungeon] = useState(saved);
      const abandon = (): void => {
        setDungeon(dungeonOf({ run: null, progress: { unlocks: unlocks(), embers: 25 }, buyLevel: refuse() }));
      };
      return <StartScreen dungeon={{ ...dungeon, abandon }} onEnter={vi.fn()} />;
    }
    render(<Page />);

    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(byId(dungeonTestid.buyRefusal)).toBeInTheDocument();
    expect(byId(dungeonTestid.embers)).toHaveTextContent("Embers: 5");

    fireEvent.click(byId(dungeonTestid.abandonRun));
    fireEvent.click(byId(dungeonTestid.abandonConfirm));
    expect(screen.queryByTestId(dungeonTestid.saved)).toBeNull();
    expect(byId(dungeonTestid.embers)).toHaveTextContent("Embers: 25");
    expect(screen.queryByTestId(dungeonTestid.buyRefusal)).toBeNull();
  });
});

describe("B19 a run in progress", () => {
  it("B19 a saved run offers continue or abandon", () => {
    const abandon = vi.fn();
    const onEnter = vi.fn();
    show(dungeonOf({ run: runState({ phase: { phase: "map" } }), abandon }), onEnter);

    expect(byId(dungeonTestid.saved)).toHaveTextContent("You have a run in progress.");
    // The setup is not offered beside it: a new run starts once this one is finished or given up.
    expect(screen.queryByTestId(dungeonTestid.startRun)).toBeNull();
    expect(screen.queryByTestId(dungeonTestid.seedDaily)).toBeNull();
    expect(byId(dungeonTestid.embers)).toBeInTheDocument();

    fireEvent.click(byId(dungeonTestid.continueRun));
    expect(onEnter).toHaveBeenCalledTimes(1);
    expect(abandon).not.toHaveBeenCalled();
    // R2972000: Abandon asks first; only Confirm gives the run up.
    fireEvent.click(byId(dungeonTestid.abandonRun));
    expect(abandon).not.toHaveBeenCalled();
    expect(byId(dungeonTestid.abandonAsk)).toHaveTextContent("Abandon this run? It ends here and can't be undone.");
    fireEvent.click(byId(dungeonTestid.abandonConfirm));
    expect(abandon).toHaveBeenCalledTimes(1);
    expect(onEnter).toHaveBeenCalledTimes(1);
  });

  it("R2972000 abandoning a run asks first and only Confirm abandons", () => {
    const abandon = vi.fn();
    show(dungeonOf({ run: runState({ phase: { phase: "map" } }), abandon }));

    fireEvent.click(byId(dungeonTestid.abandonRun));
    expect(abandon).not.toHaveBeenCalled();
    expect(byId(dungeonTestid.abandonAsk)).toHaveAttribute("role", "alertdialog");
    expect(byId(dungeonTestid.abandonCancel)).toHaveFocus();
    // R3221000: the safe choice comes first, the act last.
    const answers = within(byId(dungeonTestid.abandonAsk)).getAllByRole("button");
    expect(answers.map((answer) => answer.getAttribute("data-testid"))).toEqual([
      dungeonTestid.abandonCancel,
      dungeonTestid.abandonConfirm,
    ]);

    fireEvent.click(byId(dungeonTestid.abandonCancel));
    expect(abandon).not.toHaveBeenCalled();
    expect(screen.queryByTestId(dungeonTestid.abandonAsk)).toBeNull();
    expect(byId(dungeonTestid.abandonRun)).toHaveFocus();

    fireEvent.click(byId(dungeonTestid.abandonRun));
    expect(abandon).not.toHaveBeenCalled();
    fireEvent.keyDown(byId(dungeonTestid.abandonCancel), { key: "Escape" });
    expect(abandon).not.toHaveBeenCalled();
    expect(screen.queryByTestId(dungeonTestid.abandonAsk)).toBeNull();
    expect(byId(dungeonTestid.abandonRun)).toBeInTheDocument();
  });

  it("#7743 abandon Confirm wears the danger role, Cancel wears none", () => {
    const abandon = vi.fn();
    show(dungeonOf({ run: runState({ phase: { phase: "map" } }), abandon }));

    fireEvent.click(byId(dungeonTestid.abandonRun));
    expect(byId(dungeonTestid.abandonConfirm)).toHaveClass("button-danger");
    expect(byId(dungeonTestid.abandonCancel)).not.toHaveClass("button-danger");
    // R3221000: the safe choice still comes first, holding the focus.
    const answers = within(byId(dungeonTestid.abandonAsk)).getAllByRole("button");
    expect(answers.map((answer) => answer.getAttribute("data-testid"))).toEqual([
      dungeonTestid.abandonCancel,
      dungeonTestid.abandonConfirm,
    ]);
    expect(byId(dungeonTestid.abandonCancel)).toHaveFocus();
  });

  it("B19 a finished run is no run in progress", () => {
    show(dungeonOf({ run: runState({ phase: { phase: "dead" } }) }));

    expect(screen.queryByTestId(dungeonTestid.saved)).toBeNull();
    expect(byId(dungeonTestid.startRun)).toBeInTheDocument();
  });
});

describe("R7047000 a run the device could not keep", () => {
  it("R7047000 the start screen says a live run is not being kept", () => {
    show(dungeonOf({ notice: "runUnkept" }));

    const notice = byId(dungeonTestid.notice);
    expect(notice).toHaveTextContent("This device couldn't keep your run, so a reload will lose it.");
    expect(notice).toHaveAttribute("role", "status");
  });

  it("R7047000 the notice is worded again on a language switch", async () => {
    show(dungeonOf({ notice: "runUnkept" }));

    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(byId(dungeonTestid.notice)).toHaveTextContent("这台设备没能留住你的闯关，因此重新加载后它将丢失。");
  });
});

describe("R3496000 the patch notice", () => {
  it("R3496000 a run the patch ended is said in one line", () => {
    show(dungeonOf({ notice: "patchEndedRun" }));

    const notice = byId(dungeonTestid.notice);
    expect(notice).toHaveTextContent("The patch ended your last run as lost. What you had extracted is kept.");
    expect(notice).toHaveAttribute("role", "status");
  });

  it("R3496000 no notice ends no notice", () => {
    show();

    expect(screen.queryByTestId(dungeonTestid.notice)).toBeNull();
  });

  it("R711000 a language switch re-words the patch notice and a refused level raise", async () => {
    // The store words refusals when drawn; the fake does the same, so the switch re-words it.
    const buyLevel = vi.fn<Dungeon["buyLevel"]>(() => ({ say: () => t("You need {cost} Embers to raise your starting deck.", { cost: "10" }) }));
    show(dungeonOf({ notice: "patchEndedRun", buyLevel }));

    fireEvent.click(byId(dungeonTestid.buyLevel));
    expect(buyLevel).toHaveBeenCalledTimes(1);
    expect(byId(dungeonTestid.buyRefusal)).toHaveTextContent("You need 10 Embers to raise your starting deck.");
    expect(byId(dungeonTestid.notice)).toHaveTextContent("The patch ended your last run as lost.");

    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(byId(dungeonTestid.buyRefusal)).toHaveTextContent("升级起始牌组需要 10 余烬。");
    expect(byId(dungeonTestid.notice)).toHaveTextContent("版本更新结束了你的上次探险");

    await act(async () => {
      await setLocale("en");
    });
    expect(byId(dungeonTestid.buyRefusal)).toHaveTextContent("You need 10 Embers to raise your starting deck.");
    expect(byId(dungeonTestid.notice)).toHaveTextContent("The patch ended your last run as lost.");
  });
});
