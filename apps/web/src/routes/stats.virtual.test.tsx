// #8886: /stats with several hundred cards. Its grids mount only the rows near the view, under a layout this file
// gives poolWindow.ts's reads (as CardGrid.test.tsx does); its table rows are redrawn only when what they show changes,
// counted by the AI competence each row asks for as it draws.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CATALOG } from "@jackioh/cards";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { poolWindow, type PoolBand, type PoolShape } from "../game/deckbuilder/poolWindow.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { clearReadCache, forgetRead, keepRead } from "../net/readCache.ts";
import { PatchSourceProvider } from "../patches/context.tsx";
import { sourceFromData, type PatchSource } from "../patches/source.ts";
import { statsTestid } from "../stats/testids.ts";
import { at, meBody, signIn } from "../test/stubServer.ts";
import StatsRoute from "./stats.tsx";

const layout = vi.hoisted(() => ({
  shape: null as PoolShape | null,
  band: { top: 0, bottom: 0 } as PoolBand,
}));

vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>()),
  clippingBoxes: () => [],
  readShape: () => layout.shape,
  readBand: () => layout.band,
}));

/** The card of every AI competence asked for, which a row or a cell asks each time it draws. */
const asked = vi.hoisted(() => [] as string[]);

vi.mock("../stats/competence.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("../stats/competence.ts")>();
  return {
    ...real,
    competenceOf: (cardId: string) => {
      asked.push(cardId);
      return real.competenceOf(cardId);
    },
  };
});

const SLOW = { timeout: 10_000 } as const;
const SHAPE: PoolShape = { columns: 4, rowHeight: 300, rowGap: 14, paddingTop: 0 };
const TOP: PoolBand = { top: 0, bottom: 800 };
const DEEP: PoolBand = { top: 9000, bottom: 9800 };
const COUNT = 400;

const CARDS = Object.values(CATALOG)
  .filter((def) => !def.token)
  .slice(0, COUNT);
const TOKENS = Object.values(CATALOG)
  .filter((def) => def.token)
  .slice(0, 20);
const IDS = CARDS.map((def) => def.id);

/** Games fall with the place in the list, so a sort by games keeps the list's order. */
const gamesAt = (place: number): number => 10_000 - place * 2;

function row(def: (typeof CARDS)[number], place: number): Record<string, unknown> {
  const rated = place % 4 !== 3;
  return {
    id: def.id,
    name: def.name,
    cost: typeof def.cost === "number" ? def.cost : 0,
    rarity: def.rarity,
    set: def.set,
    games: gamesAt(place),
    winRate: rated ? 0.5 : null,
    adjustedWinRate: rated ? 0.5 : null,
    tier: rated ? "B" : null,
    playRate: 0.5,
    hasEnoughGames: rated,
  };
}

const STATS = {
  patch: "0.2.0",
  previousPatch: "0.1.0",
  gate: { cleared: false, liveGames: 412, minLiveGames: 1000 },
  source: "provisional",
  sourceLabel: "AI games + live games (provisional)",
  minSample: 20,
  totalGames: 1200,
  tiers: { center: 0, spread: 0.05, cards: COUNT, bandLow: 0.45, bandHigh: 0.55 },
  patches: [{ versions: ["0.2.0"], games: 1200, liveGames: 0 }],
  cards: CARDS.map(row),
  created: TOKENS.map((def, place) => {
    const { winRate: _winRate, playRate: _playRate, ...rest } = row(def, place);
    return rest;
  }),
  summary: { totalGames: 1200, liveGames: 412, activePatch: "0.2.0", source: "provisional" },
};

/** The old version of the card at `place` ended at a shipped version of its own, whose catalog it needs. */
const lastOf = (place: number): string => `v0.0.${String(place)}`;

function version(def: (typeof CARDS)[number], first: string, last: string, live: boolean, games: number) {
  return {
    id: `${def.id}~${first}`,
    card: def.id,
    name: def.name,
    first,
    last,
    live,
    patches: 1,
    iteration: "v1",
    iterationSort: [1, 0, ""],
    games,
    adjustedWinRate: 0.5,
    adjustedLow: 0.48,
    adjustedHigh: 0.52,
    tier: "B",
    hasEnoughGames: true,
  };
}

