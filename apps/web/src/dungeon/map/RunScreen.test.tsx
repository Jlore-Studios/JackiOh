// B27–B31 (DR14 part F, #2707): the run's screens between fights, on a fake `Dungeon`. Only `runMaxHp`, `runScore` and
// `runEmbers` are mocked: the cards, the shop's prices and the campfire's count are real, and the fake store's `act`
// records every `RunAction` the screens send and answers the configured refusal.

import { act as flush, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Mock } from "vitest";

import type {
  RunAction,
  RunContent,
  RunNode,
  RunNodeKind,
  RunPhase,
  RunState,
  RunStats,
} from "@jackioh/run";

import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../../cards/inspect/constants.ts";
import { INSPECT_HOVER } from "../../cards/inspect/testids.ts";
import { resetFxSettingsForTests, setFxSettings } from "../../fx/settings.ts";
import { formatNumber, resetLocaleForTests, setLocale, t } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import type { StatusLine } from "../../statusLine.ts";
import { PACK_BURST_BY_PACK, PACK_TEAR_MS, packWrapTestid } from "../../packs/packs.ts";
import { navTestid } from "../../routes/nav.tsx";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { TOAST_CLEAR_BOTTOM, windowToastStack } from "../../toast/stack.ts";
import { readSheet } from "../../test/setup.ts";
import type { FxCue } from "../../fx/types.ts";
import { stubWideMap } from "../../test/phoneBar.ts";
import { at } from "../../test/stubServer.ts";
import { COPIED_MS } from "../../net/useCopied.ts";
import { settle } from "../../test/settle.ts";
import { runConstants, runShopPrices } from "../../wasm/index.ts";
import { fightTestid } from "../fight/testids.ts";
import type { Dungeon } from "../store.ts";
import { expectOnePageTitle } from "../../test/pageTitle.ts";
import { RUN_STAT_LABELS } from "./RunOverScreen.tsx";
import {
  MAP_BADGE,
  MAP_BADGE_BOSS,
  MAP_JITTER_Y,
  MAP_NARROW,
  MAP_WALKED_W,
  MAP_WIDE,
  mapBadge,
  mapCenter,
  mapEdges,
  mapJitter,
} from "./MapGraph.tsx";
import { RunScreen } from "./RunScreen.tsx";
import { dungeonMapTestid } from "./testids.ts";

const plan = vi.hoisted(() => ({ maxHp: 20, score: 130, embers: 13 }));

vi.mock("../../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../wasm/index.ts")>();
  return {
    ...actual,
    runMaxHp: (): number => plan.maxHp,
    runScore: (): number => plan.score,
    runEmbers: (): number => plan.embers,
  };
});

/** R10190000: the pack screen's effects director, recording every cue it is asked to play. */
const { playSpy } = vi.hoisted(() => ({ playSpy: vi.fn() }));
vi.mock("../../fx/director.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../fx/director.ts")>();
  return {
    ...actual,
    createFxDirector: () => ({
      play: playSpy,
      clear: () => undefined,
      cut: () => undefined,
      dismissBanner: () => undefined,
      release: () => undefined,
      pause: () => undefined,
      resume: () => undefined,
      active: () => 0,
      particles: () => 0,
      capacity: () => 0,
      shedLevel: () => 0,
      dispose: () => undefined,
    }),
  };
});

const CONTENT: RunContent = {
  pool: [
    { id: "core-001", name: "Big D-fender", rarity: "Common", set: "Core", cardType: "Unit", tags: [], immutable: false, immutableRadiant: false },
    { id: "core-002", name: "Speciesist", rarity: "Common", set: "Core", cardType: "Unit", tags: [], immutable: false, immutableRadiant: false },
    { id: "core-003", name: "Right-house defender", rarity: "Common", set: "Core", cardType: "Unit", tags: [], immutable: false, immutableRadiant: false },
    { id: "core-004", name: "Gary the Gambler", rarity: "Common", set: "Core", cardType: "Unit", tags: [], immutable: false, immutableRadiant: false },
  ],
  starterAccess: ["core-001", "core-002", "core-003", "core-004"],
  enemies: [],
  passives: [
    {
      id: "test-relic-might",
      name: "Might Relic",
      kind: "economic",
      text: "Gain 1 more Coin after each fight.",
      tier: "silver",
      effect: { type: "coinsPerFight", n: 1 },
      starter: true,
      unobtainable: false,
      god: null,
    },
    {
      id: "test-relic-skip",
      name: "Skip Relic",
      kind: "economic",
      text: "A pack may be kept empty, for Coins.",
      tier: "bronze",
      effect: { type: "skip", coins: 5 },
      starter: false,
      unobtainable: false,
      god: null,
    },
    {
      id: "test-relic-haggle",
      name: "Haggle Relic",
      kind: "economic",
      text: "Shop Coin prices fall by 20%.",
      tier: "bronze",
      effect: { type: "shopDiscount", percent: 20 },
      starter: false,
      unobtainable: false,
      god: null,
    },
    {
      id: "test-boss-crown",
      name: "Boss Crown",
      kind: "enemy",
      text: "The final boss's own.",
      tier: "diamond",
      effect: null,
      starter: false,
      unobtainable: true,
      god: null,
    },
    {
      id: "test-blessing-dawn",
      name: "Blessing of Dawn",
      kind: "blessing",
      text: "Heal 3 after each fight.",
      tier: null,
      effect: null,
      starter: false,
      unobtainable: false,
      god: "Dawn",
    },
  ],
  events: [
    {
      id: "test-event",
      text: "A stranger offers a deal.",
      options: [
        { text: "Lose 5 max Health for 5 Coins", maxHp: -5, coins: 5, tickets: 0, card: false, artifact: false },
        { text: "Walk away", maxHp: 0, coins: 0, tickets: 0, card: false, artifact: false },
      ],
    },
  ],
  curses: [
    {
      id: "test-curse-heavy",
      name: "Heavy Hands",
      text: "Enemies start each fight with 5 more health.",
      points: 2,
    },
  ],
};

const STAT_KEYS = Object.keys(RUN_STAT_LABELS) as (keyof RunStats)[];

/** Every stat distinct, so the run-over screen's rows each prove their own value. */
function statsWith(values: Partial<RunStats> = {}): RunStats {
  const fell: Record<string, number> = {};
  for (const key of STAT_KEYS) fell[key] = 0;
  return { ...fell, ...values } as unknown as RunStats;
}

function node(kind: RunNode["kind"], extra: Partial<RunNode> = {}): RunNode {
  return { kind, enemy: null, event: null, artifact: null, column: 0, next: [], ...extra };
}

/** The node's drawn icon (#3229), in place of a system emoji. */
function expectIcon(button: HTMLElement, kind: RunNodeKind): void {
  expect(button.querySelector(`svg[data-icon="${kind}"]`)).toBeInTheDocument();
}

function enemy(name: string, tier = 1): RunNode["enemy"] {
  return { id: `enemy-${name}`, name, tier, deck: ["core-001"], artifacts: [] };
}

/** Two acts: rows 0–3 end at the mini-boss, 4–6 at the final boss. Each `next` (R3583000) leads row 0's fight to
 * row 1's first three, its elite to the three after the first, and the mini-boss to both of row 4's. */
const MAP: RunState["map"] = [
  [
    node("fight", { enemy: enemy("Cave Troll"), column: 2, next: [0, 1, 2] }),
    node("elite", { enemy: enemy("Elite Guard"), column: 3, next: [1, 2, 3] }),
  ],
  [
    node("shop", { column: 1, next: [0] }),
    node("campfire", { column: 2, next: [0] }),
    node("event", { event: "test-event", column: 3, next: [0] }),
    node("shrine", { column: 4, next: [0] }),
    node("chest", { column: 5, next: [0] }),
  ],
  [node("campfire", { column: 3, next: [0] })],
  [node("miniBoss", { enemy: enemy("Mini Boss", 5), artifact: "test-relic-might", column: 3, next: [0, 1] })],
  [
    node("fight", { enemy: enemy("Road Thug", 6), column: 2, next: [0] }),
    node("ghost", { enemy: enemy("Ghost", 6), column: 3, next: [0] }),
  ],
  [node("campfire", { column: 3, next: [0] })],
  [node("boss", { enemy: enemy("Final Boss", 15), artifact: "test-boss-crown", column: 3 })],
];

const DECK: RunState["deck"] = [
  { id: "core-001", radiant: false, buffs: 0 },
  { id: "core-002", radiant: true, buffs: 2 },
  { id: "core-003", radiant: false, buffs: 0 },
];

function runWith(phase: RunPhase, extra: Partial<RunState> = {}): RunState {
  return {
    seed: "ABCDEF",
    rngCursor: 0,
    map: MAP,
    row: 0,
    col: 0,
    hp: 7,
    maxHpBonus: 0,
    deck: DECK,
    artifacts: [{ id: "test-relic-might", level: 2 }],
    blessings: [],
    curses: [],
    coins: 11,
    tickets: 3,
    extractedCards: [],
    extractedArtifacts: [],
    phase,
    stats: statsWith(),
    ...extra,
  };
}

function fakeDungeon(
  run: RunState,
  refusal: string | null = null,
  timeMs: number | null = null,
  trail: readonly number[] = [],
): { dungeon: Dungeon; act: Mock<(action: RunAction) => StatusLine | null>; abandon: Mock<() => void> } {
  // Like the store: the English refusal is worded when drawn, so a switch re-words it.
  const act = vi.fn((_action: RunAction): StatusLine | null => (refusal === null ? null : { say: () => t(refusal) }));
  const abandon = vi.fn((): void => {});
  const dungeon = {
    content: CONTENT,
    progress: { unlocks: { level: 1, cards: [], artifacts: [], owned: null }, embers: 0 },
    run,
    elapsedMs: 0,
    resumedAt: 1_000,
    timeMs,
    trail,
    start: vi.fn(() => null),
    act,
    abandon,
    buyLevel: vi.fn(() => null),
  } as unknown as Dungeon;
  return { dungeon, act, abandon };
}

beforeEach(() => {
  plan.maxHp = 20;
  plan.score = 130;
  plan.embers = 13;
  __resetSettingsForTests();
  resetFxSettingsForTests();
  playSpy.mockClear();
});

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetLocaleForTests();
  vi.useRealTimers();
});

/** B30: HP (the run's max), Coins, Tickets, the deck, the relic held and the score, on every screen. */
function expectHud(coins = "11", tickets = "3"): void {
  expect(screen.getByTestId(dungeonMapTestid.hp)).toHaveTextContent("Health: 20");
  expect(screen.getByTestId(dungeonMapTestid.coins)).toHaveTextContent(coins);
  expect(screen.getByTestId(dungeonMapTestid.tickets)).toHaveTextContent(tickets);
  expect(screen.getByTestId(dungeonMapTestid.deckSize)).toHaveTextContent("3");
  const chip = screen.getByTestId(dungeonMapTestid.hudArtifact(0));
  expect(chip).toHaveTextContent("Might Relic");
  expect(chip).toHaveTextContent("Level 2");
  expect(screen.getByTestId(dungeonMapTestid.score)).toHaveTextContent("130");
}

describe("R3223000 the run screen's title", () => {
  it("R3223000 the screen has one visible h1, the PageTitle", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    expectOnePageTitle("Dungeon run");
  });
});

describe("B24 the run's time on screen between fights", () => {
  it("B24 the HUD shows the run's time from its start until the run is over", () => {
    vi.useFakeTimers({ now: 66_000, toFake: ["Date"] });
    try {
      const { dungeon } = fakeDungeon(runWith({ phase: "map" }));
      render(<RunScreen dungeon={dungeon} />);
      expect(within(screen.getByTestId(dungeonMapTestid.hud)).getByTestId(fightTestid.timer)).toHaveTextContent("1:05");
      cleanup();
      render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "dead" })).dungeon} />);
      expect(screen.queryByTestId(fightTestid.timer)).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("R2972000 the run map links back to the Play menu", () => {
  it("R2972000 the run map links back to the Play menu and keeps the run", () => {
    at("/");
    const { dungeon, act, abandon } = fakeDungeon(runWith({ phase: "map" }));
    render(<RunScreen dungeon={dungeon} />);
    const back = screen.getByTestId(navTestid.back);
    expect(back).toHaveAttribute("data-route", "/play");
    fireEvent.click(back);
    expect(window.location.pathname).toBe("/play");
    // Following it sends nothing: the run stays saved, and the start screen offers Continue.
    expect(act).not.toHaveBeenCalled();
    expect(abandon).not.toHaveBeenCalled();
    at("/");
  });
});