const VERSIONS = {
  pilot: "merged",
  mode: "all",
  field: { center: 0, spread: 0.05, cards: COUNT, baseline: 0.5, drawnFloor: 20 },
  bandLow: 0.45,
  bandHigh: 0.55,
  minSample: 20,
  versions: CARDS.flatMap((def, place) => [
    version(def, "v0.0.0a", lastOf(place), false, gamesAt(place) - 1),
    version(def, "v0.2.0", "v0.2.0", true, gamesAt(place)),
  ]),
};

const json = (body: unknown): Response => new Response(JSON.stringify(body), { status: 200 });

/** A patch history that notes each catalog asked for, and holds every card at today's definition. */
function notingSource(): { source: PatchSource; catalogs: Set<string> } {
  const catalogs = new Set<string>();
  const inner = sourceFromData({ patches: [], index: {}, snapshots: {} });
  return {
    catalogs,
    source: {
      ...inner,
      snapshot: (shipped) => {
        catalogs.add(shipped);
        return Promise.resolve(CATALOG);
      },
    },
  };
}

function open(path: string, source: PatchSource = notingSource().source): void {
  at(path);
  render(
    <PatchSourceProvider source={source}>
      <StatsRoute />
    </PatchSourceProvider>,
  );
}

function listed(testid: string): string[] {
  return [...screen.getByTestId(testid).querySelectorAll<HTMLElement>("[data-card-id]")]
    .filter((element) => element.matches("li, tr"))
    .map((element) => element.dataset.cardId ?? "");
}

function scrollTo(testid: string, band: PoolBand): void {
  layout.band = band;
  act(() => {
    fireEvent.scroll(screen.getByTestId(testid));
  });
}

/** The places the window over `count` cells reaches when `band` is in view. */
function reached(count: number, band: PoolBand): { from: number; to: number } {
  const window = poolWindow(count, SHAPE, band);
  return { from: window.firstRow * SHAPE.columns, to: Math.min(count, (window.lastRow + 1) * SHAPE.columns) };
}