describe("R1581000 a run's screen is one screen", () => {
  const SHOP: RunPhase = { phase: "shop", stock: [] };

  it("R1581000 a new phase opens the run's body at its top", () => {
    const { rerender } = render(<RunScreen dungeon={fakeDungeon(runWith(SHOP)).dungeon} />);
    const body = screen.getByTestId(dungeonMapTestid.body);
    body.scrollTop = 120;
    // A purchase leaves the phase as it was, so the list stays where the player had it.
    rerender(<RunScreen dungeon={fakeDungeon(runWith(SHOP, { coins: 1 })).dungeon} />);
    expect(body.scrollTop).toBe(120);
    rerender(<RunScreen dungeon={fakeDungeon(runWith({ phase: "campfire" })).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.body).scrollTop).toBe(0);
  });

  it("R1581000 the map's scroll to the current node comes after the reset", () => {
    const calls: unknown[] = [];
    const original = HTMLElement.prototype.scrollIntoView;
    HTMLElement.prototype.scrollIntoView = function (this: Element): void {
      calls.push(this);
    };
    const toTop = vi.spyOn(window, "scrollTo").mockImplementation(() => {
      calls.push(window);
    });
    try {
      const { rerender } = render(<RunScreen dungeon={fakeDungeon(runWith(SHOP)).dungeon} />);
      calls.length = 0;
      rerender(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
      expect(calls).toEqual([window, screen.getByTestId(dungeonMapTestid.mapNode(0, 0))]);
    } finally {
      toTop.mockRestore();
      HTMLElement.prototype.scrollIntoView = original;
    }
  });
});

describe("R1581000 the row that finishes a run screen", () => {
  const SHOP: RunPhase = { phase: "shop", stock: [] };

  it("R1581000 only the row that finishes a run screen is pinned", () => {
    writeSettings({ reduceMotion: true });
    const pinned = (testid: string): boolean => screen.getByTestId(testid).closest(".finish-row") !== null;
    const show = (phase: RunPhase, extra: Partial<RunState> = {}): void => {
      cleanup();
      render(<RunScreen dungeon={fakeDungeon(runWith(phase, extra)).dungeon} />);
    };

    show(SHOP);
    expect(pinned(dungeonMapTestid.shopLeave)).toBe(true);
    show({ phase: "shrine", offers: ["test-blessing-dawn"] });
    expect(pinned(dungeonMapTestid.shrineLeave)).toBe(true);
    show({ phase: "campfire" });
    expect(pinned(dungeonMapTestid.campfireRemove)).toBe(true);
    expect(pinned(dungeonMapTestid.campfireMaxHp)).toBe(false);
    show({ phase: "pack", cards: ["core-001", "core-002"], keep: 1 }, { artifacts: [{ id: "test-relic-skip", level: 1 }] });
    expect(pinned(dungeonMapTestid.packKeep)).toBe(true);
    expect(pinned(dungeonMapTestid.packSkip)).toBe(true);
    show({ phase: "extractCard" });
    expect(pinned(dungeonMapTestid.extractNone)).toBe(true);
    show({ phase: "extractArtifact" });
    expect(pinned(dungeonMapTestid.extractNone)).toBe(true);
    show({ phase: "reward", artifact: "test-relic-might", packs: [] });
    expect(pinned(dungeonMapTestid.artifactTake)).toBe(false);
    // R9712000: the run-over screen's Start a new run too, under its statistics.
    show({ phase: "won" });
    expect(pinned(dungeonMapTestid.newRun)).toBe(true);
  });

  it("R7325000 the toasts' stack stays clear of a run's finishing row", () => {
    const host = windowToastStack().host;
    const height = vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(800);
    // Where the stack rests (the bottom right corner) and where the pinned row lies, across the window's foot.
    const boxes = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      if (this === host) return DOMRect.fromRect({ x: 896, y: 560, width: 360, height: 216 });
      if (this.classList.contains("finish-row")) return DOMRect.fromRect({ x: 0, y: 736, width: 1280, height: 64 });
      return DOMRect.fromRect({});
    });
    try {
      const { rerender } = render(<RunScreen dungeon={fakeDungeon(runWith(SHOP)).dungeon} />);
      expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("64px");
      rerender(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
      expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("0px");
    } finally {
      boxes.mockRestore();
      height.mockRestore();
    }
  });
});

describe("B27 the map shows the whole map and only the nodes the one stood on leads to go", () => {
  it("B27 R3583000 shows the whole map and only sends go for a node the one stood on leads to", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "map" }));
    render(<RunScreen dungeon={dungeon} />);

    expect(screen.getByTestId(dungeonMapTestid.mapGraph)).toBeInTheDocument();
    const kinds: [number, number, string, RunNodeKind][] = [
      [0, 0, "Fight", "fight"],
      [0, 1, "Elite", "elite"],
      [1, 0, "Shop", "shop"],
      [1, 1, "Campfire", "campfire"],
      [1, 2, "Event", "event"],
      [1, 3, "Shrine", "shrine"],
      [1, 4, "Chest", "chest"],
      [2, 0, "Campfire", "campfire"],
      [3, 0, "Mini-boss", "miniBoss"],
      [4, 0, "Fight", "fight"],
      [6, 0, "Final boss", "boss"],
    ];
    for (const [row, col, label, kind] of kinds) {
      const held = within(screen.getByTestId(dungeonMapTestid.mapNode(row, col)));
      // The details tip repeats the kind, so the label is read from its own span.
      expect(held.getByText(label, { selector: ".dungeon-run-map__label" })).toBeInTheDocument();
      expectIcon(screen.getByTestId(dungeonMapTestid.mapNode(row, col)), kind);
    }
    expect(screen.getByTestId(dungeonMapTestid.mapNode(0, 0))).toHaveTextContent("Cave Troll");
    expect(screen.getByTestId(dungeonMapTestid.mapArtifact(3, 0))).toHaveTextContent("Might Relic");
    expect(screen.getByTestId(dungeonMapTestid.mapArtifact(6, 0))).toHaveTextContent("Boss Crown");
    expect(screen.queryByTestId(dungeonMapTestid.mapArtifact(0, 0))).not.toBeInTheDocument();
    expect(
      within(screen.getByTestId(dungeonMapTestid.mapNode(0, 0))).getByTestId(dungeonMapTestid.mapCurrent),
    ).toBeInTheDocument();

    // jest-dom's `toBeDisabled` reads no `aria-disabled`, so the live set is read straight off it.
    for (const col of [0, 1, 2]) {
      expect(screen.getByTestId(dungeonMapTestid.mapNode(1, col))).not.toHaveAttribute("aria-disabled");
    }
    for (const [row, col] of [[0, 0], [0, 1], [1, 3], [1, 4], [2, 0], [3, 0], [4, 0], [6, 0]] as const) {
      expect(screen.getByTestId(dungeonMapTestid.mapNode(row, col))).toHaveAttribute("aria-disabled", "true");
    }
    fireEvent.click(screen.getByTestId(dungeonMapTestid.mapNode(1, 2)));
    expect(act).toHaveBeenCalledTimes(1);
    expect(act).toHaveBeenCalledWith({ type: "go", col: 2 });
    // A node out of reach sends nothing: its tap opens its details instead.
    fireEvent.click(screen.getByTestId(dungeonMapTestid.mapNode(1, 3)));
    expect(act).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(dungeonMapTestid.mapNode(1, 3))).toHaveAttribute("data-open", "true");
    expectHud();
  });

  it("B27 R3583000 before the first step any node of the first row can be chosen", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "map" }, { row: null, col: 0 }));
    render(<RunScreen dungeon={dungeon} />);

    expect(screen.queryByTestId(dungeonMapTestid.mapCurrent)).not.toBeInTheDocument();
    for (const col of [0, 1]) expect(screen.getByTestId(dungeonMapTestid.mapNode(0, col))).not.toHaveAttribute("aria-disabled");
    for (const col of [0, 1, 2, 3, 4]) {
      expect(screen.getByTestId(dungeonMapTestid.mapNode(1, col))).toHaveAttribute("aria-disabled", "true");
    }
    fireEvent.click(screen.getByTestId(dungeonMapTestid.mapNode(0, 1)));
    expect(act).toHaveBeenCalledWith({ type: "go", col: 1 });
  });

  it("B27 R3583000 past a beaten boss the whole map stays, and the boss leads to every node of the next act", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "map" }, { row: 3, col: 0 }));
    render(<RunScreen dungeon={dungeon} />);

    expect(screen.getByTestId(dungeonMapTestid.mapGraph)).toBeInTheDocument();
    expect(
      within(screen.getByTestId(dungeonMapTestid.mapNode(3, 0))).getByTestId(dungeonMapTestid.mapCurrent),
    ).toBeInTheDocument();
    const ghost = screen.getByTestId(dungeonMapTestid.mapNode(4, 1));
    expect(ghost).toHaveTextContent("Ghost");
    expectIcon(ghost, "ghost");
    expect(ghost).not.toHaveAttribute("aria-disabled");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(4, 0))).not.toHaveAttribute("aria-disabled");
    const boss = screen.getByTestId(dungeonMapTestid.mapNode(6, 0));
    expect(boss).toHaveTextContent("Final boss");
    expectIcon(boss, "boss");
    expect(boss).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(5, 0))).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.mapNode(4, 0)));
    expect(act).toHaveBeenCalledWith({ type: "go", col: 0 });
  });
});