beforeEach(() => {
  layout.shape = SHAPE;
  layout.band = TOP;
  asked.length = 0;
  window.localStorage.clear();
  signIn("dev-token");
  keepRead("dev-token", "/api/auth/me", meBody({ isDev: true }));
  vi.stubGlobal(
    "fetch",
    vi.fn((input: RequestInfo | URL) => {
      const url = new URL(String(input), window.location.origin);
      if (url.pathname === "/api/stats/cards") return Promise.resolve(json(STATS));
      if (url.pathname === "/api/stats/versions") return Promise.resolve(json(VERSIONS));
      return Promise.resolve(new Response("{}", { status: 404 }));
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  forgetRead("dev-token", "/api/auth/me");
  clearReadCache();
  resetLocaleForTests();
});

/** The Cards grid's and the Experimental grid's shared check: the window, then a scroll's. */
async function windowsGrid(path: string, testid: string): Promise<void> {
  open(path);
  await screen.findByTestId(testid, undefined, SLOW);
  const near = reached(COUNT, TOP);
  expect(near.to).toBeLessThan(COUNT / 4);
  expect(listed(testid)).toEqual(IDS.slice(near.from, near.to));
  const tracks = screen.getByTestId(testid).style.gridTemplateRows;
  expect(tracks).toBe(`repeat(${String(COUNT / SHAPE.columns)}, ${String(SHAPE.rowHeight)}px)`);

  scrollTo(testid, DEEP);
  const next = reached(COUNT, DEEP);
  expect(next.from).toBeGreaterThan(near.from);
  expect(listed(testid)).toEqual(IDS.slice(next.from, next.to));
  expect(screen.getByTestId(testid).style.gridTemplateRows).toBe(tracks);
}

describe("#8886 the statistics grids mount the rows near the view", () => {
  it("#8886 the Cards grid mounts only the rows near the view, and a scroll the next ones", async () => {
    await windowsGrid("/stats?view=grid&sort=games", statsTestid.cardsGrid);
  });

  it("#8886 the Experimental grid does the same", async () => {
    await windowsGrid("/stats?tab=experimental&view=grid&sort=games", statsTestid.runningGrid);
  });

  it("#8886 a version scrolled into view asks for its catalog, and one never near does not", async () => {
    const { source, catalogs } = notingSource();
    open("/stats?tab=experimental&experimental=versions&view=grid&sort=games", source);
    const testid = statsTestid.versionsGrid;
    await screen.findByTestId(testid, undefined, SLOW);
    // A card's live version, then its old one: two cells a card.
    const neededBy = ({ from, to }: { from: number; to: number }): string[] =>
      Array.from({ length: to - from }, (_, index) => from + index)
        .filter((place) => place % 2 === 1)
        .map((place) => lastOf((place - 1) / 2));
    const near = neededBy(reached(COUNT * 2, TOP));
    await waitFor(() => expect([...catalogs].sort()).toEqual([...near].sort()), SLOW);

    scrollTo(testid, DEEP);
    const next = neededBy(reached(COUNT * 2, DEEP));
    await waitFor(() => expect([...catalogs].sort()).toEqual([...near, ...next].sort()), SLOW);
    expect(catalogs).not.toContain(lastOf(COUNT - 1));
  });
});

/** Opens a table, types a letter most names hold, and returns the rows listed before and after. */
async function typeIntoSearch(path: string, testid: string): Promise<{ before: string[]; after: string[] }> {
  const user = userEvent.setup();
  open(path);
  await screen.findByTestId(testid, undefined, SLOW);
  const before = listed(testid);
  asked.length = 0;
  await user.type(screen.getByTestId(statsTestid.searchInput), "a");
  return { before, after: listed(testid) };
}

describe("#8886 a table row is redrawn only when what it shows changes", () => {
  it("#8886 typing in the search redraws no Cards row that stays listed", async () => {
    const { before, after } = await typeIntoSearch("/stats?sort=games", statsTestid.cardsTable);
    expect(before).toEqual(IDS);
    expect(after.length).toBeGreaterThan(0);
    expect(after.length).toBeLessThan(before.length);
    expect(asked).toEqual([]);
  });

  it("#8886 typing in the search redraws no token row that stays listed", async () => {
    const { before, after } = await typeIntoSearch("/stats?sort=games&tokens=only", statsTestid.cardsTable);
    expect(before).toEqual(TOKENS.map((def) => def.id));
    expect(after.length).toBeGreaterThan(0);
    expect(after.length).toBeLessThan(before.length);
    expect(asked).toEqual([]);
  });

  it("#8886 typing in the search redraws no Experimental row that stays listed", async () => {
    const { before, after } = await typeIntoSearch("/stats?tab=experimental&sort=games", statsTestid.runningTable);
    expect(before).toEqual(IDS);
    expect(after.length).toBeGreaterThan(0);
    expect(after.length).toBeLessThan(before.length);
    expect(asked).toEqual([]);
  });

  it.each([
    ["Cards", "/stats?sort=games", statsTestid.cardsTable],
    ["Experimental", "/stats?tab=experimental&sort=games", statsTestid.runningTable],
  ])("#8886 opening a card redraws no other row of the %s table", async (_tab, path, testid) => {
    open(path);
    const table = await screen.findByTestId(testid, undefined, SLOW);
    const opened = IDS[5] ?? "";
    asked.length = 0;
    const tr = table.querySelector<HTMLElement>(`tr[data-card-id="${opened}"]`);
    expect(tr).not.toBeNull();
    act(() => {
      fireEvent.click(tr as HTMLElement);
    });
    await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    // Only the drill-down's own figure is asked for.
    expect(asked.length).toBeGreaterThan(0);
    expect(asked.filter((id) => id !== opened)).toEqual([]);
  });

  it.each([
    ["Cards", "/stats?sort=games", statsTestid.cardsTable],
    ["Experimental", "/stats?tab=experimental&sort=games", statsTestid.runningTable],
  ])("#8886 a language switch redraws every row of the %s table", async (_tab, path, testid) => {
    open(path);
    await screen.findByTestId(testid, undefined, SLOW);
    asked.length = 0;
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect([...new Set(asked)].sort()).toEqual([...IDS].sort());
  });
});