describe("#3587 the climbing-path map", () => {
  it("#3587 the graph draws one line per edge of the run's map", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    const lines = screen.getByTestId(dungeonMapTestid.mapGraph).querySelectorAll('line[data-testid^="dungeon-run-map-edge-"]');
    // Row 0's 3 + 3, row 1's 5, row 2's 1, the mini-boss's 2, row 4's 2, row 5's 1.
    expect(lines).toHaveLength(17);
    for (const [row, col, to] of [[0, 0, 0], [0, 0, 2], [0, 1, 3], [3, 0, 1], [5, 0, 0]] as const) {
      expect(screen.getByTestId(dungeonMapTestid.mapEdge(row, col, to))).toBeInTheDocument();
    }
    expect(mapEdges(runWith({ phase: "map" }))).toHaveLength(17);
  });

  it("#3587 only the nodes the current one leads to are enabled, and only they send go", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "map" }));
    render(<RunScreen dungeon={dungeon} />);
    for (const col of [0, 1, 2]) {
      expect(screen.getByTestId(dungeonMapTestid.mapNode(1, col))).not.toHaveAttribute("aria-disabled");
    }
    for (const [row, col] of [[0, 0], [0, 1], [1, 3], [1, 4], [2, 0], [3, 0], [4, 0], [6, 0]] as const) {
      expect(screen.getByTestId(dungeonMapTestid.mapNode(row, col))).toHaveAttribute("aria-disabled", "true");
    }
    fireEvent.click(screen.getByTestId(dungeonMapTestid.mapNode(1, 0)));
    expect(act).toHaveBeenCalledWith({ type: "go", col: 0 });
    fireEvent.click(screen.getByTestId(dungeonMapTestid.mapNode(2, 0)));
    expect(act).toHaveBeenCalledTimes(1);
  });

  it("#3587 the walked path draws bold and its nodes are marked visited", () => {
    // Stood on row 0's fight, then row 1's shop: the edge between them is the path walked.
    const { dungeon } = fakeDungeon(runWith({ phase: "map" }, { row: 1, col: 0 }), null, null, [0, 0]);
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.mapEdge(0, 0, 0))).toHaveAttribute("data-walked", "true");
    expect(screen.getByTestId(dungeonMapTestid.mapEdge(0, 0, 1))).not.toHaveAttribute("data-walked");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(0, 0))).toHaveTextContent("Visited");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(1, 0))).toHaveTextContent("Visited");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(0, 1))).not.toHaveTextContent("Visited");
  });

  it("#3587 the current node's outgoing edges highlight and older lines dim", () => {
    const { dungeon } = fakeDungeon(runWith({ phase: "map" }, { row: 1, col: 0 }), null, null, [0, 0]);
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.mapEdge(1, 0, 0))).toHaveAttribute("data-live", "true");
    expect(screen.getByTestId(dungeonMapTestid.mapEdge(0, 0, 1))).toHaveAttribute("data-dim", "true");
    expect(screen.getByTestId(dungeonMapTestid.mapEdge(0, 0, 0))).not.toHaveAttribute("data-dim");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(0, 1))).toHaveAttribute("data-dim", "true");
    expect(screen.getByTestId(dungeonMapTestid.mapNode(0, 0))).not.toHaveAttribute("data-dim");
  });

  it("#3587 the bosses show their name, their preseeded relic and a larger badge", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    const boss = screen.getByTestId(dungeonMapTestid.mapNode(6, 0));
    expect(boss).toHaveAccessibleName("Final boss 1: Final Boss");
    expect(within(boss).getByTestId(dungeonMapTestid.mapArtifact(6, 0))).toHaveTextContent("Boss Crown");
    expect(boss.querySelector(".dungeon-run-map__badge")).toHaveStyle({ width: "64px", height: "64px" });
    const mini = screen.getByTestId(dungeonMapTestid.mapNode(3, 0));
    expect(mini).toHaveAccessibleName("Mini-boss 1: Mini Boss");
    expect(within(mini).getByTestId(dungeonMapTestid.mapArtifact(3, 0))).toHaveTextContent("Might Relic");
    expect(mini.querySelector(".dungeon-run-map__badge")).toHaveStyle({ width: "64px", height: "64px" });
    const fight = screen.getByTestId(dungeonMapTestid.mapNode(0, 0));
    expect(fight).toHaveAccessibleName("Fight 1: Cave Troll");
    expect(fight.querySelector(".dungeon-run-map__badge")).toHaveStyle({ width: "44px", height: "44px" });
    expect(mapBadge("boss")).toBe(MAP_BADGE_BOSS);
    expect(mapBadge("miniBoss")).toBe(MAP_BADGE_BOSS);
    expect(mapBadge("fight")).toBe(MAP_BADGE);
  });

  it("#3587 the legend names every node kind", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    const legend = screen.getByTestId(dungeonMapTestid.mapLegend);
    expect(legend).toHaveAttribute("aria-label", "Legend");
    const names: [string, string][] = [
      ["fight", "Fight"],
      ["elite", "Elite"],
      ["ghost", "Ghost"],
      ["miniBoss", "Mini-boss"],
      ["boss", "Final boss"],
      ["shop", "Shop"],
      ["campfire", "Campfire"],
      ["event", "Event"],
      ["chest", "Chest"],
      ["shrine", "Shrine"],
    ];
    for (const [kind, name] of names) {
      expect(within(legend).getByTestId(dungeonMapTestid.mapLegendItem(kind))).toHaveTextContent(name);
    }
  });

  it("#3587 tapping a node opens its details: its kind, its enemy and a boss's relic", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    const boss = screen.getByTestId(dungeonMapTestid.mapNode(6, 0));
    fireEvent.click(boss);
    const tip = screen.getByTestId(dungeonMapTestid.mapTip(6, 0));
    expect(boss).toHaveAttribute("data-open", "true");
    expect(tip).toHaveTextContent("Final boss");
    expect(tip).toHaveTextContent("Final Boss");
    expect(tip).toHaveTextContent("Relic: Boss Crown");
    fireEvent.click(boss);
    expect(boss).not.toHaveAttribute("data-open");
  });

  it("#3587 the current node is marked and scrolled into view", () => {
    const scrolled: Element[] = [];
    const original = HTMLElement.prototype.scrollIntoView;
    HTMLElement.prototype.scrollIntoView = function (this: Element): void {
      scrolled.push(this);
    };
    try {
      render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
      const current = screen.getByTestId(dungeonMapTestid.mapNode(0, 0));
      expect(within(current).getByTestId(dungeonMapTestid.mapCurrent)).toHaveTextContent("You are here");
      expect(scrolled).toContain(current);
    } finally {
      HTMLElement.prototype.scrollIntoView = original;
    }
  });

  it("#3587 the badges sit jittered on their grid columns with row 0 at the bottom", () => {
    const first = mapJitter(0, 2, MAP_NARROW);
    expect(mapJitter(0, 2, MAP_NARROW)).toEqual(first);
    expect(Math.abs(first.x)).toBeLessThanOrEqual(MAP_NARROW.jitterX);
    expect(Math.abs(first.y)).toBeLessThanOrEqual(MAP_JITTER_Y);
    expect(Number.isInteger(first.x)).toBe(true);
    const top = mapCenter(7, 0, 2, MAP_BADGE, MAP_NARROW);
    const below = mapCenter(7, 1, 2, MAP_BADGE, MAP_NARROW);
    expect(top.x).toBe(2 * MAP_NARROW.colW + MAP_NARROW.colW / 2 + first.x);
    expect(top.y).toBeGreaterThan(below.y);
    expect(top.left).toBe(top.x - MAP_BADGE / 2);
    expect(top.top).toBe(top.y - MAP_BADGE / 2);
    expect(MAP_NARROW.colW * 7).toBe(322);
  });

  it("#8946 neighbouring badges never overlap in either layout", () => {
    // The wide caption's width, as the sheet states it.
    const caption = Number(/\.dungeon-run-map__current \{[^}]*?width: (\d+)px/.exec(readSheet("src/dungeon/map/run.css"))?.[1]);
    expect(caption).toBeGreaterThan(0);
    // Both hashes repeat well inside 33 rows.
    for (let row = 0; row < 33; row += 1) {
      for (let column = 0; column < 6; column += 1) {
        const apart = (layout: typeof MAP_NARROW): number =>
          mapCenter(33, row, column + 1, MAP_BADGE, layout).x - mapCenter(33, row, column, MAP_BADGE, layout).x;
        expect(apart(MAP_NARROW), `row ${String(row)} column ${String(column)}, narrow`).toBeGreaterThanOrEqual(MAP_BADGE);
        expect(apart(MAP_WIDE), `row ${String(row)} column ${String(column)}, wide`).toBeGreaterThanOrEqual(caption);
      }
    }
  });

  it.each([
    ["narrow", false, MAP_NARROW],
    ["wide", true, MAP_WIDE],
  ] as const)("#8946 the %s layout places the badges and their lines together", (name, wide, layout) => {
    const restore = stubWideMap(wide);
    try {
      render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
      const graph = screen.getByTestId(dungeonMapTestid.mapGraph);
      expect(graph).toHaveAttribute("data-layout", name);
      // The map's furthest column is 5: six columns.
      expect(graph).toHaveStyle({ width: `${String(6 * layout.colW)}px` });
      const centre = (row: number, col: number): { x: number; y: number } => {
        const { left, top, width, height } = screen.getByTestId(dungeonMapTestid.mapNode(row, col)).style;
        return { x: parseFloat(left) + parseFloat(width) / 2, y: parseFloat(top) + parseFloat(height) / 2 };
      };
      for (const { fromRow, fromCol, to } of mapEdges(runWith({ phase: "map" }))) {
        const line = screen.getByTestId(dungeonMapTestid.mapEdge(fromRow, fromCol, to));
        const from = centre(fromRow, fromCol);
        const into = centre(fromRow + 1, to);
        expect([line.getAttribute("x1"), line.getAttribute("y1")]).toEqual([String(from.x), String(from.y)]);
        expect([line.getAttribute("x2"), line.getAttribute("y2")]).toEqual([String(into.x), String(into.y)]);
      }
    } finally {
      restore();
    }
  });

  it("#8946 a node's button is its badge, placed without a transform, which a press would replace", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.mapNode(0, 0))).toHaveStyle({ width: "44px", height: "44px" });
    expect(screen.getByTestId(dungeonMapTestid.mapNode(3, 0))).toHaveStyle({ width: "64px", height: "64px" });
    const css = readSheet("src/dungeon/map/run.css");
    const rule = /\.app-shell \.dungeon-run-map__node \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toContain("padding: 0");
    expect(rule).not.toMatch(/(?<![\w-])transform\s*:/);
    expect(/\.dungeon-run-map__node > \* \{([^}]*)\}/.exec(css)?.[1]).toContain("pointer-events: none");
  });

  it("#8946 the tip names the kind, the enemy and the tier, and grows inward at the sides", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.mapTip(0, 0)).textContent).toBe("Fight · Cave Troll · Tier 1");
    // Columns 1, 3 and 5 of a six-column map.
    expect(screen.getByTestId(dungeonMapTestid.mapTip(1, 0))).toHaveAttribute("data-align", "start");
    expect(screen.getByTestId(dungeonMapTestid.mapTip(1, 2))).not.toHaveAttribute("data-align");
    expect(screen.getByTestId(dungeonMapTestid.mapTip(1, 4))).toHaveAttribute("data-align", "end");
  });

  it("#3587 the pulse lives behind the motion gate, transform-only, and tap targets clear 44 px", () => {
    const css = readSheet("src/dungeon/map/run.css");
    const gate = css.indexOf("@media (prefers-reduced-motion: no-preference)");
    expect(gate).toBeGreaterThan(-1);
    expect(css.slice(0, gate)).not.toContain("animation");
    const pulse = /@keyframes map-pulse\s*\{([\s\S]*?)\n {2}\}/.exec(css)?.[1] ?? "";
    expect(pulse).toMatch(/transform/);
    expect(pulse).not.toMatch(/width|height|color|opacity|margin|padding/);
    expect(css).toContain("min-width: var(--hit-min)");
    expect(css).toContain("min-height: var(--hit-min)");
    expect(MAP_BADGE).toBe(44);
    expect(MAP_WALKED_W).toBe(3);
  });

  // #3586, R3586000: the tier the run dealt each fight node, read and never worked out here.
  it("#3586 each fight node shows its tier and a tile none", () => {
    const { dungeon } = fakeDungeon(runWith({ phase: "map" }));
    render(<RunScreen dungeon={dungeon} />);

    expect(screen.getByTestId(dungeonMapTestid.mapTier(0, 0))).toHaveTextContent(/^Tier 1$/);
    expect(screen.getByTestId(dungeonMapTestid.mapTier(3, 0))).toHaveTextContent(/^Tier 5$/);
    expect(screen.getByTestId(dungeonMapTestid.mapTier(6, 0))).toHaveTextContent(/^Tier 15$/);
    expect(within(screen.getByTestId(dungeonMapTestid.mapNode(0, 0))).getByTestId(dungeonMapTestid.mapTier(0, 0))).toBeInTheDocument();
    expect(screen.queryByTestId(dungeonMapTestid.mapTier(1, 0))).not.toBeInTheDocument();
  });

  // R711000, #7059
  it("R711000 the HUD artifact level and the map tier read in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
      expect(screen.getByTestId(dungeonMapTestid.hudArtifact(0))).toHaveTextContent(`Level ${arabicDigits(2)}`);
      expect(screen.getByTestId(dungeonMapTestid.mapTier(0, 0))).toHaveTextContent(`Tier ${arabicDigits(1)}`);
      expect(screen.getByTestId(dungeonMapTestid.mapTier(6, 0))).toHaveTextContent(`Tier ${arabicDigits(15)}`);
    } finally {
      restore();
    }
  });
});

describe("B28 the relic comes before the packs, and the pack keeps its count", () => {
  type RewardPacks = Extract<RunPhase, { phase: "reward" }>["packs"];
  const DEFAULT_PACKS: RewardPacks = [
    { type: "boss" },
    { type: "random" },
    { type: "set", set: "Core" },
    { type: "cardType", cardType: "Unit" },
  ];
  const packs = (packList: RewardPacks): RunPhase => ({ phase: "reward", artifact: null, packs: packList });
  const dropped = (): RunPhase => ({ phase: "reward", artifact: "test-relic-might", packs: [] });
  /** Renders the reward after the node at `row`, `col` was beaten (#5749) and returns the first pack's button. */
  const firstPackAfter = (row: number, col: number): HTMLElement => {
    const { dungeon } = fakeDungeon(runWith(packs(DEFAULT_PACKS), { row, col }));
    render(<RunScreen dungeon={dungeon} />);
    return screen.getByTestId(dungeonMapTestid.pack(0));
  };

  it("B28 takes or leaves the relic before the four packs show", () => {
    const first = fakeDungeon(runWith(dropped()));
    render(<RunScreen dungeon={first.dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.rewardArtifact)).toHaveTextContent("Might Relic");
    expect(screen.queryByTestId(dungeonMapTestid.packs)).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.artifactTake));
    expect(first.act).toHaveBeenCalledWith({ type: "takeArtifact", take: true });
    expectHud();
    cleanup();

    const second = fakeDungeon(runWith(dropped()));
    render(<RunScreen dungeon={second.dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.artifactLeave));
    expect(second.act).toHaveBeenCalledWith({ type: "takeArtifact", take: false });
  });

  it("B28 the four packs are labelled by kind and open by index", () => {
    const { dungeon, act } = fakeDungeon(runWith(packs(DEFAULT_PACKS)));
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.pack(0))).toHaveTextContent("Enemy deck");
    expect(screen.getByTestId(dungeonMapTestid.pack(1))).toHaveTextContent("Random");
    expect(screen.getByTestId(dungeonMapTestid.pack(2))).toHaveTextContent("Set: Core");
    expect(screen.getByTestId(dungeonMapTestid.pack(3))).toHaveTextContent("Type: Unit");
    // #3588: each pack draws its kind's look, and the enemy's deck carries the beaten enemy's name.
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-enemy");
    expect(screen.getByTestId(dungeonMapTestid.packObject(1))).toHaveAttribute("data-pack", "dungeon-random");
    expect(screen.getByTestId(dungeonMapTestid.packObject(2))).toHaveAttribute("data-pack", "Core");
    expect(screen.getByTestId(dungeonMapTestid.packObject(3))).toHaveAttribute("data-pack", "dungeon-filter");
    expect(screen.getByTestId(dungeonMapTestid.pack(0))).toHaveTextContent("Cave Troll");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.pack(2)));
    expect(act).toHaveBeenCalledWith({ type: "openPack", index: 2 });
    expectHud();
    cleanup();

    const tagged = fakeDungeon(
      runWith(
        packs([
          { type: "tag", tag: "Pack tag" },
          { type: "rarity", rarity: "Rare" },
          { type: "boss" },
          { type: "random" },
        ]),
      ),
    );
    render(<RunScreen dungeon={tagged.dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.pack(0))).toHaveTextContent("Tag: Pack tag");
    expect(screen.getByTestId(dungeonMapTestid.pack(1))).toHaveTextContent("Rarity: Rare");
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-filter");
    expect(screen.getByTestId(dungeonMapTestid.packObject(1))).toHaveAttribute("data-pack", "dungeon-filter");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.pack(1)));
    expect(tagged.act).toHaveBeenCalledWith({ type: "openPack", index: 1 });
  });

  it("R711000 the four packs label their kind in Chinese for a Chinese reader", async () => {
    await setLocale("zh-CN");
    render(
      <RunScreen
        dungeon={
          fakeDungeon(
            runWith(
              packs([
                { type: "set", set: "Core" },
                { type: "cardType", cardType: "Unit" },
                { type: "tag", tag: "Human" },
                { type: "rarity", rarity: "Rare" },
              ]),
            ),
          ).dungeon
        }
      />,
    );
    expect(screen.getByTestId(dungeonMapTestid.pack(0))).toHaveTextContent("系列：核心");
    expect(screen.getByTestId(dungeonMapTestid.pack(1))).toHaveTextContent("类型：单位");
    expect(screen.getByTestId(dungeonMapTestid.pack(2))).toHaveTextContent("标签：人类");
    expect(screen.getByTestId(dungeonMapTestid.pack(3))).toHaveTextContent("稀有度：稀有");
  });

  it("#3588 on a boss node the enemy's deck wears the boss look with its name", () => {
    const { dungeon, act } = fakeDungeon(runWith(packs(DEFAULT_PACKS), { row: 3, col: 0 }));
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-boss");
    const first = within(screen.getByTestId(dungeonMapTestid.pack(0)));
    expect(first.getByText("Mini Boss")).toBeInTheDocument();
    expect(first.getByText("Boss")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.pack(0)));
    expect(act).toHaveBeenCalledWith({ type: "openPack", index: 0 });
  });

  it("#5749 after a fight node the first pack reads Enemy deck", () => {
    const first = firstPackAfter(0, 0);
    expect(within(first).getByText("Enemy deck")).toBeInTheDocument();
    expect(first).toHaveTextContent("Cave Troll");
    expect(within(first).queryByText("Boss")).not.toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("Boss deck");
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-enemy");
  });

  it("#5749 after an elite node the first pack reads Enemy deck", () => {
    const first = firstPackAfter(0, 1);
    expect(within(first).getByText("Enemy deck")).toBeInTheDocument();
    expect(first).toHaveTextContent("Elite Guard");
    expect(within(first).queryByText("Boss")).not.toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("Boss deck");
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-enemy");
  });

  it("#5749 after a ghost node the first pack reads Enemy deck", () => {
    const first = firstPackAfter(4, 1);
    expect(within(first).getByText("Enemy deck")).toBeInTheDocument();
    expect(first).toHaveTextContent("Ghost");
    expect(within(first).queryByText("Boss")).not.toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("Boss deck");
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-enemy");
  });

  it("#5749 after a mini-boss node the first pack still reads Boss deck with its Boss badge", () => {
    const first = firstPackAfter(3, 0);
    expect(within(first).getByText("Boss deck")).toBeInTheDocument();
    expect(within(first).getByText("Boss")).toBeInTheDocument();
    expect(first).toHaveTextContent("Mini Boss");
    expect(document.body).not.toHaveTextContent("Enemy deck");
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-boss");
  });

  it("#5749 after the final boss node the first pack still reads Boss deck with its Boss badge", () => {
    const first = firstPackAfter(6, 0);
    expect(within(first).getByText("Boss deck")).toBeInTheDocument();
    expect(within(first).getByText("Boss")).toBeInTheDocument();
    expect(first).toHaveTextContent("Final Boss");
    expect(document.body).not.toHaveTextContent("Enemy deck");
    expect(screen.getByTestId(dungeonMapTestid.packObject(0))).toHaveAttribute("data-pack", "dungeon-boss");
  });

  it("B28 the pack keeps exactly keep cards, and no Skip without the passive", () => {
    // #3588: reduced motion shows the cards at once, past the sealed pack.
    writeSettings({ reduceMotion: true });
    const { dungeon, act } = fakeDungeon(
      runWith({ phase: "pack", cards: ["core-001", "core-002", "core-003", "core-004"], keep: 2 }),
    );
    render(<RunScreen dungeon={dungeon} />);
    const keep = screen.getByTestId(dungeonMapTestid.packKeep);
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("0 of 2 kept");
    expect(keep).toBeDisabled();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packCard("core-001")));
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("1 of 2 kept");
    expect(keep).toBeDisabled();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packCard("core-003")));
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("2 of 2 kept");
    expect(keep).toBeEnabled();
    // Past keep, a third card does not join the keep.
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packCard("core-002")));
    expect(screen.getByTestId(dungeonMapTestid.packCard("core-002"))).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("2 of 2 kept");
    fireEvent.click(keep);
    expect(act).toHaveBeenCalledWith({ type: "keep", cards: ["core-001", "core-003"] });
    expect(screen.queryByTestId(dungeonMapTestid.packSkip)).not.toBeInTheDocument();
  });

  // A deck with one free slot gets `keep: 1`.
  it("the pack's title says Keep 1 card for one, Keep 3 cards for three, in both languages", async () => {
    writeSettings({ reduceMotion: true });
    const cards = ["core-001", "core-002", "core-003", "core-004"];
    const title = (): string | null => screen.getByTestId(dungeonMapTestid.packScreen).querySelector("h2")?.textContent ?? null;

    const one = render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "pack", cards, keep: 1 })).dungeon} />);
    expect(title()).toBe("Keep 1 card");
    await setLocale("zh-CN");
    one.rerender(<RunScreen dungeon={fakeDungeon(runWith({ phase: "pack", cards, keep: 1 })).dungeon} />);
    expect(title()).toBe("保留 1 张牌");
    one.unmount();
    await setLocale("en");

    const three = render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "pack", cards, keep: 3 })).dungeon} />);
    expect(title()).toBe("Keep 3 cards");
    three.unmount();
  });

  it("R711000 the pack's title and kept count print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      writeSettings({ reduceMotion: true });
      const cards = ["core-001", "core-002", "core-003", "core-004"];
      render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "pack", cards, keep: 2 })).dungeon} />);
      expect(screen.getByTestId(dungeonMapTestid.packScreen).querySelector("h2")?.textContent).toBe(
        `Keep ${arabicDigits(2)} cards`,
      );
      expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent(
        `${arabicDigits(0)} of ${arabicDigits(2)} kept`,
      );
    } finally {
      restore();
    }
  });

  it("B28 with a Skip passive the pack may be kept empty", () => {
    // #3588: reduced motion shows the cards at once, past the sealed pack.
    writeSettings({ reduceMotion: true });
    const { dungeon, act } = fakeDungeon(
      runWith(
        { phase: "pack", cards: ["core-001", "core-002", "core-003", "core-004"], keep: 2 },
        { artifacts: [{ id: "test-relic-skip", level: 1 }] },
      ),
    );
    render(<RunScreen dungeon={dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packSkip));
    expect(act).toHaveBeenCalledWith({ type: "keep", cards: [] });
  });

  it("#3588 the sealed pack tears open before its keep", () => {
    vi.useFakeTimers();
    const { dungeon } = fakeDungeon(
      runWith({ phase: "pack", cards: ["core-001", "core-002", "core-003", "core-004"], keep: 2 }),
    );
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.packTear)).toHaveTextContent("Tap to open");
    // No choice was made in this session (a refresh lands straight here): the neutral look.
    expect(screen.getByTestId(dungeonMapTestid.packTearObject)).toHaveAttribute("data-pack", "dungeon-filter");
    expect(screen.queryByTestId(dungeonMapTestid.packCard("core-001"))).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packTear));
    // Tearing: the pack is open neither sealed nor showing its cards yet.
    expect(screen.getByTestId(dungeonMapTestid.packTear)).toBeInTheDocument();
    expect(screen.queryByTestId(dungeonMapTestid.packCard("core-001"))).not.toBeInTheDocument();
    flush(() => {
      vi.advanceTimersByTime(PACK_TEAR_MS);
    });
    expect(screen.queryByTestId(dungeonMapTestid.packTear)).not.toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.packCard("core-001"))).toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("0 of 2 kept");
  });

  it("#3588 the tear wears the chosen pack's look, then keeps exactly keep cards", () => {
    vi.useFakeTimers();
    const reward = fakeDungeon(runWith(packs(DEFAULT_PACKS), { row: 3, col: 0 }));
    const { rerender } = render(<RunScreen dungeon={reward.dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.pack(0)));
    expect(reward.act).toHaveBeenCalledWith({ type: "openPack", index: 0 });

    // The run answers with its pack phase: the sealed tear wears the boss pack's look and name.
    const opened = fakeDungeon(
      runWith({ phase: "pack", cards: ["core-001", "core-002", "core-003", "core-004"], keep: 2 }, { row: 3, col: 0 }),
    );
    rerender(<RunScreen dungeon={opened.dungeon} />);
    const tear = screen.getByTestId(dungeonMapTestid.packTear);
    expect(screen.getByTestId(dungeonMapTestid.packTearObject)).toHaveAttribute("data-pack", "dungeon-boss");
    expect(tear).toHaveTextContent("Mini Boss");
    expect(within(tear).getByText("Boss")).toBeInTheDocument();
    expect(screen.queryByTestId(dungeonMapTestid.packCard("core-001"))).not.toBeInTheDocument();

    // Tearing reveals the cards.
    fireEvent.click(tear);
    flush(() => {
      vi.advanceTimersByTime(PACK_TEAR_MS);
    });
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("0 of 2 kept");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packCard("core-001")));
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packCard("core-003")));
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("2 of 2 kept");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packKeep));
    expect(opened.act).toHaveBeenCalledWith({ type: "keep", cards: ["core-001", "core-003"] });
  });

  it("#3588 reduced motion and fx intensity off show the cards at once", () => {
    const pack = (): RunPhase => ({ phase: "pack", cards: ["core-001", "core-002"], keep: 1 });
    writeSettings({ reduceMotion: true });
    render(<RunScreen dungeon={fakeDungeon(runWith(pack())).dungeon} />);
    expect(screen.queryByTestId(dungeonMapTestid.packTear)).not.toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.packCard("core-001"))).toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("0 of 1 kept");
    cleanup();

    __resetSettingsForTests();
    setFxSettings({ intensity: "off" });
    render(<RunScreen dungeon={fakeDungeon(runWith(pack())).dungeon} />);
    expect(screen.queryByTestId(dungeonMapTestid.packTear)).not.toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.packCard("core-002"))).toBeInTheDocument();
  });

  it("R10190000 the tap plays its pack's burst past the pack's edges", () => {
    vi.useFakeTimers();
    const reward = fakeDungeon(
      runWith({ phase: "reward", artifact: null, packs: [{ type: "boss" }] }, { row: 3, col: 0 }),
    );
    const { rerender } = render(<RunScreen dungeon={reward.dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.pack(0)));
    expect(reward.act).toHaveBeenCalledWith({ type: "openPack", index: 0 });

    const opened = fakeDungeon(
      runWith({ phase: "pack", cards: ["core-001", "core-002", "core-003", "core-004"], keep: 2 }, { row: 3, col: 0 }),
    );
    rerender(<RunScreen dungeon={opened.dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.packTearObject)).toHaveAttribute("data-pack", "dungeon-boss");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.packTear));

    const bursts = playSpy.mock.calls
      .flatMap((call: unknown[]) => call[0] as FxCue[])
      .filter((cue) => cue.kind === "burst");
    expect(bursts).toHaveLength(PACK_BURST_BY_PACK["dungeon-boss"]!.throws.length);
    for (const cue of bursts) {
      expect(cue.kind).toBe("burst");
      if (cue.kind !== "burst") continue;
      expect(cue.at).toEqual({ kind: "testid", testid: packWrapTestid(dungeonMapTestid.packTearObject) });
      expect(cue.spread, "thrown past the pack's edges").toBe("ring");
    }
    expect(screen.getByTestId(packWrapTestid(dungeonMapTestid.packTearObject))).toBeInTheDocument();
    const canvas = document.querySelector(".dungeon-run-pack-fx canvas");
    expect(canvas).not.toBeNull();
    flush(() => {
      vi.advanceTimersByTime(PACK_TEAR_MS);
    });
    expect(screen.queryByTestId(dungeonMapTestid.packTear)).not.toBeInTheDocument();
    expect(document.querySelector(".dungeon-run-pack-fx canvas"), "the burst flies on over the cards").toBe(canvas);
  });

  // What it looks like is measured in a browser: e2e/cypress/component/dungeon-tiles.cy.tsx.
  it("R10190000 the tearing pack leaves the body's scroll box for the middle of the window", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "pack", cards: ["core-001", "core-002"], keep: 1 })).dungeon} />);
    const tear = screen.getByTestId(dungeonMapTestid.packTear);
    expect(tear, "sealed, it lies in the page").not.toHaveAttribute("data-tearing");
    const box = (left: number, top: number, width: number, height: number) => () => new DOMRect(left, top, width, height);
    tear.getBoundingClientRect = box(80, 90, 240, 300);
    screen.getByTestId(dungeonMapTestid.packTearObject).getBoundingClientRect = box(100, 100, 200, 280);
    screen.getByTestId(dungeonMapTestid.packScreen).getBoundingClientRect = box(80, 60, 1100, 340);
    fireEvent.click(tear);
    expect(tear).toHaveAttribute("data-tearing", "true");
    expect(tear).toHaveStyle({ left: "80px", top: "90px", width: "240px" });
    expect(tear.style.getPropertyValue("--fly-x")).toBe(`${String(window.innerWidth / 2 - 200)}px`);
    expect(tear.style.getPropertyValue("--fly-y")).toBe(`${String(window.innerHeight / 2 - 240)}px`);
    expect(screen.getByTestId(dungeonMapTestid.packScreen), "its room stays").toHaveStyle({ minWidth: "1100px", minHeight: "340px" });
    fireEvent.click(tear);
    expect(playSpy, "a second tap bursts nothing more").toHaveBeenCalledTimes(1);
    expect(readSheet("src/dungeon/map/run.css")).toMatch(/\.dungeon-run-pack-tear\[data-tearing="true"\] \{\s*position: fixed;/);
  });

  it("R10190000 turning effects back on over an open pack keeps the cards on screen", () => {
    writeSettings({ reduceMotion: true });
    render(
      <RunScreen dungeon={fakeDungeon(runWith({ phase: "pack", cards: ["core-001", "core-002"], keep: 1 })).dungeon} />,
    );
    const shown = (): HTMLElement => screen.getByTestId(dungeonMapTestid.packCard("core-002"));
    expect(shown()).toBeInTheDocument();
    flush(() => {
      writeSettings({ reduceMotion: false });
    });
    expect(shown(), "motion turned back on").toBeInTheDocument();
    flush(() => {
      setFxSettings({ intensity: "off" });
    });
    flush(() => {
      setFxSettings({ intensity: "normal" });
    });
    expect(shown(), "effects off and on again").toBeInTheDocument();
  });

  it("R10190000 the instant path plays no burst", () => {
    const pack = (): RunPhase => ({ phase: "pack", cards: ["core-001", "core-002"], keep: 1 });
    writeSettings({ reduceMotion: true });
    render(<RunScreen dungeon={fakeDungeon(runWith(pack())).dungeon} />);
    expect(screen.queryByTestId(dungeonMapTestid.packTear), "no tear under reduced motion").not.toBeInTheDocument();
    expect(
      playSpy.mock.calls.flatMap((call: unknown[]) => call[0] as FxCue[]).filter((cue) => cue.kind === "burst"),
      "the instant path bursts nothing",
    ).toEqual([]);
    cleanup();

    __resetSettingsForTests();
    setFxSettings({ intensity: "off" });
    render(<RunScreen dungeon={fakeDungeon(runWith(pack())).dungeon} />);
    expect(screen.queryByTestId(dungeonMapTestid.packTear), "no tear with effects off").not.toBeInTheDocument();
    expect(
      playSpy.mock.calls.flatMap((call: unknown[]) => call[0] as FxCue[]).filter((cue) => cue.kind === "burst"),
      "the instant path bursts nothing",
    ).toEqual([]);
  });
});

describe("B29 extraction is a card or a relic, and the boss's own is refused", () => {
  it("B29 extracts a card of the deck by index, or nothing", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "extractCard" }));
    render(<RunScreen dungeon={dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.extractCardChoice(1)));
    expect(act).toHaveBeenCalledWith({ type: "extract", index: 1 });
    fireEvent.click(screen.getByTestId(dungeonMapTestid.extractNone));
    expect(act).toHaveBeenCalledWith({ type: "extract", index: null });
    expectHud();
  });

  it("B29 the final boss's own relic is sent and its refusal is shown", () => {
    const refusal = "Boss Crown is a boss's own and cannot be extracted";
    const { dungeon, act } = fakeDungeon(
      runWith(
        { phase: "extractArtifact" },
        { artifacts: [{ id: "test-boss-crown", level: 1 }, { id: "test-relic-might", level: 2 }] },
      ),
      refusal,
    );
    render(<RunScreen dungeon={dungeon} />);
    const own = screen.getByTestId(dungeonMapTestid.extractArtifactChoice(0));
    expect(own).toHaveTextContent("Boss Crown");
    expect(own).toBeEnabled();
    fireEvent.click(own);
    expect(act).toHaveBeenCalledWith({ type: "extract", index: 0 });
    expect(screen.getByTestId(dungeonMapTestid.refusal)).toHaveTextContent(refusal);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.extractArtifactChoice(1)));
    expect(act).toHaveBeenCalledWith({ type: "extract", index: 1 });
  });

  it("R711000 a language switch re-words a refused run action", async () => {
    // "The run is over." has a zh-CN entry; the fake words it when drawn, as the store does.
    const { dungeon, act } = fakeDungeon(
      runWith(
        {
          phase: "shop",
          stock: [{ good: { type: "card", id: "core-004" }, price: 50, sold: false }],
        },
        { coins: 900, tickets: 90 },
      ),
      "The run is over.",
    );
    render(<RunScreen dungeon={dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopBuy(0)));
    expect(act).toHaveBeenCalledWith({ type: "buy", index: 0 });
    expect(screen.getByTestId(dungeonMapTestid.refusal)).toHaveTextContent("The run is over.");

    await flush(async () => {
      await setLocale("zh-CN");
    });
    expect(screen.getByTestId(dungeonMapTestid.refusal)).toHaveTextContent("这场探险已经结束");

    await flush(async () => {
      await setLocale("en");
    });
    expect(screen.getByTestId(dungeonMapTestid.refusal)).toHaveTextContent("The run is over.");
  });
});

describe("B30 the tiles send their actions under the always-on HUD", () => {
  // #9338: the shop and the campfire draw the deck once, so a test picks what a tap on it does.
  type DeckAction = Parameters<typeof dungeonMapTestid.shopAction>[0];
  const DECK_ACTIONS: readonly DeckAction[] = ["remove", "radiant", "buff"];
  const pickShop = (action: DeckAction): void => {
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopAction(action)));
  };
  const pickCampfire = (action: DeckAction): void => {
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireAction(action)));
  };

  it("B30 the shop buys, upgrades and leaves, naming prices and the refusal", () => {
    // A purse that pays for every service: a service the run cannot pay is disabled (below).
    const { dungeon, act } = fakeDungeon(
      runWith(
        {
          phase: "shop",
          stock: [
            { good: { type: "card", id: "core-004" }, price: 50, sold: false },
            { good: { type: "artifact", id: "test-relic-skip" }, price: 120, sold: true },
          ],
        },
        { coins: 900, tickets: 90 },
      ),
      "11 Coins needed, 5 held",
    );
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.shopStock(0))).toHaveTextContent("50 Coins");
    expect(screen.getByTestId(dungeonMapTestid.shopStock(1))).toHaveTextContent("120 Coins");
    expect(screen.getByTestId(dungeonMapTestid.shopStock(1))).toHaveTextContent("Sold");
    expect(screen.queryByTestId(dungeonMapTestid.shopBuy(1))).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopBuy(0)));
    expect(act).toHaveBeenCalledWith({ type: "buy", index: 0 });
    expect(screen.getByTestId(dungeonMapTestid.refusal)).toHaveTextContent("11 Coins needed, 5 held");
    pickShop("remove");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopRemove(1)));
    expect(act).toHaveBeenCalledWith({ type: "removeCard", index: 1 });
    pickShop("radiant");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopRadiant(0)));
    expect(act).toHaveBeenCalledWith({ type: "makeRadiant", index: 0 });
    pickShop("buff");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopBuff(2)));
    expect(act).toHaveBeenCalledWith({ type: "buff", index: 2 });
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopLevel(0)));
    expect(act).toHaveBeenCalledWith({ type: "levelArtifact", index: 0 });
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopLeave));
    expect(act).toHaveBeenCalledWith({ type: "leave" });
    expectHud("900", "90");
  });

  /** A shop of one card for 50 Coins, the purse as given and `artifacts` held. */
  function shopRun(extra: Partial<RunState> = {}): RunState {
    return runWith(
      { phase: "shop", stock: [{ good: { type: "card", id: "core-004" }, price: 50, sold: false }] },
      extra,
    );
  }

  it("B30 the shop's services name their price, relic discount included", () => {
    const rich = { coins: 900, tickets: 90 };
    const plain = shopRun(rich);
    const haggled = shopRun({
      ...rich,
      artifacts: [
        { id: "test-relic-might", level: 2 },
        { id: "test-relic-haggle", level: 1 },
      ],
    });
    const plainPrices = runShopPrices(plain, CONTENT);
    const haggledPrices = runShopPrices(haggled, CONTENT);
    expect(haggledPrices.removeCoins).toBeLessThan(plainPrices.removeCoins);
    expect(haggledPrices.stockCoins[0]).toBeLessThan(50);
    expect(plainPrices.stockCoins).toEqual([50]);

    for (const [run, prices] of [
      [plain, plainPrices],
      [haggled, haggledPrices],
    ] as const) {
      render(<RunScreen dungeon={fakeDungeon(run).dungeon} />);
      const heading = (name: string): HTMLElement => screen.getByRole("heading", { name });
      pickShop("remove");
      expect(heading(`Remove a card for ${String(prices.removeCoins)} Coins`)).toBeInTheDocument();
      pickShop("radiant");
      expect(heading(`Make a card Radiant for ${String(prices.radiantTickets)} Tickets`)).toBeInTheDocument();
      pickShop("buff");
      expect(heading(`Buff a card for ${String(prices.buffTickets)} Tickets`)).toBeInTheDocument();
      expect(screen.getByTestId(dungeonMapTestid.shopLevel(0))).toHaveTextContent(
        `Level up for ${String(prices.levelTickets[0])} Tickets`,
      );
      // The stock shows what Buy spends, not the item's price before the discount.
      expect(screen.getByTestId(dungeonMapTestid.shopStock(0))).toHaveTextContent(
        `${String(prices.stockCoins[0])} Coins`,
      );
      cleanup();
    }
  });

  it("B30 a service the run cannot pay is disabled", () => {
    const services = [
      ["remove", dungeonMapTestid.shopRemove(0)],
      ["radiant", dungeonMapTestid.shopRadiant(0)],
      ["buff", dungeonMapTestid.shopBuff(0)],
    ] as const;
    const level = dungeonMapTestid.shopLevel(0);
    // Nothing in the purse: every service is out of reach, but Buy stays, and the run says why.
    const { dungeon } = fakeDungeon(shopRun({ coins: 0, tickets: 0 }));
    render(<RunScreen dungeon={dungeon} />);
    for (const [action, id] of services) {
      pickShop(action);
      expect(screen.getByTestId(id)).toBeDisabled();
    }
    expect(screen.getByTestId(level)).toBeDisabled();
    expect(screen.getByTestId(dungeonMapTestid.shopBuy(0))).toBeEnabled();
    cleanup();

    render(<RunScreen dungeon={fakeDungeon(shopRun({ coins: 900, tickets: 90 })).dungeon} />);
    for (const [action, id] of services) {
      pickShop(action);
      expect(screen.getByTestId(id)).toBeEnabled();
    }
    expect(screen.getByTestId(level)).toBeEnabled();
  });

  it("R9069000 both Buff lists disable a card no Buff can change, by the face held", () => {
    // Core-001 is Immutable on its base face alone, core-002 on its Radiant one, and both stand on each.
    const content: RunContent = {
      ...CONTENT,
      pool: CONTENT.pool.map((card) => ({
        ...card,
        immutable: card.id === "core-001",
        immutableRadiant: card.id === "core-002",
      })),
    };
    const deck: RunState["deck"] = [
      { id: "core-001", radiant: false, buffs: 0 },
      { id: "core-001", radiant: true, buffs: 0 },
      { id: "core-002", radiant: false, buffs: 1 },
      { id: "core-002", radiant: true, buffs: 1 },
      { id: "core-003", radiant: false, buffs: 0 },
      { id: "not-in-the-pool", radiant: false, buffs: 0 },
    ];
    const refused = [0, 3];
    const { shopBuff, shopRadiant, shopRemove, campfireBuff, campfireRadiant, campfireRemoveCard } = dungeonMapTestid;
    for (const [run, pick, buff, others] of [
      [shopRun({ coins: 900, tickets: 90, deck }), pickShop, shopBuff, [["radiant", shopRadiant], ["remove", shopRemove]]],
      [
        runWith({ phase: "campfire" }, { deck }),
        pickCampfire,
        campfireBuff,
        [["radiant", campfireRadiant], ["remove", campfireRemoveCard]],
      ],
    ] as const) {
      const { dungeon, act } = fakeDungeon(run);
      render(<RunScreen dungeon={{ ...dungeon, content }} />);
      for (const [action, other] of others) {
        pick(action);
        deck.forEach((card, index) => {
          // #9310: the Radiant list closes on a card that is Radiant already, and on no other.
          if (action === "radiant" && card.radiant) expect(screen.getByTestId(other(index))).toBeDisabled();
          else expect(screen.getByTestId(other(index))).toBeEnabled();
        });
      }
      pick("buff");
      deck.forEach((_card, index) => {
        const button = screen.getByTestId(buff(index));
        if (refused.includes(index)) expect(button).toBeDisabled();
        else expect(button).toBeEnabled();
      });
      fireEvent.click(screen.getByTestId(buff(0)));
      expect(act).not.toHaveBeenCalled();
      fireEvent.click(screen.getByTestId(buff(1)));
      expect(act).toHaveBeenCalledWith({ type: "buff", index: 1 });
      cleanup();
    }
  });

  it("#9310 both Make a card Radiant lists disable a card that is Radiant already", () => {
    // DECK's second card is Radiant, the other two are not; the purse pays for every service.
    for (const [run, pick, radiant] of [
      [shopRun({ coins: 900, tickets: 90 }), pickShop, dungeonMapTestid.shopRadiant],
      [runWith({ phase: "campfire" }), pickCampfire, dungeonMapTestid.campfireRadiant],
    ] as const) {
      const { dungeon, act } = fakeDungeon(run);
      render(<RunScreen dungeon={dungeon} />);
      pick("radiant");
      expect(screen.getByTestId(radiant(1))).toBeDisabled();
      fireEvent.click(screen.getByTestId(radiant(1)));
      expect(act).not.toHaveBeenCalled();
      expect(screen.getByTestId(radiant(0))).toBeEnabled();
      fireEvent.click(screen.getByTestId(radiant(2)));
      expect(act).toHaveBeenCalledWith({ type: "makeRadiant", index: 2 });
      cleanup();
    }
  });

  /** A deck of 28, six opened packs past the starter's 10, its four ids repeating. */
  const LONG_DECK: RunState["deck"] = Array.from({ length: 28 }, (_, place) => ({
    id: `core-00${String((place % 4) + 1)}`,
    radiant: false,
    buffs: 0,
  }));

  it("#9338 the shop and the campfire draw each deck card once, whichever action is picked", () => {
    for (const [run, pick] of [
      [shopRun({ coins: 900, tickets: 90, deck: LONG_DECK }), pickShop],
      [runWith({ phase: "campfire" }, { deck: LONG_DECK }), pickCampfire],
    ] as const) {
      const { container } = render(<RunScreen dungeon={fakeDungeon(run).dungeon} />);
      for (const action of DECK_ACTIONS) {
        pick(action);
        // Counted in the deck's list alone: the shop's stock holds card faces too.
        const lists = container.querySelectorAll(".dungeon-run-cards");
        expect(lists).toHaveLength(1);
        const faces = Array.from(lists[0]?.querySelectorAll(":scope > li > .dungeon-run-card__inspect > [data-card]") ?? []);
        expect(faces.map((face) => face.getAttribute("data-card"))).toEqual(LONG_DECK.map((card) => card.id));
        // And no other action's cards are in the page.
        expect(screen.getAllByTestId(/^dungeon-run-(shop|campfire)-(remove|remove-card|radiant|buff)-\d+$/)).toHaveLength(
          LONG_DECK.length,
        );
      }
      cleanup();
    }
  });

  it("#9338 the shop shows all three prices whichever action is picked, relic discount included", () => {
    const rich = { coins: 900, tickets: 90 };
    const haggled = shopRun({ ...rich, artifacts: [{ id: "test-relic-haggle", level: 1 }] });
    const prices = runShopPrices(haggled, CONTENT);
    expect(prices.removeCoins).toBeLessThan(runShopPrices(shopRun({ ...rich, artifacts: [] }), CONTENT).removeCoins);
    render(<RunScreen dungeon={fakeDungeon(haggled).dungeon} />);
    for (const action of DECK_ACTIONS) {
      pickShop(action);
      for (const [segment, name] of [
        ["remove", `Remove ${String(prices.removeCoins)} Coins`],
        ["radiant", `Radiant ${String(prices.radiantTickets)} Tickets`],
        ["buff", `Buff ${String(prices.buffTickets)} Tickets`],
      ] as const) {
        const button = screen.getByTestId(dungeonMapTestid.shopAction(segment));
        expect(button).toHaveAccessibleName(name);
        expect(button).toHaveAttribute("aria-pressed", String(segment === action));
      }
    }
  });

  it("#9338 changing the campfire's action clears a half-made removal, and tapping Remove again keeps it", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "campfire" }));
    render(<RunScreen dungeon={dungeon} />);
    const card = (): HTMLElement => screen.getByTestId(dungeonMapTestid.campfireRemoveCard(0));
    // Remove is picked on entry, so a first tap marks a card and spends nothing.
    expect(screen.getByTestId(dungeonMapTestid.campfireAction("remove"))).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(card());
    expect(card()).toHaveAttribute("aria-pressed", "true");
    pickCampfire("remove");
    expect(card()).toHaveAttribute("aria-pressed", "true");

    for (const action of ["radiant", "buff"] as const) {
      pickCampfire(action);
      expect(screen.queryByTestId(dungeonMapTestid.campfireRemove)).not.toBeInTheDocument();
      pickCampfire("remove");
      expect(card()).toHaveAttribute("aria-pressed", "false");
      fireEvent.click(card());
    }
    expect(act).not.toHaveBeenCalled();
  });

  it("#9338 the shop keeps the picked action after it acts", () => {
    const run = shopRun({ coins: 900, tickets: 90 });
    const { dungeon, act } = fakeDungeon(run);
    const view = render(<RunScreen dungeon={dungeon} />);
    pickShop("buff");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopBuff(0)));
    expect(act).toHaveBeenCalledWith({ type: "buff", index: 0 });
    // The run's answer: less in the purse and a changed deck, on the same tile.
    const deck = run.deck.map((card, index) => (index === 0 ? { ...card, buffs: card.buffs + 1 } : card));
    view.rerender(<RunScreen dungeon={{ ...dungeon, run: { ...run, tickets: 80, deck } }} />);
    expect(screen.getByTestId(dungeonMapTestid.shopAction("buff"))).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopBuff(0)));
    expect(act).toHaveBeenCalledTimes(2);
  });

  it("#9338 a run with no relic sees no relic section", () => {
    const relics = (): HTMLElement | null => screen.queryByRole("heading", { name: "Level a relic for Tickets" });
    render(<RunScreen dungeon={fakeDungeon(shopRun({ artifacts: [] })).dungeon} />);
    expect(relics()).not.toBeInTheDocument();
    cleanup();

    render(<RunScreen dungeon={fakeDungeon(shopRun()).dungeon} />);
    expect(relics()).toBeInTheDocument();
  });

  it("B30 a relic at its top level shows no price and no Level up button", () => {
    const run = shopRun({ coins: 900, tickets: 90, artifacts: [{ id: "test-relic-might", level: 99 }] });
    expect(runShopPrices(run, CONTENT).levelTickets).toEqual([null]);
    render(<RunScreen dungeon={fakeDungeon(run).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.shopLevelMax(0))).toHaveTextContent("Highest level");
    expect(screen.queryByTestId(dungeonMapTestid.shopLevel(0))).not.toBeInTheDocument();
  });

  it("R9179000 a relic at the keep limit shows Highest level and no Level up button", () => {
    const content: RunContent = {
      ...CONTENT,
      passives: [
        ...CONTENT.passives,
        {
          id: "temp-greedy",
          name: "Temp Greedy",
          kind: "economic",
          text: "Keep 1 more card from each pack for each level, up to 5.",
          tier: "gold",
          effect: { type: "keepMore", n: 1 },
          starter: true,
          unobtainable: false,
          god: null,
        },
      ],
    };
    const shopAt = (level: number): void => {
      const run = shopRun({ coins: 900, tickets: 90, artifacts: [{ id: "temp-greedy", level }] });
      const { dungeon } = fakeDungeon(run);
      render(<RunScreen dungeon={{ ...dungeon, content }} />);
    };

    shopAt(1);
    expect(screen.getByTestId(dungeonMapTestid.shopLevel(0))).toBeEnabled();
    cleanup();

    shopAt(2);
    expect(screen.getByTestId(dungeonMapTestid.shopLevelMax(0))).toHaveTextContent("Highest level");
    expect(screen.queryByTestId(dungeonMapTestid.shopLevel(0))).not.toBeInTheDocument();
  });

  it("R711000 the campfire's counts print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const { campfireMaxHp, campfireRemove } = runConstants();
      const { dungeon } = fakeDungeon(runWith({ phase: "campfire" }));
      render(<RunScreen dungeon={dungeon} />);
      expect(screen.getByTestId(dungeonMapTestid.campfireMaxHp)).toHaveTextContent(
        `Gain ${arabicDigits(campfireMaxHp)} max Health`,
      );
      expect(screen.getByRole("heading", { name: `Remove ${arabicDigits(campfireRemove)} cards` })).toBeInTheDocument();
      expect(screen.getAllByText(`Buffs: ${arabicDigits(2)}`).length).toBeGreaterThan(0);
    } finally {
      restore();
    }
  });

  it("B30 the campfire offers max HP, Radiants, buffs and removes the toggled cards", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "campfire" }));
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.campfireMaxHp)).toHaveTextContent("Gain 5 max Health");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireMaxHp));
    expect(act).toHaveBeenCalledWith({ type: "gainMaxHp" });
    pickCampfire("radiant");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireRadiant(2)));
    expect(act).toHaveBeenCalledWith({ type: "makeRadiant", index: 2 });
    pickCampfire("buff");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireBuff(0)));
    expect(act).toHaveBeenCalledWith({ type: "buff", index: 0 });
    pickCampfire("remove");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireRemoveCard(0)));
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireRemoveCard(2)));
    fireEvent.click(screen.getByTestId(dungeonMapTestid.campfireRemove));
    expect(act).toHaveBeenCalledWith({ type: "removeCards", indices: [0, 2] });
    expectHud();
  });

  it("R2972000 B30 the campfire waits for exactly campfireRemove cards", () => {
    const { campfireRemove } = runConstants();
    // One card more than a campfire removes, so the pick has somewhere to overflow to.
    const ids = ["core-001", "core-002", "core-003", "core-004"];
    const deck = Array.from({ length: campfireRemove + 1 }, (_, place) => ({
      id: ids[place % ids.length] ?? "core-001",
      radiant: false,
      buffs: 0,
    }));
    const { dungeon, act } = fakeDungeon(runWith({ phase: "campfire" }, { deck }));
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByRole("heading", { name: `Remove ${String(campfireRemove)} cards` })).toBeInTheDocument();

    const remove = screen.getByTestId(dungeonMapTestid.campfireRemove);
    const card = (place: number): HTMLElement => screen.getByTestId(dungeonMapTestid.campfireRemoveCard(place));
    expect(remove).toBeDisabled();
    for (let place = 0; place < campfireRemove; place += 1) {
      expect(remove).toBeDisabled();
      fireEvent.click(card(place));
    }
    expect(remove).toBeEnabled();

    // A further pick is ignored: that card is out of reach and stays unpicked.
    const extra = card(campfireRemove);
    expect(extra).toBeDisabled();
    fireEvent.click(extra);
    expect(extra).toHaveAttribute("aria-pressed", "false");
    expect(remove).toBeEnabled();

    // Putting one back disables the button again, and the card put back is the one to pick.
    fireEvent.click(card(0));
    expect(remove).toBeDisabled();
    expect(extra).toBeEnabled();
    fireEvent.click(card(0));
    expect(remove).toBeEnabled();

    // The run reads the indices as a set: they go in the order they were picked, card 0 last now.
    fireEvent.click(remove);
    expect(act).toHaveBeenCalledTimes(1);
    const sent = act.mock.calls[0]?.[0];
    expect(sent).toEqual({ type: "removeCards", indices: expect.any(Array) });
    expect(sent?.type === "removeCards" ? [...sent.indices].sort((a, b) => a - b) : null).toEqual(
      Array.from({ length: campfireRemove }, (_, place) => place),
    );
  });

  it("B30 the event shows its text and sends the chosen option", () => {
    const { dungeon, act } = fakeDungeon(runWith({ phase: "event", id: "test-event" }));
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.event)).toHaveTextContent("A stranger offers a deal.");
    expect(screen.getByTestId(dungeonMapTestid.eventOption(0))).toHaveTextContent("Lose 5 max Health for 5 Coins");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.eventOption(0)));
    expect(act).toHaveBeenCalledWith({ type: "choose", index: 0 });
    expectHud();
  });

  it("B30 the shrine sends the blessing taken or left", () => {
    const { dungeon, act } = fakeDungeon(
      runWith({ phase: "shrine", offers: ["test-blessing-dawn", "test-relic-might"] }),
    );
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.shrineOffer(0))).toHaveTextContent("Blessing of Dawn");
    expect(screen.getByTestId(dungeonMapTestid.shrineOffer(1))).toHaveTextContent("Might Relic");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shrineOffer(0)));
    expect(act).toHaveBeenCalledWith({ type: "bless", index: 0 });
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shrineLeave));
    expect(act).toHaveBeenCalledWith({ type: "bless", index: null });
    expectHud();
  });
});

describe("B31 the run-over screen settles the run", () => {
  it("B31 shows score, Embers, extracts and every run statistic at run over", () => {
    const values: Record<string, number> = {};
    STAT_KEYS.forEach((key, index) => {
      values[key] = index + 1;
    });
    const { dungeon, abandon } = fakeDungeon(
      runWith(
        { phase: "won" },
        {
          extractedCards: ["core-001"],
          extractedArtifacts: ["test-relic-might"],
          stats: statsWith(values as Partial<RunStats>),
        },
      ),
    );
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.endScore)).toHaveTextContent("130");
    expect(screen.getByTestId(dungeonMapTestid.endEmbers)).toHaveTextContent("13");
    expect(screen.getByTestId(dungeonMapTestid.extractedCards)).toHaveTextContent("Big D-fender");
    expect(screen.getByTestId(dungeonMapTestid.extractedArtifacts)).toHaveTextContent("Might Relic");
    expect(STAT_KEYS).toHaveLength(27);
    STAT_KEYS.forEach((key, index) => {
      const row = screen.getByTestId(dungeonMapTestid.stat(key));
      expect(row).toHaveTextContent(RUN_STAT_LABELS[key]);
      expect(row).toHaveTextContent(String(index + 1));
    });
    expect(screen.getByTestId(dungeonMapTestid.stat("artifactsTaken"))).toHaveTextContent("Relics taken");
    fireEvent.click(screen.getByTestId(dungeonMapTestid.newRun));
    expect(abandon).toHaveBeenCalledTimes(1);
    const link = screen.getByTestId(dungeonMapTestid.statsLink);
    expect(link).toHaveAttribute("href", "/dungeon/stats");
    expectHud();
  });

  it("B31 the run-over score, turns, Embers and stats group digits as the stats page does", () => {
    plan.score = 12345;
    plan.embers = 2345;
    render(
      <RunScreen
        dungeon={
          fakeDungeon(runWith({ phase: "won" }, { stats: statsWith({ turns: 1234, damageDealt: 12345 }) })).dungeon
        }
      />,
    );
    expect(screen.getByTestId(dungeonMapTestid.endScore)).toHaveTextContent(formatNumber(12345));
    expect(screen.getByTestId(dungeonMapTestid.endTurns)).toHaveTextContent(formatNumber(1234));
    expect(screen.getByTestId(dungeonMapTestid.endEmbers)).toHaveTextContent(formatNumber(2345));
    expect(screen.getByTestId(dungeonMapTestid.stat("damageDealt"))).toHaveTextContent(formatNumber(12345));
  });

  it("B31 the run map groups the score as the run-over screen does", async () => {
    plan.score = 1234;
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    // The HUD reads the run-over screen's sentence, grouped the same way.
    expect(screen.getByTestId(dungeonMapTestid.score)).toHaveTextContent(`Score: ${formatNumber(1234)}`);
    cleanup();
    await setLocale("zh-CN");
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "map" })).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.score)).toHaveTextContent(`分数：${formatNumber(1234)}`);
  });

  // #4742
  it("R4742000 the run-over screen's Main menu sits with Start a new run and goes to Play, keeping the run", () => {
    at("/");
    const { dungeon, act, abandon } = fakeDungeon(runWith({ phase: "dead" }));
    render(<RunScreen dungeon={dungeon} />);
    const menu = screen.getByTestId(dungeonMapTestid.mainMenu);
    expect(menu).toHaveTextContent("Main menu");
    const actions = screen.getByTestId(dungeonMapTestid.newRun).closest(".finish-row");
    expect(actions).not.toBeNull();
    expect(menu.closest(".finish-row")).toBe(actions);
    expect(Array.from(actions?.children ?? [], (child) => child.getAttribute("data-testid"))).toEqual([
      dungeonMapTestid.newRun,
      dungeonMapTestid.statsLink,
      dungeonMapTestid.mainMenu,
    ]);

    fireEvent.click(menu);
    expect(window.location.pathname).toBe("/play");
    // The run stays saved: only Start a new run gives it up, and nothing is sent to the run.
    expect(abandon).not.toHaveBeenCalled();
    expect(act).not.toHaveBeenCalled();
    at("/");
  });

  it("B31 the run's end shows its time and turns beside the score", () => {
    const dead = runWith({ phase: "dead" }, { stats: statsWith({ turns: 17 }) });
    render(<RunScreen dungeon={fakeDungeon(dead, null, 65_000).dungeon} />);
    const score = screen.getByTestId(dungeonMapTestid.endScore);
    const time = screen.getByTestId(dungeonMapTestid.endTime);
    const turns = screen.getByTestId(dungeonMapTestid.endTurns);
    expect(time).toHaveTextContent("Time: 1:05");
    expect(turns).toHaveTextContent("Turns: 17");
    expect(time.parentElement).toBe(score.parentElement);
    expect(turns.parentElement).toBe(score.parentElement);
    cleanup();

    // A run whose time is not known shows no time, and still its turns.
    render(<RunScreen dungeon={fakeDungeon(dead).dungeon} />);
    expect(screen.queryByTestId(dungeonMapTestid.endTime)).not.toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.endTurns)).toHaveTextContent("Turns: 17");
  });

  it("B31 a dead run with no extracts names its empty states", () => {
    const { dungeon } = fakeDungeon(runWith({ phase: "dead" }));
    render(<RunScreen dungeon={dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.runOver)).toHaveTextContent("Defeat");
    expect(screen.getByTestId(dungeonMapTestid.extractedCards)).toHaveTextContent("No cards extracted.");
    expect(screen.getByTestId(dungeonMapTestid.extractedArtifacts)).toHaveTextContent("No relics extracted.");
  });
});

describe("#3501 the run's panel", () => {
  const FULL = {
    artifacts: [
      { id: "test-relic-might", level: 2 },
      { id: "test-relic-skip", level: 1 },
    ],
    blessings: ["test-blessing-dawn"],
    curses: ["test-curse-heavy"],
  };

  /** Renders the run on its map and opens the panel; returns it, scoped to its dialog. */
  function openPanel(extra: Partial<RunState> = FULL, phase: RunPhase = { phase: "map" }): ReturnType<typeof within> {
    render(<RunScreen dungeon={fakeDungeon(runWith(phase, extra)).dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.yourRun));
    return within(screen.getByRole("dialog", { name: "Your run" }));
  }

  /** Replaces the clipboard, which jsdom lacks, for the call. */
  async function withClipboard(writeText: (text: string) => Promise<void>, body: () => Promise<void>): Promise<void> {
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      await body();
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  }

  it("#3501 Your run lists every deck card with its marks, each relic, blessing and curse with its text, and the seed", () => {
    const panel = openPanel();
    DECK.forEach((card, index) => {
      const face = panel.getByTestId(dungeonMapTestid.panelCard(index));
      expect(face).toHaveAttribute("data-card", card.id);
      // Only the Radiant card is dealt on the Radiant face.
      expect(face.querySelector('[data-radiant-face="true"]') !== null).toBe(card.radiant);
    });
    expect(panel.getByTestId(dungeonMapTestid.panelCard(1))).toHaveTextContent("Buffs: 2");
    expect(panel.getByTestId(dungeonMapTestid.panelCard(0))).not.toHaveTextContent("Buffs");
    expect(panel.getByTestId(dungeonMapTestid.panelCard(2))).not.toHaveTextContent("Buffs");
    expect(panel.getByRole("heading", { name: "Deck: 3" })).toBeInTheDocument();

    const might = panel.getByTestId(dungeonMapTestid.panelArtifact(0));
    expect(might).toHaveTextContent("Might Relic");
    expect(might).toHaveTextContent("Level 2");
    expect(might).toHaveTextContent("Gain 1 more Coin after each fight.");
    const skip = panel.getByTestId(dungeonMapTestid.panelArtifact(1));
    expect(skip).toHaveTextContent("Skip Relic");
    expect(skip).toHaveTextContent("Level 1");
    expect(skip).toHaveTextContent("A pack may be kept empty, for Coins.");
    const blessing = panel.getByTestId(dungeonMapTestid.panelBlessing(0));
    expect(blessing).toHaveTextContent("Blessing of Dawn");
    expect(blessing).toHaveTextContent("Heal 3 after each fight.");
    const curse = panel.getByTestId(dungeonMapTestid.panelCurse(0));
    expect(curse).toHaveTextContent("Heavy Hands");
    expect(curse).toHaveTextContent("Enemies start each fight with 5 more health.");
    expect(curse).toHaveTextContent("Points: 2");
    expect(panel.getByTestId(dungeonMapTestid.panelSeed)).toHaveTextContent("ABCDEF");
  });

  it("#3501 a run holding none says so, and a curse the content lacks shows its id", () => {
    const empty = openPanel({ artifacts: [], blessings: [], curses: [] });
    expect(empty.getByTestId(dungeonMapTestid.panelArtifacts)).toHaveTextContent("No relics");
    expect(empty.getByTestId(dungeonMapTestid.panelBlessings)).toHaveTextContent("No blessings");
    expect(empty.getByTestId(dungeonMapTestid.panelCurses)).toHaveTextContent("No curses");
    cleanup();

    const gone = openPanel({ curses: ["gone-curse"] });
    expect(gone.getByTestId(dungeonMapTestid.panelCurses)).toHaveTextContent("gone-curse");
  });

  it("#3501 an empty deck says so instead of drawing an empty grid", () => {
    const panel = openPanel({ deck: [] });
    expect(panel.getByText("No cards yet.")).toBeInTheDocument();
    expect(panel.queryByTestId(dungeonMapTestid.panelDeck)).not.toBeInTheDocument();
    expect(panel.getByRole("heading", { name: "Deck: 0" })).toBeInTheDocument();
  });

  it("#3501 the panel takes focus on its ✕, Escape closes it and the focus returns to Your run", () => {
    openPanel();
    expect(screen.getByTestId(dungeonMapTestid.panelClose)).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByTestId(dungeonMapTestid.yourRun)).toHaveFocus();

    fireEvent.click(screen.getByTestId(dungeonMapTestid.yourRun));
    expect(screen.getByRole("dialog", { name: "Your run" })).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(dungeonMapTestid.panelClose));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("#3501 Copy seed writes the seed to the clipboard and says Copied", async () => {
    const writeText = vi.fn(async (_text: string): Promise<void> => {});
    await withClipboard(writeText, async () => {
      const panel = openPanel();
      const copy = panel.getByTestId(dungeonMapTestid.panelSeedCopy);
      expect(copy).toHaveTextContent("Copy seed");
      await flush(async () => {
        fireEvent.click(copy);
        await Promise.resolve();
      });
      await waitFor(() => {
        expect(copy).toHaveTextContent("Copied");
      });
      expect(writeText).toHaveBeenCalledWith("ABCDEF");
    });
  });

  it("#3501 a refused clipboard leaves the button as Copy seed", async () => {
    const writeText = vi.fn(async (_text: string): Promise<void> => {
      throw new Error("refused");
    });
    await withClipboard(writeText, async () => {
      const panel = openPanel();
      const copy = panel.getByTestId(dungeonMapTestid.panelSeedCopy);
      await flush(async () => {
        fireEvent.click(copy);
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
      expect(writeText).toHaveBeenCalledWith("ABCDEF");
      expect(copy).toHaveTextContent("Copy seed");
    });
  });

  it("#8814 Copy seed reads Copied, then its own label again, and Copied on a second press", async () => {
    vi.useFakeTimers();
    await withClipboard(async () => {}, async () => {
      const panel = openPanel();
      const copy = panel.getByTestId(dungeonMapTestid.panelSeedCopy);
      for (let press = 1; press <= 2; press += 1) {
        fireEvent.click(copy);
        await settle({ advance: 0 });
        expect(copy.textContent).toBe("Copied");
        await settle({ advance: COPIED_MS });
        expect(copy.textContent).toBe("Copy seed");
      }
    });
  });

  it("#3501 the panel is on the run-over screen too", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "won" })).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.yourRun)).toBeInTheDocument();
  });

  it("#3501 the run-over screen shows the run's seed", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "dead" }, { seed: "QWERTY" })).dungeon} />);
    expect(screen.getByTestId(dungeonMapTestid.endSeed)).toHaveTextContent("Seed: QWERTY");
  });

  it("#3501 at phone width the panel scrolls and nothing overflows sideways", () => {
    // jsdom lays nothing out, so the sheet's rules are the proof: the panel never outgrows its screen, hides
    // what runs past its side, and has no height of its own, so the scrim scrolls it; the deck's columns
    // shrink to three at a phone's width.
    const sheet = readSheet("src/dungeon/map/run-panel.css");
    expect(sheet).toContain("width: min(720px, 100%)");
    expect(sheet).toContain("overflow-x: hidden");
    expect(sheet).toContain("repeat(auto-fill, minmax(96px, 1fr))");
    expect(sheet).not.toContain("max-height");
  });
});

describe("R2617000 a run's card is read on a hover or a held touch", () => {
  const SHOP: RunPhase = { phase: "shop", stock: [{ good: { type: "card", id: "core-004" }, price: 50, sold: false }] };
  const PACK: RunPhase = { phase: "pack", cards: ["core-001", "core-002", "core-003", "core-004"], keep: 2 };
  const RICH: Partial<RunState> = { coins: 900, tickets: 90 };
  const TOUCH = { pointerType: "touch", pointerId: 1, button: 0, clientX: 100, clientY: 100 };
  const MOUSE = { pointerType: "mouse", pointerId: 1 };

  beforeEach(() => {
    vi.useFakeTimers();
    // An opened pack shows its cards at once.
    writeSettings({ reduceMotion: true });
  });

  const advance = (ms: number): void => {
    flush(() => {
      vi.advanceTimersByTime(ms);
    });
  };
  const rest = (card: Element): void => {
    fireEvent.pointerEnter(card, MOUSE);
    advance(HOVER_DELAY_MS);
  };
  const hold = (card: Element): void => {
    fireEvent.pointerDown(card, TOUCH);
    advance(LONG_PRESS_MS);
  };
  /** The lift, and the click a browser sends after it. */
  const liftAndClick = (card: Element): void => {
    fireEvent.pointerUp(card, TOUCH);
    fireEvent.click(card);
  };
  const previews = (): HTMLElement[] => screen.queryAllByTestId(INSPECT_HOVER);
  /** The shop's card for sale, which has no id of its own. */
  const stockCard = (): Element => {
    const card = screen.getByTestId(dungeonMapTestid.shopStock(0)).querySelector("[data-card]");
    if (card === null) throw new Error("no card for sale");
    return card;
  };

  it("R2617000 a mouse resting on a run's card opens its preview and leaving closes it", () => {
    const screens: readonly { name: string; phase: RunPhase; open?: string; card: () => Element }[] = [
      { name: "opened pack", phase: PACK, card: () => screen.getByTestId(dungeonMapTestid.packCard("core-001")) },
      { name: "shop stock", phase: SHOP, card: stockCard },
      {
        name: "shop deck",
        phase: SHOP,
        open: dungeonMapTestid.shopAction("remove"),
        card: () => screen.getByTestId(dungeonMapTestid.shopRemove(0)),
      },
      {
        name: "campfire deck",
        phase: { phase: "campfire" },
        open: dungeonMapTestid.campfireAction("remove"),
        card: () => screen.getByTestId(dungeonMapTestid.campfireRemoveCard(0)),
      },
      {
        name: "extraction",
        phase: { phase: "extractCard" },
        card: () => screen.getByTestId(dungeonMapTestid.extractCardChoice(0)),
      },
      {
        name: "Your run",
        phase: { phase: "map" },
        open: dungeonMapTestid.yourRun,
        card: () => screen.getByTestId(dungeonMapTestid.panelCard(0)),
      },
    ];
    for (const { name, phase, open, card } of screens) {
      render(<RunScreen dungeon={fakeDungeon(runWith(phase, RICH)).dungeon} />);
      if (open !== undefined) fireEvent.click(screen.getByTestId(open));
      expect(previews(), name).toHaveLength(0);
      rest(card());
      expect(previews(), name).toHaveLength(1);
      fireEvent.pointerLeave(card(), MOUSE);
      expect(previews(), name).toHaveLength(0);
      cleanup();
    }
  });

  it("R2617000 a touch held on a shop Remove card shows its preview and sends nothing, and a tap still removes it", () => {
    const { dungeon, act } = fakeDungeon(runWith(SHOP, RICH));
    render(<RunScreen dungeon={dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopAction("remove")));
    const card = screen.getByTestId(dungeonMapTestid.shopRemove(0));
    hold(card);
    expect(previews()).toHaveLength(1);
    liftAndClick(card);
    expect(previews()).toHaveLength(0);
    expect(act).not.toHaveBeenCalled();
    fireEvent.click(card);
    expect(act).toHaveBeenCalledExactlyOnceWith({ type: "removeCard", index: 0 });
  });

  it("R2617000 a held pack card is not picked", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith(PACK)).dungeon} />);
    const card = screen.getByTestId(dungeonMapTestid.packCard("core-001"));
    hold(card);
    expect(previews()).toHaveLength(1);
    liftAndClick(card);
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("0 of 2 kept");
    fireEvent.click(card);
    expect(screen.getByTestId(dungeonMapTestid.packCounter)).toHaveTextContent("1 of 2 kept");
  });

  it("R2617000 a disabled run card opens its preview", () => {
    render(<RunScreen dungeon={fakeDungeon(runWith(SHOP, { coins: 0, tickets: 0 })).dungeon} />);
    fireEvent.click(screen.getByTestId(dungeonMapTestid.shopAction("remove")));
    const card = screen.getByTestId(dungeonMapTestid.shopRemove(0));
    expect(card).toBeDisabled();
    rest(card);
    expect(previews()).toHaveLength(1);
    fireEvent.pointerLeave(card, MOUSE);
    hold(card);
    expect(previews()).toHaveLength(1);
  });

  it("R2617000 two copies of a card each open their own preview", () => {
    const deck: RunState["deck"] = [
      { id: "core-001", radiant: false, buffs: 0 },
      { id: "core-001", radiant: false, buffs: 0 },
    ];
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "extractCard" }, { deck })).dungeon} />);
    for (const index of [0, 1]) {
      const card = screen.getByTestId(dungeonMapTestid.extractCardChoice(index));
      rest(card);
      expect(previews()).toHaveLength(1);
      fireEvent.pointerLeave(card, MOUSE);
      expect(previews()).toHaveLength(0);
    }
    // Your run draws the same deck over the screen's list: still one preview for the one card read.
    fireEvent.click(screen.getByTestId(dungeonMapTestid.yourRun));
    for (const index of [0, 1]) {
      const card = screen.getByTestId(dungeonMapTestid.panelCard(index));
      rest(card);
      expect(previews()).toHaveLength(1);
      fireEvent.pointerLeave(card, MOUSE);
    }
  });

  it("R2617000 a run card's preview shows the cards its text names", () => {
    const deck: RunState["deck"] = [{ id: "core-015", radiant: false, buffs: 0 }];
    render(<RunScreen dungeon={fakeDungeon(runWith({ phase: "extractCard" }, { deck })).dungeon} />);
    rest(screen.getByTestId(dungeonMapTestid.extractCardChoice(0)));
    expect(screen.getByTestId(INSPECT_HOVER).querySelector('[data-ref="core-t-rush"]')).not.toBeNull();
  });
});
