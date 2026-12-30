// The public statistics page (SPEC §9.11, R654).

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CATALOG, CATALOG_VERSION } from "@jackioh/cards";
import { SHIPPED_SETS } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { readerName } from "../cards/chinese.ts";
import { readCardPicks } from "../cards/cosmetics.ts";
import { faceModel } from "../cards/model.ts";
import type { CardTrait } from "../wire/generated/CardTrait.ts";
import type { FaceCall } from "../wire/generated/FaceCall.ts";
import { readCardSettings, writeCardSettings } from "../cards/settings.ts";
import { formatNumber, resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { press } from "../test/ui.ts";
import { aiCompetence } from "../wasm/index.ts";

/** Every `face` call the page made since the calls were last cleared, in order. */
const faceCalls = vi.hoisted(() => [] as FaceCall[]);

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    face: (request: FaceCall) => {
      faceCalls.push(request);
      return real.face(request);
    },
  };
});
import { cardStatsPath, type StatsLoading } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { clearReadCache, expireRead, forgetRead, keepRead, rememberRead } from "../net/readCache.ts";
import { SESSION_STORAGE_KEY } from "../net/session.ts";
import {
  PLAYER_SEARCH_DEBOUNCE_MS,
  STATS_LOADING_AFTER_MS,
  STATS_LOADING_POLL_MS,
  STATS_LOADING_TICK_MS,
} from "../stats/config.ts";
import { EMPTY_LOG } from "../stats/model.ts";
import { isPlainTextUnsaved, PLAIN_TEXT_KEY, readPlainText, resetPlainTextForTests } from "../stats/PlainText.tsx";
import { recordGame, resetPlayerStats } from "../stats/store.ts";
import { statsTestid } from "../stats/testids.ts";
import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { expectEmptyState } from "../test/empty.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { pressBack } from "../test/history.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { at, meBody, signIn } from "../test/stubServer.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { CARD_TEXT_KEY, cardTextTestid, isCardTextUnsaved, readCardText, resetCardTextForTests } from "./cardText.tsx";
import { SiteFooter, siteFooterTestid } from "./SiteFooter.tsx";
import StatsRoute, { playersPageLabel } from "./stats.tsx";

const { documentTitleFor } = await import("../main.tsx");

const SLOW = { timeout: 10_000 } as const;

/** R7324001, R8228000: a card's AI competence as a cell prints it, "—" for a card with none. */
const aiOf = (id: string): string => {
  const competence = aiCompetence(id);
  return competence === null ? "—" : `${competence.percent}%`;
};
const HERE = dirname(fileURLToPath(import.meta.url));

const MOCK_CARD_STATS_PROVISIONAL = {
  patch: "0.2.0",
  previousPatch: "0.1.0",
  gate: {
    cleared: false,
    liveGames: 412,
    minLiveGames: 1000,
  },
  source: "provisional",
  sourceLabel: "AI games + live games (provisional)",
  minSample: 20,
  totalGames: 1200,
  cards: [
    {
      id: "core-001",
      name: "Spark Pup",
      cost: 1,
      rarity: "Common",
      set: "core",
      games: 50,
      winRate: 0.6,
      adjustedWinRate: 0.534,
      playRate: 0.5,
      hasEnoughGames: true,
    },
    {
      id: "core-002",
      name: "Lava Hound",
      cost: 4,
      rarity: "Rare",
      set: "core",
      games: 10,
      winRate: 0.9,
      adjustedWinRate: 0.497,
      playRate: 0.1,
      hasEnoughGames: false, // Below sample threshold (20)
    },
    {
      id: "core-003",
      name: "Aqua Warden",
      cost: 2,
      rarity: "Common",
      set: "core",
      games: 30,
      winRate: 0.5,
      adjustedWinRate: 0.486,
      playRate: 0.3,
      hasEnoughGames: true,
    },
  ],
  summary: {
    totalGames: 1200,
    liveGames: 412,
    activePatch: "0.2.0",
    source: "provisional",
    bestCard: { id: "core-001", name: "Spark Pup", winRate: 0.6, games: 50 },
    worstCard: { id: "core-001", name: "Spark Pup", winRate: 0.6, games: 50 },
  },
};

const MOCK_CARD_STATS_CLEARED = {
  ...MOCK_CARD_STATS_PROVISIONAL,
  patch: "0.1.0",
  gate: {
    cleared: true,
    liveGames: 1050,
    minLiveGames: 1000,
  },
  source: "live",
  sourceLabel: "Live games",
  summary: {
    ...MOCK_CARD_STATS_PROVISIONAL.summary,
    totalGames: 1050,
    liveGames: 1050,
    activePatch: "0.1.0",
    source: "live",
  },
};

const MOCK_KEYWORD_CARDS = {
  ...MOCK_CARD_STATS_PROVISIONAL,
  cards: [
    {
      id: "core-001",
      name: "Spark Pup",
      cost: 1,
      rarity: "Common",
      set: "core",
      games: 50,
      winRate: 0.6,
      playRate: 0.5,
      hasEnoughGames: true,
    },
    {
      id: "core-019",
      name: "Midrange Menace",
      cost: 3,
      rarity: "Common",
      set: "core",
      games: 40,
      winRate: 0.55,
      playRate: 0.4,
      hasEnoughGames: true,
    },
    {
      id: "core-032",
      name: "Prem Panther",
      cost: 4,
      rarity: "Rare",
      set: "core",
      games: 30,
      winRate: 0.5,
      playRate: 0.3,
      hasEnoughGames: true,
    },
    {
      id: "core-055",
      name: "Lava Golem",
      cost: 5,
      rarity: "Epic",
      set: "core",
      games: 25,
      winRate: 0.45,
      playRate: 0.2,
      hasEnoughGames: true,
    },
  ],
};

const MOCK_CARD_STATS_EMPTY = {
  ...MOCK_CARD_STATS_PROVISIONAL,
  patch: "0.2.0",
  totalGames: 0,
  cards: MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({
    ...card,
    games: 0,
    winRate: null,
    playRate: 0,
    hasEnoughGames: false,
  })),
  summary: {
    ...MOCK_CARD_STATS_PROVISIONAL.summary,
    totalGames: 0,
    bestCard: null,
    worstCard: null,
  },
};

const MOCK_PLAYERS = {
  players: [
    {
      profileId: "profile-alpha",
      username: "AlphaPlayer",
      games: 45,
      wins: 30,
      losses: 15,
      draws: 0,
      winRate: 0.67,
      favouriteCards: [{ id: "core-001", count: 20 }],
      funStats: {
        nemesisCardId: "core-002",
        totalDestroyed: 40,
        totalDefeated: 35,
      },
      updatedAt: 1234567890,
    },
  ],
  page: 1,
  limit: 50,
};

const MOCK_DRILL_DOWN = {
  card: { id: "core-001", name: "Spark Pup", cost: 1, rarity: "Common" },
  patches: [{ patch: "0.1.0", games: 100, winRate: 0.58 }],
  byTurn: [
    { turn: 1, games: 25, winRate: 0.64 },
    { turn: 2, games: 15, winRate: 0.53 },
  ],
  coPlayed: [{ id: "core-002", name: "Lava Hound", games: 20, winRate: 0.7 }],
};

type HeldRequest = {
  url: URL;
  signal: AbortSignal | undefined;
  answer: (body: unknown, status?: number) => void;
};

/**
 * Stubs `fetch`: a request selected by `holds` waits until the test answers it and, as `fetch` does, rejects
 * the moment its signal aborts; any other is answered at once with the provisional card statistics.
 */
function holdFetch(holds: (url: URL) => boolean): HeldRequest[] {
  const held: HeldRequest[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const url = new URL(String(input), window.location.origin);
      if (!holds(url)) {
        return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
      }
      return new Promise<Response>((resolve, reject) => {
        const signal = init?.signal ?? undefined;
        signal?.addEventListener(
          "abort",
          () => reject(new DOMException("The operation was aborted.", "AbortError")),
          { once: true },
        );
        held.push({
          url,
          signal,
          answer: (body, status = 200) => resolve(new Response(JSON.stringify(body), { status })),
        });
      });
    }),
  );
  return held;
}

function requested(pathname: string): URL[] {
  return vi
    .mocked(fetch)
    .mock.calls.map(([input]) => new URL(String(input), window.location.origin))
    .filter((url) => url.pathname === pathname);
}

/** The card statistics' progress bar's fill, as the percentage its width draws (R5219000). */
function barDrawn(): number {
  const fill = screen.getByRole("progressbar").firstElementChild;
  return fill instanceof HTMLElement ? Number.parseFloat(fill.style.width) : Number.NaN;
}

/** The tokens `asDev` kept an `/api/auth/me` for. */
const devTokens = new Set<string>();

/** R7324000: a dev account's session, its `/api/auth/me` kept so the page knows it at first paint. */
function asDev(token = "dev-token"): void {
  signIn(token);
  keepRead(token, "/api/auth/me", meBody({ isDev: true }));
  devTokens.add(token);
}

/** R7324000: opens a dev account's Advanced. */
async function openAdvanced(): Promise<void> {
  const toggle = await screen.findByTestId(statsTestid.advancedToggle, undefined, SLOW);
  if (toggle.getAttribute("aria-expanded") !== "true") fireEvent.click(toggle);
  await screen.findByTestId(statsTestid.advancedPanel, undefined, SLOW);
}

/** Moves the page's faked clock on by `ms`, letting what it wakes run. */
async function waitOn(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

beforeEach(() => {
  window.localStorage.clear();
  resetPlayerStats();
  at("/stats");

  vi.stubGlobal(
    "fetch",
    vi.fn((input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("/api/stats/cards/core-001")) {
        return Promise.resolve(new Response(JSON.stringify(MOCK_DRILL_DOWN), { status: 200 }));
      }
      if (url.includes("/api/stats/cards?patch=0.1.0")) {
        return Promise.resolve(
          new Response(JSON.stringify(MOCK_CARD_STATS_CLEARED), { status: 200 }),
        );
      }
      if (url.includes("/api/stats/cards") && url.includes("mode=random")) {
        return Promise.resolve(
          new Response(JSON.stringify(MOCK_CARD_STATS_EMPTY), { status: 200 }),
        );
      }
      if (url.includes("/api/stats/cards")) {
        return Promise.resolve(
          new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }),
        );
      }
      if (url.includes("/api/stats/players")) {
        return Promise.resolve(new Response(JSON.stringify(MOCK_PLAYERS), { status: 200 }));
      }
      return Promise.resolve(new Response("{}", { status: 200 }));
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  document.head.querySelector('link[rel="canonical"]')?.remove();
  for (const token of devTokens) forgetRead(token, "/api/auth/me");
  devTokens.clear();
});

/** R7364000 */
const DETAILS_MISSING = /^(?:Details unavailable\.|This card's details didn't load\.)$/;

describe("R654 public statistics route", () => {
  it("R654 is served at /stats signed out with document title", () => {
    expect(paths.stats).toBe("/stats");
    expect(documentTitleFor(paths.stats)).toBe("Statistics · JackiOh");
  });

  it("R2325000 R654 shows no provisional banner and no reading notes while the source is provisional", async () => {
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();

    // R661, R7324000: no count of the gate's live games (412) or the patch's.
    expect(screen.queryByTestId(statsTestid.collectedOn)).toBeNull();
    expect(document.body.textContent).not.toContain("412");

    // R2325000: no banner and no reading notes even while the source is provisional.
    expect(screen.queryByTestId("stats-provisional-banner")).toBeNull();
    expect(screen.queryByText("Provisional statistics")).toBeNull();
    expect(screen.queryByText("How to read these statistics")).toBeNull();
    expect(document.body.textContent).not.toContain("AI games + live games (provisional)");
  });

  it("R3223000 the screen has one visible h1, the PageTitle", async () => {
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expectOnePageTitle("Statistics");
  });

  it("R7324000 R1646000 the fixed top keeps no summary tile, its games on the patch's tab, and no top or lowest card", async () => {
    render(<StatsRoute />);

    const page = await screen.findByTestId(statsTestid.screen, undefined, SLOW);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(page.querySelector(".stats-summary-tiles")).toBeNull();
    expect(page).not.toHaveTextContent("Games on patch");
    expect(page).not.toHaveTextContent("Top card");
    expect(page).not.toHaveTextContent("Lowest card");
  });

  it("R654 cards table displays 'not enough games' below sample floor and percentage when at or above sample floor", async () => {
    asDev();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();

    // core-001 has 50 games (>= 20) -> displays 60%
    expect(screen.getByText("Spark Pup")).toBeInTheDocument();
    expect(screen.getByText("60%")).toBeInTheDocument();

    // core-002 has 10 games (< 20) -> displays "not enough games" under Decisiveness and under Win rate
    expect(screen.getByText("Lava Hound")).toBeInTheDocument();
    expect(screen.getAllByText("not enough games")).toHaveLength(2);
  });

  it("R654 sorts cards by column on header click and keyboard activation", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();

    const nameHeader = screen.getByRole("columnheader", { name: /Name/i });
    expect(nameHeader).toHaveAttribute("aria-sort", "none");

    await user.click(nameHeader);
    expect(nameHeader).toHaveAttribute("aria-sort", "ascending");

    fireEvent.keyDown(nameHeader, { key: "Enter" });
    expect(nameHeader).toHaveAttribute("aria-sort", "descending");
  });

  it("R654 filters cards by search input", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByText("Spark Pup")).toBeInTheDocument();
    expect(screen.getByText("Lava Hound")).toBeInTheDocument();

    const searchInput = screen.getByTestId(statsTestid.searchInput);
    await user.type(searchInput, "Lava");

    expect(screen.queryByText("Spark Pup")).not.toBeInTheDocument();
    expect(screen.getByText("Lava Hound")).toBeInTheDocument();
  });

  it("#5769 R654 the card search finds a name whichever apostrophe it is typed with", async () => {
    clearReadCache();
    const sparkPup = {
      id: "core-001",
      name: "Spark Pup",
      cost: 1,
      rarity: "Common",
      set: "core",
      games: 50,
      winRate: 0.6,
      adjustedWinRate: 0.534,
      playRate: 0.5,
      hasEnoughGames: true,
    };
    const forever = { ...sparkPup, id: "stinkyscapeplus-026", name: "Jlockeed\u2019s Forever War" };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const body = String(input).includes("/api/stats/cards")
          ? JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards: [sparkPup, forever] })
          : "{}";
        return Promise.resolve(new Response(body, { status: 200 }));
      }),
    );
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    const searchInput = screen.getByTestId(statsTestid.searchInput);
    await user.type(searchInput, "jlockeed's");
    expect(screen.getByText("Jlockeed\u2019s Forever War")).toBeInTheDocument();
    expect(screen.queryByText("Spark Pup")).not.toBeInTheDocument();

    await user.clear(searchInput);
    await user.type(searchInput, "JLOCKEED\u2019S");
    expect(screen.getByText("Jlockeed\u2019s Forever War")).toBeInTheDocument();
    expect(screen.queryByText("Spark Pup")).not.toBeInTheDocument();
  });

  it("R654 opens card drill-down modal on row click and closes on close button", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();

    const sparkRow = screen.getByText("Spark Pup");
    await user.click(sparkRow);

    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    expect(modal).toBeInTheDocument();
    expect(await screen.findByText("Win rate by patch")).toBeInTheDocument();
    expect(await screen.findByText("Win rate by turn played")).toBeInTheDocument();
    expect(await screen.findByText("Co-played cards (synergy)")).toBeInTheDocument();

    const closeBtn = screen.getByTestId(statsTestid.drillDownClose);
    await user.click(closeBtn);
    expect(screen.queryByTestId(statsTestid.drillDownModal)).not.toBeInTheDocument();
  });

  it("R654 players tab lists public player aggregates and keeps Elo separate", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    const playersTab = await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW);
    await user.click(playersTab);

    expect(await screen.findByTestId(statsTestid.playersTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByText("AlphaPlayer")).toBeInTheDocument();
    expect(screen.getByText("67%")).toBeInTheDocument();
    expect(screen.getByText("Big D-fender")).toBeInTheDocument();

    const table = screen.getByTestId(statsTestid.playersTable);
    expect(within(table).queryByText(/elo/i)).not.toBeInTheDocument();
    expect(within(table).queryByText(/rating/i)).not.toBeInTheDocument();
  });

  it("#2115 a table skeleton stands in for the players while the read is pending", async () => {
    const held = holdFetch((url) => url.pathname === "/api/stats/players");
    render(<StatsRoute />);

    fireEvent.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    expectSkeleton(await screen.findByText("Loading players…", undefined, SLOW), "table");
    await waitFor(() => expect(held).toHaveLength(1), SLOW);

    await act(async () => {
      held[0]!.answer(MOCK_PLAYERS);
    });
    expect(await screen.findByTestId(statsTestid.playersTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("Loading players…")).toBeNull();
  });

  it("R654 a players read that fails says so, and Retry reads them again behind the skeleton", async () => {
    const held = holdFetch((url) => url.pathname === "/api/stats/players");
    render(<StatsRoute />);

    fireEvent.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await act(async () => {
      held[0]!.answer({ error: "boom" }, 500);
    });
    const retry = await screen.findByRole("button", { name: "Try again" }, SLOW);
    expect(screen.getByText("The player statistics didn't load.")).toBeInTheDocument();

    fireEvent.click(retry);
    expectSkeleton(await screen.findByText("Loading players…", undefined, SLOW), "table");
    await waitFor(() => expect(held).toHaveLength(2), SLOW);
    await act(async () => {
      held[1]!.answer(MOCK_PLAYERS);
    });
    expect(await screen.findByTestId(statsTestid.playersTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("The player statistics didn't load.")).toBeNull();
  });

  it("R1436 players tab shows usernames, isolated, never a profile id nor any slice of one, and searches by username", async () => {
    const ids = ["7c1d2e3f-4a5b-4c6d-8e9f-0a1b2c3d4e5f", "0f9e8d7c-6b5a-4f4e-9d3c-2b1a0f9e8d7c"];
    const fetchMock = vi.fn((input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("/api/stats/players")) {
        const players = [
          { ...MOCK_PLAYERS.players[0], profileId: ids[0], username: "Max#3" },
          { ...MOCK_PLAYERS.players[0], profileId: ids[1], username: "محمد" },
        ];
        return Promise.resolve(new Response(JSON.stringify({ ...MOCK_PLAYERS, players }), { status: 200 }));
      }
      return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
    });
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    const { container } = render(<StatsRoute />);

    await user.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    const table = await screen.findByTestId(statsTestid.playersTable, undefined, SLOW);
    const names = [...table.querySelectorAll("bdi.username")].map((name) => name.getAttribute("title"));
    expect(names).toEqual(["Max#3", "محمد"]);
    const text = container.textContent;
    for (const id of ids) {
      expect(text).not.toContain(id);
      expect(text).not.toContain(id.slice(0, 8));
    }

    // The search box asks the server by username; the folding is the server's (R654, R1436).
    const search = screen.getByPlaceholderText("Search player by username…");
    fireEvent.change(search, { target: { value: "max" } });
    await waitFor(() => {
      expect(fetchMock.mock.calls.some(([input]) => String(input).includes("/api/stats/players?search=max"))).toBe(true);
    });
  });

  it("R654 the set filter lists every shipped set and asks the server for each one's own value", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    const select = screen.getByLabelText("Filter by set") as HTMLSelectElement;
    expect([...select.options].map((option) => [option.value, option.textContent])).toEqual([
      ["", "All sets"],
      ...SHIPPED_SETS.map((set) => [set.toLowerCase(), set]),
    ]);

    const asked = (): (string | null)[] =>
      vi
        .mocked(fetch)
        .mock.calls.map(([input]) => new URL(String(input), window.location.origin))
        .filter((url) => url.pathname === "/api/stats/cards")
        .map((url) => url.searchParams.get("set"));
    for (const set of SHIPPED_SETS) {
      fireEvent.change(select, { target: { value: set.toLowerCase() } });
      await waitFor(() => expect(asked()).toContain(set.toLowerCase()));
    }
  });

  it("R654 the player search asks the server once per pause in the typing, not once per keystroke", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    await user.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    await screen.findByTestId(statsTestid.playersTable, undefined, SLOW);

    const searched = (): (string | null)[] =>
      vi
        .mocked(fetch)
        .mock.calls.map(([input]) => new URL(String(input), window.location.origin))
        .filter((url) => url.pathname === "/api/stats/players" && url.searchParams.has("search"))
        .map((url) => url.searchParams.get("search"));
    const box = screen.getByPlaceholderText("Search player by username…");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    for (const text of ["a", "al", "ali", "alic", "alice"]) {
      fireEvent.change(box, { target: { value: text } });
    }
    expect(searched()).toEqual([]);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(PLAYER_SEARCH_DEBOUNCE_MS - 1);
    });
    expect(searched()).toEqual([]);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(searched()).toEqual(["alice"]);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PLAYER_SEARCH_DEBOUNCE_MS + 1);
    });
    expect(searched()).toEqual(["alice"]);
  });

  it("R1436 the player search sends nothing below the username floor and searches on reaching it", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    await user.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    await screen.findByTestId(statsTestid.playersTable, undefined, SLOW);

    const searched = (): (string | null)[] =>
      vi
        .mocked(fetch)
        .mock.calls.map(([input]) => new URL(String(input), window.location.origin))
        .filter((url) => url.pathname === "/api/stats/players" && url.searchParams.has("search"))
        .map((url) => url.searchParams.get("search"));
    const box = screen.getByPlaceholderText("Search player by username…");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

    fireEvent.change(box, { target: { value: "a" } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PLAYER_SEARCH_DEBOUNCE_MS * 3);
    });
    expect(searched()).toEqual([]);

    // Spaces round the term are not characters of it.
    fireEvent.change(box, { target: { value: " a " } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PLAYER_SEARCH_DEBOUNCE_MS * 3);
    });
    expect(searched()).toEqual([]);

    fireEvent.change(box, { target: { value: "al" } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PLAYER_SEARCH_DEBOUNCE_MS + 1);
    });
    expect(searched()).toEqual(["al"]);
  });

  it("R654 the players tab pages: a full page offers the next, which asks the server for page 2, and Previous goes back", async () => {
    const fetchMock = vi.fn((input: RequestInfo | URL) => {
      const url = new URL(String(input), window.location.origin);
      if (url.pathname === "/api/stats/players") {
        const page = Number(url.searchParams.get("page") ?? "1");
        const players =
          page === 1
            ? [
                { ...MOCK_PLAYERS.players[0], profileId: "profile-alpha", username: "AlphaPlayer" },
                { ...MOCK_PLAYERS.players[0], profileId: "profile-beta", username: "BetaPlayer" },
              ]
            : [{ ...MOCK_PLAYERS.players[0], profileId: "profile-gamma", username: "GammaPlayer" }];
        return Promise.resolve(new Response(JSON.stringify({ players, page, limit: 2 }), { status: 200 }));
      }
      return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
    });
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(<StatsRoute />);

    const asked = (): { search: string | null; page: string | null }[] =>
      fetchMock.mock.calls
        .map(([input]) => new URL(String(input), window.location.origin))
        .filter((url) => url.pathname === "/api/stats/players")
        .map((url) => ({ search: url.searchParams.get("search"), page: url.searchParams.get("page") }));

    await user.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    await screen.findByText("BetaPlayer", undefined, SLOW);
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 1");
    expect(screen.getByTestId(statsTestid.playersPrev)).toBeDisabled();
    expect(screen.getByTestId(statsTestid.playersNext)).toBeEnabled();

    await user.click(screen.getByTestId(statsTestid.playersNext));
    await screen.findByText("GammaPlayer", undefined, SLOW);
    expect(screen.queryByText("AlphaPlayer")).not.toBeInTheDocument();
    expect(asked().some((call) => call.page === "2")).toBe(true);
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 2");
    expect(screen.getByTestId(statsTestid.playersNext)).toBeDisabled();

    await user.click(screen.getByTestId(statsTestid.playersPrev));
    await screen.findByText("AlphaPlayer", undefined, SLOW);
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 1");

    // A new search starts again at page 1.
    await user.click(screen.getByTestId(statsTestid.playersNext));
    await screen.findByText("GammaPlayer", undefined, SLOW);
    fireEvent.change(screen.getByPlaceholderText("Search player by username…"), { target: { value: "alp" } });
    await waitFor(() => expect(asked()).toContainEqual({ search: "alp", page: null }));
    expect(asked()).not.toContainEqual({ search: "alp", page: "2" });
  });

  it("R6388000 the players tab pages by the cursor a full page answers: Next sends before, not page, Previous goes back and a new search starts again", async () => {
    const row = (profileId: string, username: string) => ({ ...MOCK_PLAYERS.players[0], profileId, username });
    const pages: Record<string, { players: unknown[]; nextBefore: string | null }> = {
      first: { players: [row("p-a", "AlphaPlayer"), row("p-b", "BetaPlayer")], nextBefore: "5_100_edge-one" },
      "5_100_edge-one": { players: [row("p-c", "GammaPlayer"), row("p-d", "DeltaPlayer")], nextBefore: "4_90_edge-two" },
      "4_90_edge-two": { players: [row("p-e", "EpsilonPlayer")], nextBefore: null },
    };
    const fetchMock = vi.fn((input: RequestInfo | URL) => {
      const url = new URL(String(input), window.location.origin);
      if (url.pathname === "/api/stats/players") {
        const answer = pages[url.searchParams.get("before") ?? "first"];
        return Promise.resolve(new Response(JSON.stringify({ page: 1, limit: 2, ...answer }), { status: 200 }));
      }
      return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
    });
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(<StatsRoute />);

    const asked = (): { search: string | null; page: string | null; before: string | null }[] =>
      fetchMock.mock.calls
        .map(([input]) => new URL(String(input), window.location.origin))
        .filter((url) => url.pathname === "/api/stats/players")
        .map((url) => ({
          search: url.searchParams.get("search"),
          page: url.searchParams.get("page"),
          before: url.searchParams.get("before"),
        }));

    await user.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));
    await screen.findByText("BetaPlayer", undefined, SLOW);
    expect(asked().every((call) => call.before === null && call.page === null)).toBe(true);
    expect(screen.getByTestId(statsTestid.playersPrev)).toBeDisabled();

    await user.click(screen.getByTestId(statsTestid.playersNext));
    await screen.findByText("DeltaPlayer", undefined, SLOW);
    expect(asked()).toContainEqual({ search: null, page: null, before: "5_100_edge-one" });
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 2");

    await user.click(screen.getByTestId(statsTestid.playersNext));
    await screen.findByText("EpsilonPlayer", undefined, SLOW);
    expect(asked()).toContainEqual({ search: null, page: null, before: "4_90_edge-two" });
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 3");
    expect(screen.getByTestId(statsTestid.playersNext)).toBeDisabled();
    expect(asked().some((call) => call.page !== null)).toBe(false);

    await user.click(screen.getByTestId(statsTestid.playersPrev));
    await screen.findByText("DeltaPlayer", undefined, SLOW);
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 2");
    await user.click(screen.getByTestId(statsTestid.playersPrev));
    await screen.findByText("AlphaPlayer", undefined, SLOW);
    expect(screen.getByTestId(statsTestid.playersPager)).toHaveTextContent("Page 1");

    // A new search starts again at page 1, with no cursor.
    await user.click(screen.getByTestId(statsTestid.playersNext));
    await screen.findByText("GammaPlayer", undefined, SLOW);
    fireEvent.change(screen.getByPlaceholderText("Search player by username…"), { target: { value: "alp" } });
    await waitFor(() => expect(asked()).toContainEqual({ search: "alp", page: null, before: null }));
    expect(asked().filter((call) => call.search === "alp").every((call) => call.before === null)).toBe(true);
  });

  it("R654 site footer links to stats page", () => {
    render(<SiteFooter />);
    const footerLink = screen.getByTestId(siteFooterTestid.stats);
    expect(footerLink).toHaveAttribute("href", "/stats");
    expect(footerLink).toHaveTextContent("Statistics");
  });

  it("R2325000 R661 shows no banner, no reading notes, no source and no live-game count", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    const page = await screen.findByTestId(statsTestid.screen, undefined, SLOW);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    expect(screen.queryByTestId("stats-provisional-banner")).toBeNull();
    expect(screen.queryByText("Provisional statistics")).toBeNull();
    expect(screen.queryByText("How to read these statistics")).toBeNull();

    // No tile, badge or note names a source or the gate anywhere on the page (R661).
    expect(page.querySelector(".stats-summary-badge")).toBeNull();
    expect(page.textContent).not.toContain("Data source");
    expect(page.textContent).not.toContain("AI games + live games (provisional)");
    expect(page.textContent).not.toMatch(/AI development|publication gate|cleared gate|\blive\b/i);
    expect(page.textContent).not.toContain("412");

    await user.click(await screen.findByText("Spark Pup"));
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    expect(modal.textContent).not.toMatch(/gate/i);
    expect(within(modal).getByText("Win rate by patch")).toBeInTheDocument();
  });

  it("R3184000 the Cards tab shows no When drawn, Drawn vs not drawn, Radiant or Normal: no column, toggle, sort or grid figure", async () => {
    asDev();
    const user = userEvent.setup();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    for (const gone of [/When drawn/i, /Drawn vs not drawn/i, /Radiant/i, /Normal/i]) {
      expect(within(table).queryByRole("columnheader", { name: gone })).toBeNull();
      expect(screen.queryByLabelText(gone)).toBeNull();
      expect(within(screen.getByTestId(statsTestid.sortSelect)).queryByRole("option", { name: gone })).toBeNull();
    }
    // Spark Pup's drawn delta (+25%, 40 / 10 games), When drawn (65%) and face rates (70%, 40%) are not shown.
    const pupRow = within(table).getByText("Spark Pup").closest("tr")!;
    // R7324001: its AI competence is the module's figure, so it is left out.
    const competence = within(pupRow).getByTestId(statsTestid.aiCompetenceCell);
    for (const figure of ["+25%", "(40 / 10)", "65%", "70%", "40%"]) {
      expect(within(pupRow).queryAllByText(figure).filter((found) => !competence.contains(found))).toEqual([]);
    }
    // Lava Hound, below the floor, reads "—" for its Tier and Adjusted alone (Decisiveness and Win rate read "not enough games"), and no "not enough data".
    const houndRow = within(table).getByText("Lava Hound").closest("tr")!;
    expect(within(houndRow).getAllByText("—")).toHaveLength(2);
    expect(screen.queryByText("not enough data")).toBeNull();

    // The grid shows Tier, Adjusted, Decisiveness, Win rate, AI competence (R7324001) and Games, and no face rates.
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const item = grid.querySelector<HTMLElement>('[data-card-id="core-001"]')!;
    expect([...item.querySelectorAll("dt")].map((dt) => dt.textContent)).toEqual(["Tier", "Adjusted", "Decisiveness", "Win rate", "AI competence", "Games"]);
  });

  it("R9151000 marks a card whose figures are from before its last update, in the table and the grid", async () => {
    const [pup, ...others] = MOCK_CARD_STATS_PROVISIONAL.cards;
    const body = {
      ...MOCK_CARD_STATS_PROVISIONAL,
      cards: [
        { ...pup, window: { from: "0.2.0b", liveGames: 0, source: "previousProvisional", counted: ["0.2.0"] } },
        ...others.map((card) => ({ ...card, window: { from: "0.2.0", liveGames: 412, source: "provisional", counted: ["0.2.0"] } })),
      ],
    };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) =>
        Promise.resolve(new Response(JSON.stringify(String(input).includes("/api/stats/cards") ? body : {}), { status: 200 })),
      ),
    );
    const user = userEvent.setup();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable);
    const marks = within(table).getAllByTestId(statsTestid.fromBefore);
    expect(marks).toHaveLength(1);
    expect(marks[0]).toHaveTextContent("From before its last update");
    expect(marks[0]!.closest("[data-card-id]")).toHaveAttribute("data-card-id", "core-001");

    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    expect(within(grid).getAllByTestId(statsTestid.fromBefore)).toHaveLength(1);
  });

  it("R654 keyword filter", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = String(input);
        if (url.includes("/api/stats/cards")) {
          return Promise.resolve(new Response(JSON.stringify(MOCK_KEYWORD_CARDS), { status: 200 }));
        }
        return Promise.resolve(new Response("{}", { status: 200 }));
      }),
    );

    asDev();
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    await openAdvanced();

    const keywordSelect = screen.getByLabelText(/Filter by keyword/i);
    await user.selectOptions(keywordSelect, "Taunt");

    let rows = screen.getByTestId(statsTestid.cardsTable).querySelectorAll("tbody tr");
    expect(rows).toHaveLength(2);
    expect(screen.getByText("Midrange Menace")).toBeInTheDocument();
    expect(screen.getByText("Lava Golem")).toBeInTheDocument();
    expect(screen.queryByText("Spark Pup")).not.toBeInTheDocument();
    expect(screen.queryByText("Prem Panther")).not.toBeInTheDocument();

    await user.selectOptions(keywordSelect, "");
    rows = screen.getByTestId(statsTestid.cardsTable).querySelectorAll("tbody tr");
    expect(rows).toHaveLength(4);
  });

  it("R654 sort control mirrors headers", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();

    const sortSelect = screen.getByTestId(statsTestid.sortSelect);
    const sortDirBtn = screen.getByTestId(statsTestid.sortDir);

    expect(sortSelect).toHaveValue("adjustedWinRate");
    expect(sortDirBtn).toHaveTextContent("↓");

    await user.selectOptions(sortSelect, "name");
    expect(sortSelect).toHaveValue("name");
    // defaultDirection for name is asc
    expect(sortDirBtn).toHaveTextContent("↑");
    const nameHeader = screen.getByRole("columnheader", { name: /Name/i });
    expect(nameHeader).toHaveAttribute("aria-sort", "ascending");

    await user.click(sortDirBtn);
    expect(sortDirBtn).toHaveTextContent("↓");
    expect(nameHeader).toHaveAttribute("aria-sort", "descending");

    const gamesHeader = within(screen.getByTestId(statsTestid.cardsTable)).getByRole("columnheader", { name: /^Games/ });
    await user.click(gamesHeader);
    expect(sortSelect).toHaveValue("games");
    expect(gamesHeader).toHaveAttribute("aria-sort", "descending");
  });

  it("R7840000 the Cards table legend prints the Tier, Adjusted and Decisiveness meanings, each equal to its header's title", async () => {
    asDev();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const legend = screen.getByTestId(statsTestid.cardsLegend);
    const pairs: [RegExp, string][] = [
      [/^Tier/, statsTestid.cardsLegendTier],
      [/^Adjusted/, statsTestid.cardsLegendAdjusted],
      [/^Decisiveness/, statsTestid.cardsLegendDecisiveness],
    ];
    for (const [name, id] of pairs) {
      const title = within(table).getByRole("columnheader", { name }).getAttribute("title");
      expect(title).toBeTruthy();
      const entry = screen.getByTestId(id);
      expect(legend).toContainElement(entry);
      expect(entry.textContent).toContain(title);
    }
  });

  it("R7840000 the legend leaves out the Decisiveness line when that column is hidden", async () => {
    asDev();
    const user = userEvent.setup();
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    expect(screen.getByTestId(statsTestid.cardsLegendDecisiveness)).toBeInTheDocument();
    await user.click(screen.getByTestId(statsTestid.columnDecisiveness));
    expect(screen.queryByTestId(statsTestid.cardsLegendDecisiveness)).toBeNull();
    expect(screen.getByTestId(statsTestid.cardsLegendTier)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.cardsLegendAdjusted)).toBeInTheDocument();
  });

  it("R7840000 tapping the Tier header still only sorts, in the same direction order, and the legend stays", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const legendBefore = screen.getByTestId(statsTestid.cardsLegend).textContent;
    const tier = within(table).getByRole("columnheader", { name: /^Tier/ });
    expect(tier).toHaveAttribute("aria-sort", "none");
    await user.click(tier);
    expect(tier).toHaveAttribute("aria-sort", "descending");
    expect(tier).toHaveTextContent("↓");
    await user.click(tier);
    expect(tier).toHaveAttribute("aria-sort", "ascending");
    expect(tier).toHaveTextContent("↑");
    expect(screen.getByTestId(statsTestid.cardsLegend).textContent).toBe(legendBefore);
  });

  it("R654 grid view and toggle", async () => {
    asDev();
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.cardsGrid)).not.toBeInTheDocument();
    await openAdvanced();

    expect(screen.getByRole("group", { name: "Columns" })).toBeInTheDocument();

    const viewGridBtn = screen.getByTestId(statsTestid.viewGrid);
    const viewTableBtn = screen.getByTestId(statsTestid.viewTable);

    expect(viewTableBtn).toHaveAttribute("aria-pressed", "true");
    expect(viewGridBtn).toHaveAttribute("aria-pressed", "false");

    await user.click(viewGridBtn);

    expect(viewGridBtn).toHaveAttribute("aria-pressed", "true");
    expect(viewTableBtn).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(statsTestid.cardsGrid)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.cardsTable)).not.toBeInTheDocument();

    expect(screen.queryByRole("group", { name: "Columns" })).not.toBeInTheDocument();

    const gridItems = screen.getByTestId(statsTestid.cardsGrid).querySelectorAll("li.stats-grid-item");
    expect(gridItems).toHaveLength(3);

    await user.click(viewTableBtn);
    expect(screen.getByTestId(statsTestid.cardsTable)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.cardsGrid)).not.toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Columns" })).toBeInTheDocument();
  });

  it("R3324003 R7324000 shows a dev account every column by default, and each Columns toggle is a pressed button that hides its column", async () => {
    asDev();
    const user = userEvent.setup();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const games = screen.getByTestId(statsTestid.columnGames);
    const decisiveness = screen.getByTestId(statsTestid.columnDecisiveness);
    const winRate = screen.getByTestId(statsTestid.columnWinRate);
    const playRate = screen.getByTestId(statsTestid.columnPlayRate);
    expect(within(screen.getByRole("group", { name: "Columns" })).getAllByRole("button")).toEqual([games, decisiveness, winRate, playRate]);
    for (const toggle of [games, decisiveness, winRate, playRate]) expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(within(table).getByRole("columnheader", { name: /Play rate/i })).toBeInTheDocument();

    await user.click(playRate);
    expect(playRate).toHaveAttribute("aria-pressed", "false");
    expect(within(screen.getByTestId(statsTestid.cardsTable)).queryByRole("columnheader", { name: /Play rate/i })).toBeNull();
    await user.click(playRate);
    expect(within(screen.getByTestId(statsTestid.cardsTable)).getByRole("columnheader", { name: /Play rate/i })).toBeInTheDocument();
  });

  it("R7324002 R3324003 a one-of choice is a Segmented, an on/off control a switch and a trait a chip, and none is a checkbox", async () => {
    asDev();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();

    expect(screen.queryByRole("checkbox")).toBeNull();
    const options = document.querySelector(".stats-options");
    expect(options).not.toBeNull();
    const row = options as HTMLElement;
    // R7324000: Sort, View and Advanced in the row; the rest in Advanced.
    expect(row).toContainElement(screen.getByRole("group", { name: "View" }));
    expect(row).toContainElement(screen.getByTestId(statsTestid.sortSelect));
    expect(row).toContainElement(screen.getByTestId(statsTestid.advancedToggle));
    const advanced = screen.getByTestId(statsTestid.advancedPanel);
    for (const name of ["Face", "Columns"]) expect(advanced).toContainElement(screen.getByRole("group", { name }));
    // A one-of choice: the shared Segmented (#3222), a pressed one in its selected skin.
    for (const id of [statsTestid.viewTable, statsTestid.viewGrid, statsTestid.faceAll, statsTestid.faceNormal, statsTestid.faceRadiant]) {
      const control = screen.getByTestId(id);
      expect(control.tagName).toBe("BUTTON");
      expect(control).toHaveClass("segmented__item");
      expect(control.closest(".segmented")).toHaveClass("stats-segmented");
      expect(control.classList.contains("segmented__item--selected")).toBe(control.getAttribute("aria-pressed") === "true");
    }
    // An on/off control: a switch, never a segment.
    for (const id of [
      statsTestid.rangesToggle,
      statsTestid.plainTextToggle,
      statsTestid.columnGames,
      statsTestid.columnDecisiveness,
      statsTestid.columnWinRate,
      statsTestid.columnPlayRate,
    ]) {
      const control = screen.getByTestId(id);
      expect(advanced).toContainElement(control);
      expect(control.tagName).toBe("BUTTON");
      expect(control).toHaveClass("stats-switch");
      expect(control).not.toHaveClass("segmented__item");
      expect(control).toHaveAttribute("aria-pressed");
      expect(control.firstElementChild).toHaveClass("stats-switch__track");
    }
    // A trait is a filter chip.
    for (const chip of screen.getAllByTestId(statsTestid.traitToggle)) expect(chip).toHaveClass("stats-chip");
    // The sort direction is a plain button with the secondary role (buttons.css), not a link.
    expect(screen.getByTestId(statsTestid.sortDir)).not.toHaveClass("link-button");
    // The view tabs are a tablist's tabs.
    for (const tab of screen.getAllByRole("tab")) expect(tab).not.toHaveClass("segmented__item");
  });
});

describe("R377 public statistics match type", () => {
  beforeEach(() => {
    asDev();
  });

  function cardsCalls(): URL[] {
    return vi
      .mocked(fetch)
      .mock.calls.map(([input]) => new URL(String(input), window.location.origin))
      .filter((url) => url.pathname === "/api/stats/cards");
  }

  it("R377 R2777001 R2777004 mode picker opens on All modes, offers Constructed and each match type, asks the server for each match type and keeps any other in the URL", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    await openAdvanced();
    const select = screen.getByTestId(statsTestid.modeSelect) as HTMLSelectElement;
    expect(select).toHaveValue("all");
    expect([...select.options].map((option) => option.textContent)).toEqual([
      "All modes",
      "Constructed",
      "All random",
      "Best of 1",
      "Conquest",
    ]);
    expect(cardsCalls().length).toBeGreaterThan(0);
    expect(cardsCalls().every((url) => url.searchParams.get("mode") === "all")).toBe(true);
    expect(window.location.search).not.toContain("mode=");

    await user.selectOptions(select, "bo1");
    await waitFor(() => expect(cardsCalls().some((url) => url.searchParams.get("mode") === "bo1")).toBe(true));
    expect(window.location.search).toContain("mode=bo1");

    await user.selectOptions(select, "random");
    await waitFor(() =>
      expect(cardsCalls().some((url) => url.searchParams.get("mode") === "random")).toBe(true),
    );
    expect(window.location.search).toContain("mode=random");

    vi.mocked(fetch).mockClear();
    await user.selectOptions(select, "constructed");
    await waitFor(() => expect(cardsCalls().length).toBeGreaterThan(0));
    expect(cardsCalls().every((url) => url.searchParams.get("mode") === "constructed")).toBe(true);
    expect(window.location.search).toContain("mode=constructed");

    // R3206000: the table of All modes was read a moment ago, inside the window; this asks for it after it.
    expireRead("dev-token", cardStatsPath({ mode: "all" }));
    vi.mocked(fetch).mockClear();
    await user.selectOptions(select, "all");
    await waitFor(() => expect(cardsCalls().length).toBeGreaterThan(0));
    expect(cardsCalls().every((url) => url.searchParams.get("mode") === "all")).toBe(true);
    expect(window.location.search).not.toContain("mode=");
  });

  it("R2777004 an address's mode=all, or a mode the page does not offer, reads every mode", async () => {
    for (const address of ["/stats?mode=all", "/stats?mode=nonsense"]) {
      at(address);
      const { unmount } = render(<StatsRoute />);

      expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
      await openAdvanced();
      expect(screen.getByTestId(statsTestid.modeSelect)).toHaveValue("all");
      await waitFor(() => expect(cardsCalls().some((url) => url.searchParams.get("mode") === "all")).toBe(true));
      expect(cardsCalls().some((url) => url.searchParams.get("mode") === "constructed")).toBe(false);
      unmount();
    }
  });

  it("R2777000 lists the cards by their adjusted win rate, shown to a tenth of a point, a card below the floor last with none shown", async () => {
    const user = userEvent.setup();
    const cards = MOCK_CARD_STATS_PROVISIONAL.cards.map((card) =>
      // Aqua Warden wins less than Spark Pup but lifts its decks more: the adjusted rate puts it first.
      card.id === "core-003" ? { ...card, adjustedWinRate: 0.5612 } : card,
    );
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards }), { status: 200 }))),
    );
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const header = within(table).getByRole("columnheader", { name: /Adjusted/ });
    expect(header).toHaveAttribute("aria-sort", "descending");
    const order = (): (string | null)[] =>
      [...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"));
    expect(order()).toEqual(["core-003", "core-001", "core-002"]);
    const adjusted = within(table).getAllByTestId(statsTestid.adjustedCell).map((cell) => cell.textContent);
    expect(adjusted).toEqual(["56.1%", "53.4%", "—"]);

    // The raw win rate is still a column, and sorting by it puts Spark Pup back on top.
    await user.click(within(table).getByRole("columnheader", { name: /^Win rate/ }));
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);
  });

  /** R4552001: the provisional fixture with each card's decisiveness and the typical deck card's. */
  function stubDecisiveness(): void {
    const swing: Record<string, number> = { "core-001": 0.142, "core-002": 0.3, "core-003": 0.2 };
    const cards = MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({ ...card, decisiveness: swing[card.id] }));
    const tiers = { center: 0.02, spread: 0.034, cards: 412, bandLow: 0.45, bandHigh: 0.55, decisiveness: 0.137 };
    vi.stubGlobal(
      "fetch",
      vi.fn(() =>
        Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards, tiers }), { status: 200 })),
      ),
    );
  }

  it("R4552001 Decisiveness shows ±X.X% after Adjusted and before Win rate", async () => {
    stubDecisiveness();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const heads = within(table).getAllByRole("columnheader").map((th) => th.textContent?.replace(/[↑↓]/g, "").trim());
    expect(heads.indexOf("Decisiveness")).toBe(heads.indexOf("Adjusted") + 1);
    expect(heads.indexOf("Win rate")).toBe(heads.indexOf("Decisiveness") + 1);
    const cells = within(table).getAllByTestId(statsTestid.decisivenessCell);
    expect(cells.map((cell) => cell.textContent)).toEqual(["±14.2%", "±20.0%", "not enough games"]);
  });

  it("R4552001 Decisiveness sorts highest first and reads not enough games below the floor", async () => {
    const user = userEvent.setup();
    stubDecisiveness();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const order = (): (string | null)[] =>
      [...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"));
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
    await user.selectOptions(screen.getByTestId(statsTestid.sortSelect), "decisiveness");
    const header = within(table).getByRole("columnheader", { name: /^Decisiveness/ });
    expect(header).toHaveAttribute("aria-sort", "descending");
    // Lava Hound swings most but is below the floor: last, reading "not enough games".
    expect(order()).toEqual(["core-003", "core-001", "core-002"]);
    expect(within(table).getAllByTestId(statsTestid.decisivenessCell).map((cell) => cell.textContent)).toEqual([
      "±20.0%",
      "±14.2%",
      "not enough games",
    ]);
    await user.click(header);
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);
  });

  it("R4552001 the Decisiveness header names the typical card", async () => {
    stubDecisiveness();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const title = within(table).getByRole("columnheader", { name: /^Decisiveness/ }).getAttribute("title") ?? "";
    expect(title).toContain("±");
    expect(title).toContain("not a margin of error");
    expect(title).toContain("A typical card: ±13.7%.");
  });

  it("R4552001 the grid shows Decisiveness after Adjusted", async () => {
    const user = userEvent.setup();
    stubDecisiveness();
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const item = grid.querySelector<HTMLElement>('[data-card-id="core-001"]')!;
    const labels = [...item.querySelectorAll("dt")].map((dt) => dt.textContent);
    expect(labels.indexOf("Decisiveness")).toBe(labels.indexOf("Adjusted") + 1);
    const value = [...item.querySelectorAll("dt")].find((dt) => dt.textContent === "Decisiveness")!.nextElementSibling;
    expect(value?.textContent).toBe("±14.2%");
  });

  it("R4552003 no Swing or Board swing is rendered", async () => {
    const user = userEvent.setup();
    stubDecisiveness();
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    // R7840000: the legend prints the Decisiveness sentence, which says "± is the swing itself, not a margin of error";
    // that is the sentence R4552003 names, not a Swing column or figure, so the page is read without the legend.
    const legend = screen.getByTestId(statsTestid.cardsLegend);
    expect(legend.textContent).toMatch(/± is the swing itself, not a margin of error/);
    expect(document.body.textContent!.replace(legend.textContent!, "")).not.toMatch(/swing/i);
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    await screen.findByTestId(statsTestid.cardsGrid);
    expect(document.body.textContent).not.toMatch(/swing/i);
  });

  it("R3022000 R4155000 shows each enough-games card's tier and sorts by tier with S first, with no tiers note", async () => {
    const user = userEvent.setup();
    const tiered: Record<string, object> = {
      // Above the band and sure of it, though Aqua Warden's rate is higher: its range still reaches 50%.
      "core-001": { adjustedWinRate: 0.556, tier: "S" },
      "core-003": { adjustedWinRate: 0.5612, tier: "A" },
      // Below the floor: the server's tier is not shown, as its rate is not.
      "core-002": { tier: "F" },
    };
    const cards = MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({ ...card, ...tiered[card.id] }));
    const tiers = { center: 0.021, spread: 0.034, cards: 412, bandLow: 0.45, bandHigh: 0.55 };
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards, tiers }), { status: 200 }))),
    );
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const order = (): (string | null)[] =>
      [...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"));
    const shownTiers = (): (string | null)[] =>
      within(table).getAllByTestId(statsTestid.tierCell).map((cell) => cell.textContent);
    // The default order is still the adjusted rate's.
    expect(order()).toEqual(["core-003", "core-001", "core-002"]);
    expect(shownTiers()).toEqual(["A", "S", "—"]);

    // By tier, S first; ascending puts it last of the cards with a tier, and a card without one stays last.
    const header = within(table).getByRole("columnheader", { name: /^Tier/ });
    await user.click(header);
    expect(header).toHaveAttribute("aria-sort", "descending");
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);
    expect(window.location.search).toContain("sort=tier");
    await user.click(header);
    expect(order()).toEqual(["core-003", "core-001", "core-002"]);

    // R4155000: no tiers note; the tiers show in the table alone.
    expect(screen.queryByText(/nerf candidate/)).toBeNull();
    expect(screen.queryByText(/Read against .* cards/)).toBeNull();

    // The grid shows the tier too.
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const item = (id: string): HTMLElement => grid.querySelector<HTMLElement>(`[data-card-id="${id}"]`)!;
    expect(within(item("core-001")).getByTestId(statsTestid.tierCell)).toHaveTextContent("S");
    expect(within(item("core-002")).getByTestId(statsTestid.tierCell)).toHaveTextContent("—");
  });

  it("R3070000 R4155000 a field naming the average deck's win rate shows no note saying so", async () => {
    const tiers = { center: 0.02, spread: 0.034, cards: 412, baseline: 0.4875, bandLow: 0.45, bandHigh: 0.55 };
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, tiers }), { status: 200 }))),
    );
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.queryByText(/almost never left undrawn/)).toBeNull();
    expect(screen.queryByText(/nerf candidate/)).toBeNull();
  });

  it("R3022000 R4155000 a field too small to measure shows no note either, and a server without tiers shows none", async () => {
    const tiers = { center: 0, spread: 0.05, cards: 0, bandLow: 0.45, bandHigh: 0.55 };
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, tiers }), { status: 200 }))),
    );
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.queryByText(/Too few cards have enough games/)).toBeNull();
    expect(screen.queryByText(/nerf candidate/)).toBeNull();
    cleanup();
    // R3206000: another server, another visit: nothing the first one kept is fresh for it.
    clearReadCache();

    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }))),
    );
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(within(table).getAllByTestId(statsTestid.tierCell).map((cell) => cell.textContent)).toEqual(["—", "—", "—"]);
    expect(screen.queryByText(/nerf candidate/)).toBeNull();
  });

  it("R3184001 with the ranges shown a tier shows how much of the card's range is in it, and a tier's cards sort by it", async () => {
    const user = userEvent.setup();
    const tiers = { center: 0, spread: 0.034, cards: 412, bandLow: 0.45, bandHigh: 0.55 };
    const fitted: Record<string, object> = {
      // Both B (50% to 52.5%): Spark Pup's 48% to 54% is 42% in it, Aqua Warden's 49.5% to 51.5% 75%.
      "core-001": { adjustedWinRate: 0.51, adjustedLow: 0.48, adjustedHigh: 0.54, tier: "B" },
      "core-003": { adjustedWinRate: 0.505, adjustedLow: 0.495, adjustedHigh: 0.515, tier: "B" },
      // Below the floor: no fit, as no tier.
      "core-002": { adjustedLow: 0.4, adjustedHigh: 0.6, tier: "B" },
    };
    const serve = (cards: object[]): void => {
      vi.stubGlobal(
        "fetch",
        vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards, tiers }), { status: 200 }))),
      );
    };
    serve(MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({ ...card, ...fitted[card.id] })));
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const order = (): (string | null)[] =>
      [...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"));
    const row = (id: string): HTMLElement => table.querySelector<HTMLElement>(`tbody tr[data-card-id="${id}"]`)!;
    // The adjusted rate puts Spark Pup first; by tier, the fit puts Aqua Warden first, ranges shown or not.
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);
    expect(screen.queryAllByTestId(statsTestid.tierFit)).toHaveLength(0);
    const header = within(table).getByRole("columnheader", { name: /^Tier/ });
    await user.click(header);
    expect(order()).toEqual(["core-003", "core-001", "core-002"]);
    await user.click(header);
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);

    await user.click(screen.getByTestId(statsTestid.rangesToggle));
    expect(within(row("core-001")).getByTestId(statsTestid.tierFit)).toHaveTextContent("42%");
    expect(within(row("core-003")).getByTestId(statsTestid.tierFit)).toHaveTextContent("75%");
    expect(within(row("core-002")).queryByTestId(statsTestid.tierFit)).toBeNull();
    // R4155000: the fit shows under the tier, with no line saying what it means.
    expect(screen.queryByText(/how much of the card's Adjusted range/)).toBeNull();

    // The grid shows it under the tier too.
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const item = (id: string): HTMLElement => grid.querySelector<HTMLElement>(`[data-card-id="${id}"]`)!;
    expect(within(item("core-003")).getByTestId(statsTestid.tierFit)).toHaveTextContent("75%");
    expect(within(item("core-002")).queryByTestId(statsTestid.tierFit)).toBeNull();
    cleanup();
    // R3206000: another server, another visit: nothing the first one kept is fresh for it.
    clearReadCache();
    asDev();

    // A card of the tier with no range shows none and sorts after those with one, either way.
    serve(
      MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({
        ...card,
        ...fitted[card.id],
        ...(card.id === "core-001" ? { adjustedLow: null, adjustedHigh: null } : {}),
      })),
    );
    at("/stats?sort=tier&ranges=1");
    render(<StatsRoute />);
    const again = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const orderAgain = (): (string | null)[] =>
      [...again.querySelectorAll("tbody tr")].map((tr) => tr.getAttribute("data-card-id"));
    expect(orderAgain()).toEqual(["core-003", "core-001", "core-002"]);
    expect(within(again).getAllByTestId(statsTestid.tierFit).map((fit) => fit.textContent)).toEqual(["75%"]);
    await user.click(within(again).getByRole("columnheader", { name: /^Tier/ }));
    expect(orderAgain()).toEqual(["core-003", "core-001", "core-002"]);
  });

  it("R2895000 R4155000 Show 95% ranges puts each enough-games card's Win rate and Adjusted ranges under them, in the table and the grid, with no line saying what a range means", async () => {
    const user = userEvent.setup();
    const ranges: Record<string, object> = {
      "core-001": { winRateLow: 0.462, winRateHigh: 0.722, adjustedLow: 0.4452, adjustedHigh: 0.6228 },
      // Below the floor: the server's ranges are not shown, as its rates are not.
      "core-002": { winRateLow: 0.6, winRateHigh: 0.98, adjustedLow: 0.4, adjustedHigh: 0.59 },
      // No adjusted range from the server: none shown beside its win rate's.
      "core-003": { winRateLow: 0.33, winRateHigh: 0.67, adjustedLow: null, adjustedHigh: null },
    };
    const cards = MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({ ...card, ...ranges[card.id] }));
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards }), { status: 200 }))),
    );
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const toggle = screen.getByTestId(statsTestid.rangesToggle);
    // Off by default: no range and no note.
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryAllByTestId(statsTestid.adjustedRange)).toHaveLength(0);
    expect(screen.queryAllByTestId(statsTestid.winRateRange)).toHaveLength(0);
    expect(screen.queryByText(/true rate most likely/)).toBeNull();

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(window.location.search).toContain("ranges=1");
    const row = (id: string): HTMLElement => table.querySelector<HTMLElement>(`tbody tr[data-card-id="${id}"]`)!;
    const shown = (scope: HTMLElement, testid: string): (string | null)[] =>
      within(scope).queryAllByTestId(testid).map((range) => range.textContent);
    // Adjusted to a tenth of a point, Win rate to a whole point.
    expect(shown(row("core-001"), statsTestid.adjustedRange)).toEqual(["44.5–62.3%"]);
    expect(shown(row("core-001"), statsTestid.winRateRange)).toEqual(["46–72%"]);
    expect(shown(row("core-002"), statsTestid.adjustedRange)).toEqual([]);
    expect(shown(row("core-002"), statsTestid.winRateRange)).toEqual([]);
    expect(shown(row("core-003"), statsTestid.adjustedRange)).toEqual([]);
    expect(shown(row("core-003"), statsTestid.winRateRange)).toEqual(["33–67%"]);
    // R4155000: the ranges show with no line saying what they mean.
    expect(screen.queryByText(/true rate most likely/)).toBeNull();

    // The grid shows them too.
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const item = (id: string): HTMLElement => grid.querySelector<HTMLElement>(`[data-card-id="${id}"]`)!;
    expect(shown(item("core-001"), statsTestid.adjustedRange)).toEqual(["44.5–62.3%"]);
    expect(shown(item("core-001"), statsTestid.winRateRange)).toEqual(["46–72%"]);
    expect(shown(item("core-002"), statsTestid.winRateRange)).toEqual([]);

    // Off again: gone.
    await user.click(screen.getByTestId(statsTestid.rangesToggle));
    expect(screen.queryAllByTestId(statsTestid.adjustedRange)).toHaveLength(0);
    expect(screen.queryAllByTestId(statsTestid.winRateRange)).toHaveLength(0);
    expect(screen.queryByText(/true rate most likely/)).toBeNull();
  });

  it("R4084000 the bar sits in the Adjusted cell sized by the adjusted rate, the Win rate cell keeps its text and range, and no bar shows below the floor or without an adjusted rate", async () => {
    const user = userEvent.setup();
    const cards = MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => {
      if (card.id === "core-001") {
        return { ...card, winRateLow: 0.462, winRateHigh: 0.722, adjustedLow: 0.4452, adjustedHigh: 0.6228 };
      }
      if (card.id === "core-003") {
        return { ...card, adjustedWinRate: null };
      }
      return card;
    });
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards }), { status: 200 }))),
    );
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const row = (id: string): HTMLElement => table.querySelector<HTMLElement>(`tbody tr[data-card-id="${id}"]`)!;
    const adjustedCell = (id: string): HTMLElement => within(row(id)).getByTestId(statsTestid.adjustedCell);

    // Card A: the bar lives in the Adjusted cell, sized by the adjusted rate, while Win rate reads the raw rate.
    expect(adjustedCell("core-001").textContent).toContain("53.4%");
    const bar = adjustedCell("core-001").querySelector(".stats-confidence-bar");
    expect(bar).not.toBeNull();
    expect(bar!.querySelector(".stats-confidence-fill")).toHaveStyle({ width: "53%" });
    const winRateA = row("core-001").querySelector(".stats-td--winrate")!;
    expect(winRateA.textContent).toContain("60%");
    expect(winRateA.querySelector(".stats-confidence-bar")).toBeNull();

    // Ranges on: both figures keep their ranges.
    await user.click(screen.getByTestId(statsTestid.rangesToggle));
    const shown = (scope: HTMLElement, testid: string): (string | null)[] =>
      within(scope).queryAllByTestId(testid).map((range) => range.textContent);
    expect(shown(row("core-001"), statsTestid.adjustedRange)).toEqual(["44.5–62.3%"]);
    expect(shown(row("core-001"), statsTestid.winRateRange)).toEqual(["46–72%"]);

    // Below the floor and without an adjusted rate: "—" and no bar anywhere in the row.
    expect(adjustedCell("core-002").textContent).toBe("—");
    expect(row("core-002").querySelector(".stats-confidence-bar")).toBeNull();
    expect(adjustedCell("core-003").textContent).toBe("—");
    expect(row("core-003").querySelector(".stats-confidence-bar")).toBeNull();
  });

  it("R377 stats page starts with the mode the URL names", async () => {
    at("/stats?mode=bo3");
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.modeSelect)).toHaveValue("bo3");
    await waitFor(() => expect(cardsCalls().some((url) => url.searchParams.get("mode") === "bo3")).toBe(true));
  });

  it("R377 drill-down carries the selected mode", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    await openAdvanced();
    await user.selectOptions(screen.getByTestId(statsTestid.modeSelect), "bo1");
    await waitFor(() => expect(cardsCalls().some((url) => url.searchParams.get("mode") === "bo1")).toBe(true));

    await user.click(screen.getByText("Spark Pup"));
    await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await waitFor(() =>
      expect(
        vi
          .mocked(fetch)
          .mock.calls.map(([input]) => new URL(String(input), window.location.origin))
          .some(
            (url) =>
              url.pathname === "/api/stats/cards/core-001" && url.searchParams.get("mode") === "bo1",
          ),
      ).toBe(true),
    );
  });

  it("R377 a mode with no games shows not enough games instead of a percentage", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    await openAdvanced();
    expect(screen.getByText("60%")).toBeInTheDocument();

    await user.selectOptions(screen.getByTestId(statsTestid.modeSelect), "random");
    await waitFor(() => expect(screen.getAllByText("not enough games").length).toBeGreaterThan(0));
    expect(screen.queryByText("60%")).not.toBeInTheDocument();
    expect(screen.queryByText("50%")).not.toBeInTheDocument();
  });
});

describe("card statistics requests", () => {
  it("R5186000 a Cards read that finds no answer in time while the server reports a load asks again behind the bar", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let reads = 0;
    let answerRead: (() => void) | undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/loading") {
          const load: StatsLoading = { loading: true, step: 2, steps: 3, elapsedMs: 40_000, expectedMs: null, loadedAgoMs: null };
          return Promise.resolve(new Response(JSON.stringify(load), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        reads += 1;
        // The first read finds no answer in time; the one asked again waits until the test answers it.
        if (reads === 1) return Promise.reject(new TypeError("Failed to fetch"));
        return new Promise<Response>((resolve) => {
          answerRead = () => resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
        });
      }),
    );
    render(<StatsRoute />);

    await vi.waitFor(() => expect(reads).toBe(2), SLOW);
    await waitOn(STATS_LOADING_AFTER_MS + STATS_LOADING_TICK_MS);
    expect(screen.getByRole("progressbar")).toBeInTheDocument();
    await vi.waitFor(() => expect(screen.getByText(/^Step 2 of 3: Loading the card totals · /u)).toBeInTheDocument(), SLOW);
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();

    await act(async () => {
      answerRead?.();
    });
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();
  });

  it("R5219000 the bar draws no less after the Cards tab is left and opened again while the read waits", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    await vi.waitFor(() => expect(held).toHaveLength(1), SLOW);
    await waitOn(STATS_LOADING_AFTER_MS + 5 * STATS_LOADING_TICK_MS);
    const before = barDrawn();
    fireEvent.click(screen.getByTestId(statsTestid.tabSets));
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    await waitOn(2 * STATS_LOADING_POLL_MS);
    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    await waitOn(0);
    expect(barDrawn()).toBeGreaterThanOrEqual(before);

    await act(async () => {
      held[0]!.answer(MOCK_CARD_STATS_PROVISIONAL);
    });
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("R5481000 the Last updated chip asks the loading route on its own, after the bar has left, until a load ends with an age", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let load: StatsLoading = { loading: true, step: 2, steps: 3, elapsedMs: 40_000, expectedMs: null, loadedAgoMs: null };
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    const fetched = vi.mocked(fetch).getMockImplementation();
    vi.mocked(fetch).mockImplementation((input, init) =>
      new URL(String(input), window.location.origin).pathname === "/api/stats/loading"
        ? Promise.resolve(new Response(JSON.stringify(load), { status: 200 }))
        : fetched!(input, init),
    );
    render(<StatsRoute />);
    await vi.waitFor(() => expect(held).toHaveLength(1), SLOW);
    await waitOn(STATS_LOADING_AFTER_MS + STATS_LOADING_TICK_MS);
    expect(screen.getByRole("progressbar")).toBeInTheDocument();
    await act(async () => {
      held[0]!.answer(MOCK_CARD_STATS_PROVISIONAL);
    });
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();

    const asked = requested("/api/stats/loading").length;
    await waitOn(2 * STATS_LOADING_POLL_MS);
    expect(requested("/api/stats/loading").length).toBeGreaterThan(asked);
    load = { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: null, loadedAgoMs: 0 };
    await waitOn(STATS_LOADING_POLL_MS);
    const settled = requested("/api/stats/loading").length;
    await waitOn(2 * STATS_LOADING_POLL_MS);
    expect(requested("/api/stats/loading")).toHaveLength(settled);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toBeInTheDocument();
  });

  it("a filter changed while the table loads ends on the newer figures, never on the canceled request's failure", async () => {
    asDev();
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await openAdvanced();
    fireEvent.change(screen.getByTestId(statsTestid.modeSelect), { target: { value: "bo1" } });
    await waitFor(() => expect(held).toHaveLength(2), SLOW);
    expect(held[0]!.signal?.aborted).toBe(true);
    expect(held[1]!.url.searchParams.get("mode")).toBe("bo1");

    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    expect(screen.getByText("Loading card statistics…")).toBeInTheDocument();
    expectSkeleton(screen.getByText("Loading card statistics…"), "table");
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();

    await act(async () => {
      held[1]!.answer(MOCK_KEYWORD_CARDS);
    });
    expect(await screen.findByText("Midrange Menace", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();
  });

  it("the table's Retry asks again, and a filter changed while the retry loads cancels it", async () => {
    asDev();
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await act(async () => {
      held[0]!.answer({}, 500);
    });
    expect(await screen.findByText("The card statistics didn't load.", undefined, SLOW)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(held).toHaveLength(2), SLOW);
    await openAdvanced();
    fireEvent.change(screen.getByTestId(statsTestid.modeSelect), { target: { value: "bo1" } });
    await waitFor(() => expect(held).toHaveLength(3), SLOW);
    expect(held[1]!.signal?.aborted).toBe(true);

    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    await act(async () => {
      held[2]!.answer(MOCK_KEYWORD_CARDS);
    });
    expect(await screen.findByText("Midrange Menace", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();
  });

  it("a card's details opened while another's load end on that card's, never Details unavailable", async () => {
    const held = holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    fireEvent.click(screen.getByText("Aqua Warden"));
    await waitFor(() => expect(held).toHaveLength(2), SLOW);
    expect(held[1]!.url.pathname).toBe("/api/stats/cards/core-003");
    expect(held[0]!.signal?.aborted).toBe(true);

    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    const modal = screen.getByTestId(statsTestid.drillDownModal);
    expect(within(modal).getByText("Loading this card's details…")).toBeInTheDocument();
    expectSkeleton(within(modal).getByText("Loading this card's details…"), "rows");
    expect(within(modal).queryByText(DETAILS_MISSING)).not.toBeInTheDocument();

    await act(async () => {
      held[1]!.answer({
        ...MOCK_DRILL_DOWN,
        card: { id: "core-003", name: "Aqua Warden", cost: 2, rarity: "Common" },
        byTurn: [{ turn: 7, games: 12, winRate: 0.5 }],
      });
    });
    expect(await within(modal).findByText("Turn 7:", undefined, SLOW)).toBeInTheDocument();
    expect(within(modal).queryByText(DETAILS_MISSING)).not.toBeInTheDocument();
  });

  it("a drill-down row says 1 game at one game, 2 games at two and 1,200 games grouped, on the patch, turn and co-played lists", async () => {
    const body = (games: number) => ({
      ...MOCK_DRILL_DOWN,
      patches: [{ patch: "0.1.0", games, winRate: 0.5 }],
      byTurn: [{ turn: 4, games, winRate: 0.5 }],
      coPlayed: [{ id: "core-002", name: "Lava Hound", games, winRate: 0.5 }],
    });
    for (const [games, text] of [
      [1, "(1 game)"],
      [2, "(2 games)"],
      [1200, `(${formatNumber(1200)} games)`],
    ] as const) {
      vi.stubGlobal(
        "fetch",
        vi.fn((input: RequestInfo | URL) => {
          const url = new URL(String(input), window.location.origin);
          const answer = url.pathname === "/api/stats/cards/core-001" ? body(games) : MOCK_CARD_STATS_PROVISIONAL;
          return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
        }),
      );
      const { unmount } = render(<StatsRoute />);
      await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
      fireEvent.click(screen.getByText("Spark Pup"));
      const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
      await within(modal).findByText("Win rate by patch", undefined, SLOW);
      const rows = [...modal.querySelectorAll(".stats-drilldown-item")].filter((row) => /^(Patch|Turn) |Lava Hound/.test(row.textContent ?? ""));
      expect(rows).toHaveLength(3);
      for (const row of rows) expect(row.textContent).toContain(text);
      unmount();
      cleanup();
    }
  });

  it("#7061 the drill-down's per-turn label prints the turn in the reader's digits", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const drillDown = { ...MOCK_DRILL_DOWN, byTurn: [{ turn: 7, games: 12, winRate: 0.5 }] };
        const answer = url.pathname === "/api/stats/cards/core-001" ? drillDown : MOCK_CARD_STATS_PROVISIONAL;
        return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
      }),
    );
    const restore = writeArabicDigits();
    try {
      render(<StatsRoute />);
      await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
      fireEvent.click(screen.getByText("Spark Pup"));
      const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
      expect(await within(modal).findByText(`Turn ${arabicDigits(7)}:`, undefined, SLOW)).toBeInTheDocument();
    } finally {
      restore();
    }
  });

  it("a card's details that fail to load offer Retry, which asks again", async () => {
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/cards/core-001") {
          asked += 1;
          const body = asked === 1 ? {} : MOCK_DRILL_DOWN;
          return Promise.resolve(new Response(JSON.stringify(body), { status: asked === 1 ? 500 : 200 }));
        }
        return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
      }),
    );
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    expect(await within(modal).findByText("This card's details didn't load.", undefined, SLOW)).toBeInTheDocument();

    fireEvent.click(within(modal).getByText("Try again"));
    expect(await within(modal).findByText("Win rate by patch", undefined, SLOW)).toBeInTheDocument();
    expect(asked).toBe(2);
  });

});

describe("the card drill-down dialog", () => {
  it("is a modal dialog assistive tech can find, named by its title", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));

    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(dialog).toBe(screen.getByTestId(statsTestid.drillDownModal));
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog).toHaveAccessibleName();
    expect(dialog.closest('[aria-hidden="true"]')).toBeNull();
  });

  it("takes the focus to Close when it opens, and Escape closes it and gives the focus back to the grid card that opened it", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const card = within(screen.getByTestId(statsTestid.cardsGrid)).getByRole("button", { name: "Spark Pup" });

    // A click that leaves the focus where it was, as a click on a button does in Safari.
    fireEvent.click(card);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.drillDownClose)).toHaveFocus();

    press("Escape");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(card).toHaveFocus();
  });

  it("closes on a click on the scrim, never on one inside it, and on Close, each time giving the focus back to the table row", async () => {
    const { container } = render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const row = screen.getByText("Spark Pup").closest("tr");
    if (row === null) throw new Error("no row");

    fireEvent.keyDown(row, { key: "Enter" });
    fireEvent.click(screen.getByRole("dialog"));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    const scrim = container.querySelector(".dialog-scrim");
    if (scrim === null) throw new Error("no scrim");
    fireEvent.click(scrim);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(row).toHaveFocus();

    fireEvent.click(row);
    expect(screen.getByTestId(statsTestid.drillDownClose)).toHaveFocus();
    fireEvent.click(screen.getByTestId(statsTestid.drillDownClose));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(row).toHaveFocus();
  });

  it("keeps Tab and Shift+Tab between Close, the face's controls and Retry, and brings them back inside from the page behind", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/cards/core-001") {
          return Promise.resolve(new Response("{}", { status: 500 }));
        }
        return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
      }),
    );
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    const dialog = screen.getByRole("dialog");
    const retry = await within(dialog).findByRole("button", { name: "Try again" }, SLOW);
    const close = screen.getByTestId(statsTestid.drillDownClose);
    const radiant = screen.getByTestId(statsTestid.drillDownRadiantToggle);
    // R4676001: Extended statistics stands beside Show Radiant.
    const extended = screen.getByTestId(statsTestid.extendedToggle);
    const almanac = screen.getByTestId(statsTestid.drillDownAlmanac);
    // R3939000: Show card text stands below View in the Almanac.
    const cardText = within(dialog).getByTestId(cardTextTestid.dialog);
    // R3011000: no art buttons come before Show Radiant: the drill-down offers no art choice.
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
    expect(close).toHaveFocus();

    for (const next of [radiant, extended, almanac, cardText, retry, close]) {
      press("Tab");
      expect(next).toHaveFocus();
    }
    for (const previous of [retry, cardText, almanac, extended, radiant, close]) {
      press("Tab", { shiftKey: true });
      expect(previous).toHaveFocus();
    }

    // R3221000: from the page behind, Tab comes back in on the first stop and Shift+Tab on the last, the ✕.
    const behind = screen.getByTestId(statsTestid.searchInput);
    behind.focus();
    press("Tab");
    expect(radiant).toHaveFocus();
    behind.focus();
    press("Tab", { shiftKey: true });
    expect(close).toHaveFocus();
  });

  it("R2127000 Back closes the breakdown, gives the focus back to its row and keeps /stats with its tab and filters, a filter changed while it was open among them; with none open Back leaves", async () => {
    at("/decks");
    window.history.pushState(null, "", "/stats?set=core");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const row = screen.getByText("Spark Pup").closest("tr");
    if (row === null) throw new Error("no row");

    fireEvent.click(row);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(new URLSearchParams(window.location.search).get("card")).toBe("core-001");
    // A filter changed under the open breakdown replaces the address, over the entry Back is held by.
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "Spark" } });
    expect(new URLSearchParams(window.location.search).get("search")).toBe("Spark");

    await pressBack();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(row).toHaveFocus();
    expect(window.location.pathname).toBe(paths.stats);
    const params = new URLSearchParams(window.location.search);
    expect(params.get("set")).toBe("core");
    expect(params.get("search")).toBe("Spark");
    expect(params.has("card")).toBe(false);
    expect(screen.getByTestId(statsTestid.cardsTable)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.searchInput)).toHaveValue("Spark");

    // With none open, Back leaves the page as it did.
    await pressBack();
    expect(window.location.pathname).toBe("/decks");
  });

  it("R2127000 with the breakdown closed by its Close, one Back still leaves /stats", async () => {
    at("/decks");
    window.history.pushState(null, "", "/stats");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    fireEvent.click(screen.getByText("Spark Pup"));
    fireEvent.click(screen.getByTestId(statsTestid.drillDownClose));
    expect(screen.queryByRole("dialog")).toBeNull();

    await pressBack();
    expect(window.location.pathname).toBe("/decks");
  });
});

describe("the drill-down's card preview", () => {
  // jsdom lays nothing out, so the stylesheet is read: the face is `height: 100%` (cards.css), and a
  // preview stretched to the details column beside it drew the card tall and thin.
  it("keeps the face at 5:7 however long the details column runs", () => {
    const css = readFileSync(resolve(HERE, "stats.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const body = /\.stats-drilldown-body\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(body).toMatch(/align-items:\s*flex-start/);
    const preview = /\.stats-drilldown-card-preview\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(preview).toMatch(/aspect-ratio:\s*5\s*\/\s*7/);
  });

  it("stretches the details column to the body's width on a phone, so the loading skeleton draws its rows", () => {
    // In the phone's column the body centers its items, which shrank the details column to its
    // content and left the skeleton's rows (`width: 100%` of it) no room for their lines.
    const css = readFileSync(resolve(HERE, "stats.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const phone = /@media\s*\(max-width:\s*600px\)\s*\{([\s\S]*?)\n\}/.exec(css)?.[1] ?? "";
    const body = /\.stats-drilldown-body\s*\{([^}]*)\}/.exec(phone)?.[1] ?? "";
    expect(body).toMatch(/flex-direction:\s*column/);
    expect(body).toMatch(/align-items:\s*center/);
    const details = /\.stats-drilldown-details\s*\{([^}]*)\}/.exec(phone)?.[1] ?? "";
    expect(details).toMatch(/align-self:\s*stretch/);
  });

  it("shows the Radiant face beside the normal one on Show Radiant, and only the normal one again on a second press", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    const dialog = screen.getByRole("dialog");
    const toggle = screen.getByTestId(statsTestid.drillDownRadiantToggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(dialog.querySelectorAll(".cf")).toHaveLength(1);
    expect(dialog.querySelector('[data-radiant-face="true"]')).toBeNull();

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(dialog.querySelectorAll(".cf")).toHaveLength(2);
    const radiant = screen.getByTestId(statsTestid.drillDownRadiantFace);
    expect(radiant.querySelector('.cf[data-radiant-face="true"]')).not.toBeNull();
    expect(within(radiant).getByText("Radiant")).toBeInTheDocument();
    expect(within(dialog).getByText("Normal")).toBeInTheDocument();
    expect(dialog).toHaveAttribute("data-radiant", "true");

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByTestId(statsTestid.drillDownRadiantFace)).toBeNull();
    expect(dialog.querySelectorAll(".cf")).toHaveLength(1);
  });

  it("R3011000 a full-art card's breakdown prints the setting's still Epic, base and Radiant, and offers no art choice", async () => {
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-004");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    // The testid is gone with the picker, so the literal string stands in for the deleted constant.
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
    expect(dialog.querySelector(".stats-drilldown-faces .cf")?.getAttribute("data-full-art-tier")).toBe("Epic");

    fireEvent.click(screen.getByTestId(statsTestid.drillDownRadiantToggle));
    const faces = dialog.querySelectorAll(".stats-drilldown-faces .cf");
    expect(faces).toHaveLength(2);
    for (const each of faces) expect(each.getAttribute("data-full-art-tier")).toBe("Epic");
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();

    // A preview: no pick is written, since every write of one is sent to the account (R1834000).
    expect(readCardPicks("core-004").fullArt).toBeUndefined();
  });

  it("R3011000 with the Full-art cards setting off the breakdown prints the normal face, base and Radiant, and a token listed under a full-art card prints its parent's Epic", async () => {
    writeCardSettings({ fullArt: false });
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-004");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
    expect(dialog.querySelector(".stats-drilldown-faces .cf")?.hasAttribute("data-full-art")).toBe(false);

    fireEvent.click(screen.getByTestId(statsTestid.drillDownRadiantToggle));
    const faces = dialog.querySelectorAll(".stats-drilldown-faces .cf");
    expect(faces).toHaveLength(2);
    for (const each of faces) expect(each.hasAttribute("data-full-art")).toBe(false);

    // core-t-bread is listed under core-018, so it prints its parent's still Epic (R2655002) while the setting is on.
    cleanup();
    writeCardSettings({ fullArt: true });
    at("/stats?card=core-t-bread");
    render(<StatsRoute />);
    const tokenDialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
    expect(tokenDialog.querySelector(".stats-drilldown-faces .cf")?.getAttribute("data-full-art-tier")).toBe("Epic");
  });

  it("R3011000 a card without full art draws its breakdown as before", async () => {
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-003");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
    expect(dialog.querySelector(".stats-drilldown-faces .cf")).not.toBeNull();

    fireEvent.click(screen.getByTestId(statsTestid.drillDownRadiantToggle));
    expect(dialog.querySelectorAll(".stats-drilldown-faces .cf")).toHaveLength(2);
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
  });

  it("R2756000 the art choice stays retired: no breakdown offers art buttons", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    await screen.findByRole("dialog", undefined, SLOW);
    expect(screen.queryByTestId("stats-drill-down-art")).toBeNull();
  });

  it("R9231000 card links use the card's own address: the drill-down links the card and follows it in place", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    const link = screen.getByTestId(statsTestid.drillDownAlmanac);
    expect(link).toHaveAttribute("href", "/almanac/core-001");
    expect(link).toHaveAttribute("href", paths.almanacCard("core-001"));

    fireEvent.click(link);
    expect(`${window.location.pathname}${window.location.search}`).toBe("/almanac/core-001");
  });

  it("shows the tokens a card's text names, each a link to its detail in the Almanac, and no Tokens section for a card that names none", async () => {
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-015");
    render(<StatsRoute />);
    const tokens = await screen.findByTestId(statsTestid.drillDownTokens, undefined, SLOW);
    const rush = within(tokens).getByRole("link", { name: "View Rush Token in the Almanac" });
    expect(rush).toHaveAttribute("href", paths.almanacCard("core-t-rush"));
    expect(within(tokens).getAllByRole("link")).toHaveLength(1);
    expect(rush.querySelector(".cf")).not.toBeNull();

    // Two tokens named, and a card that names only itself shows none.
    cleanup();
    at("/stats?card=core-098");
    render(<StatsRoute />);
    const two = await screen.findByTestId(statsTestid.drillDownTokens, undefined, SLOW);
    expect(within(two).getAllByRole("link").length).toBeGreaterThanOrEqual(2);

    cleanup();
    at("/stats?card=core-003");
    render(<StatsRoute />);
    await screen.findByRole("dialog", undefined, SLOW);
    expect(screen.queryByTestId(statsTestid.drillDownTokens)).toBeNull();
  });
});

describe("R1966000 the Sets tab", () => {
  function row(id: string, name: string, set: string, wins: number, games: number) {
    return {
      ...MOCK_CARD_STATS_PROVISIONAL.cards[0]!,
      id,
      name,
      set,
      games,
      winRate: wins / games,
      hasEnoughGames: games >= 20,
    };
  }

  const NOW = {
    ...MOCK_CARD_STATS_PROVISIONAL,
    patch: "0.2.0",
    previousPatch: "0.1.0",
    cards: [
      row("core-001", "Spark Pup", "Core", 700, 1200), // 58.3%
      row("core-002", "Lava Hound", "Core", 450, 1000), // 45.0%
      row("classic-001", "Palantir", "Classic", 520, 1000),
      row("classic-002", "Counterspell", "Classic", 480, 1000),
    ],
  };
  const BEFORE = {
    ...NOW,
    patch: "0.1.0",
    previousPatch: null,
    cards: [row("core-001", "Spark Pup", "Core", 500, 1000), row("classic-001", "Palantir", "Classic", 550, 1000)],
  };

  /** Answers the card statistics of patch 0.1.0 with `BEFORE`, any other with `NOW` (or `answer`'s), and a card's details with Spark Pup's. */
  /** `loading`, whether `GET /api/stats/loading` reports a load under way (R5186000); any other route answers `{}`. */
  function serveSets(
    answer: () => Response | Promise<Response> = () => new Response(JSON.stringify(NOW), { status: 200 }),
    loading = false,
  ): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (loading && url.pathname === "/api/stats/loading") {
          const load: StatsLoading = { loading: true, step: 2, steps: 3, elapsedMs: 40_000, expectedMs: null, loadedAgoMs: null };
          return Promise.resolve(new Response(JSON.stringify(load), { status: 200 }));
        }
        if (url.pathname.startsWith("/api/stats/cards/")) {
          return Promise.resolve(new Response(JSON.stringify(MOCK_DRILL_DOWN), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        if (url.searchParams.get("patch") === "0.1.0") {
          return Promise.resolve(new Response(JSON.stringify(BEFORE), { status: 200 }));
        }
        return Promise.resolve(answer());
      }),
    );
  }

  it("R1966000 ranks each set by its pooled win rate, with its mean, median, change since the previous patch, best and worst card", async () => {
    serveSets();
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    await user.click(screen.getByTestId(statsTestid.tabSets));
    const table = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    expect(window.location.search).toBe("?tab=sets");
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows.map((r) => r.getAttribute("data-set"))).toEqual(["Core", "Classic"]);
    const [core, classic] = [rows[0]!, rows[1]!];
    // Core pools 1,150 wins of 2,200 card-games (52.3%); its two cards' mean and median are 51.7%.
    expect(core).toHaveTextContent("2,200");
    expect(core).toHaveTextContent("52.3%");
    expect(core).toHaveTextContent("51.7%");
    // Since 0.1.0: Core from 50% to 52.3%, Classic from 55% to 50%.
    expect(within(table).getByRole("columnheader", { name: "Since 0.1.0" })).toBeInTheDocument();
    expect(core).toHaveTextContent("+2.3%");
    expect(classic).toHaveTextContent("-5.0%");
    expect(within(core).getByRole("button", { name: "Spark Pup 58.3%" })).toBeInTheDocument();
    expect(within(core).getByRole("button", { name: "Lava Hound 45.0%" })).toBeInTheDocument();
    expect(within(classic).getByRole("button", { name: "Palantir 52.0%" })).toBeInTheDocument();

    const best = screen.getByTestId(statsTestid.setsLeaders);
    expect(best).toHaveTextContent("Highest win rateCore");
    expect(best).toHaveTextContent("Highest mean cardCore");
    expect(best).toHaveTextContent("Highest median cardCore");

    // A card opens its details, as a row of the Cards tab does: the Best card's button.
    await user.click(within(core).getByRole("button", { name: "Spark Pup 58.3%" }));
    expect(await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW)).toBeInTheDocument();
  });

  it("R8226000 the Sets tab shows no Strong or Weak column and no strongest or weakest list", async () => {
    serveSets();
    at("/stats?tab=sets");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    // Every other Sets column renders as before: Set, Cards, Card-games, Win rate, Mean, Median, the
    // change since the previous patch, Best card and Worst card.
    for (const name of ["Set", "Cards", "Card-games", "Win rate", "Mean", "Median", "Since 0.1.0", "Best card", "Worst card"]) {
      expect(within(table).getByRole("columnheader", { name })).toBeInTheDocument();
    }
    expect(within(table).queryByRole("columnheader", { name: "Strong" })).toBeNull();
    expect(within(table).queryByRole("columnheader", { name: "Weak" })).toBeNull();
    // The outlier lists are gone with their test id, so the literal proves no element still carries it.
    expect(screen.queryByTestId("stats-sets-outliers")).toBeNull();
  });

  it("#2115 a table skeleton stands in for the sets while the read is pending", async () => {
    serveSets();
    at("/stats?tab=sets");
    render(<StatsRoute />);

    // Right after render the read has not answered.
    expectSkeleton(screen.getByText("Loading set statistics…"), "table");

    expect(await screen.findByTestId(statsTestid.setsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("Loading set statistics…")).toBeNull();
  });

  it("R1966000 reads every set's cards whatever the Cards tab filters, on the patch and match type it shows", async () => {
    asDev();
    serveSets();
    at("/stats?set=core&rarity=Rare&cost=2&mode=bo1");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByTestId(statsTestid.tabSets));
    await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    const asked = requested("/api/stats/cards").filter((url) => !url.searchParams.has("set"));
    expect(asked.map((url) => [url.searchParams.get("patch"), url.searchParams.get("mode")])).toEqual([
      [null, "bo1"],
      ["0.1.0", "bo1"],
    ]);
    expect(asked.every((url) => !url.searchParams.has("rarity") && !url.searchParams.has("cost"))).toBe(true);
  });

  it("#3222 R4279001 R4678000 stats tabs answer arrow keys, moving between Cards, Sets, Players and Experimental", async () => {
    asDev();
    serveSets();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    const tablist = screen.getByRole("tablist", { name: "Statistics views" });
    const cardsTab = screen.getByTestId(statsTestid.tabCards);
    const setsTab = screen.getByTestId(statsTestid.tabSets);
    const playersTab = screen.getByTestId(statsTestid.tabPlayers);
    const experimentalTab = screen.getByTestId(statsTestid.tabExperimental);

    expect(cardsTab).toHaveAttribute("aria-selected", "true");
    expect(cardsTab).toHaveAttribute("tabindex", "0");
    expect(setsTab).toHaveAttribute("tabindex", "-1");

    fireEvent.keyDown(tablist, { key: "ArrowRight" });
    expect(setsTab).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(setsTab);

    fireEvent.keyDown(tablist, { key: "ArrowRight" });
    expect(playersTab).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(playersTab);

    fireEvent.keyDown(tablist, { key: "ArrowRight" });
    expect(experimentalTab).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(experimentalTab);

    fireEvent.keyDown(tablist, { key: "ArrowRight" });
    expect(cardsTab).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(cardsTab);

    fireEvent.keyDown(tablist, { key: "ArrowLeft" });
    expect(experimentalTab).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(experimentalTab);
  });

  it("R1966000 a read that fails shows Retry, which asks again", async () => {
    let up = false;
    serveSets(() =>
      up
        ? new Response(JSON.stringify(NOW), { status: 200 })
        : new Response(JSON.stringify({ error: { code: "unavailable", message: "down" } }), { status: 503 }),
    );
    at("/stats?tab=sets");
    render(<StatsRoute />);
    const retry = await screen.findByTestId(statsTestid.setsRetry, undefined, SLOW);
    expect(screen.getByText("The set statistics didn't load.")).toBeInTheDocument();
    up = true;
    fireEvent.click(retry);
    expect(await screen.findByTestId(statsTestid.setsTable, undefined, SLOW)).toBeInTheDocument();
  });

  it("R5348000 a read that finds no answer in time while the server still loads the statistics asks again", async () => {
    // The page's first two reads of the card statistics (the Sets tab's, and the Cards tab's if it reads) find
    // no answer in time, while the server reports its load (R5186000).
    let unanswered = 2;
    serveSets(() => {
      if (unanswered > 0) {
        unanswered -= 1;
        return Promise.reject(new TypeError("Failed to fetch"));
      }
      return new Response(JSON.stringify(NOW), { status: 200 });
    }, true);
    at("/stats?tab=sets");
    render(<StatsRoute />);
    expect(await screen.findByTestId(statsTestid.setsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("The set statistics didn't load.")).toBeNull();
    expect(unanswered).toBe(0);
  });

  it("R5449000 the Sets previous-patch read asks again while the server loads the statistics", async () => {
    let previousReads = 0;
    // The order of the loading and previous-patch reads, to see the ask between the two previous-patch reads.
    const order: string[] = [];
    let finish: (() => void) | undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/loading") {
          order.push("loading");
          const load: StatsLoading = { loading: true, step: 3, steps: 3, elapsedMs: 50_000, expectedMs: null, loadedAgoMs: null };
          return Promise.resolve(new Response(JSON.stringify(load), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        if (url.searchParams.get("patch") !== "0.1.0") {
          return Promise.resolve(new Response(JSON.stringify(NOW), { status: 200 }));
        }
        previousReads += 1;
        order.push("previous");
        if (previousReads === 1) return Promise.reject(new TypeError("Failed to fetch"));
        return new Promise<Response>((resolve) => {
          finish = () => resolve(new Response(JSON.stringify(BEFORE), { status: 200 }));
        });
      }),
    );
    at("/stats?tab=sets");
    render(<StatsRoute />);

    await waitFor(() => expect(previousReads).toBe(2), SLOW);
    const table = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    expect(within(table).queryByText("+2.3%")).toBeNull();
    expect(screen.queryByText("The set statistics didn't load.")).toBeNull();
    // The header's last-updated chip (R5481000) asks the same route, so count only an ask between the two reads:
    // one landing there can only make this pass wrongly if the read did not ask, and a read that asks always lands one.
    const first = order.indexOf("previous");
    const second = order.indexOf("previous", first + 1);
    expect(order.slice(first, second)).toContain("loading");

    await act(async () => {
      if (finish === undefined) throw new Error("The repeated previous-patch read has not started");
      finish();
    });
    expect(await within(table).findByText("+2.3%", undefined, SLOW)).toBeInTheDocument();
    expect(previousReads).toBe(2);
  });

  it("R1966000 says so when the patch has no games, and heads the change column plainly without a previous patch", async () => {
    serveSets(() => new Response(JSON.stringify({ ...NOW, previousPatch: null, cards: [] }), { status: 200 }));
    at("/stats?tab=sets");
    render(<StatsRoute />);
    const noGames = await screen.findByText("No games on patch 0.2.0 yet.", undefined, SLOW);
    expect(noGames).toBeInTheDocument();
    expectEmptyState(noGames);
    cleanup();
    // R3206000: another server, another visit: nothing the first one kept is fresh for it.
    clearReadCache();

    serveSets(() => new Response(JSON.stringify({ ...NOW, previousPatch: null, cards: NOW.cards.slice(2) }), { status: 200 }));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    expect(within(table).getByRole("columnheader", { name: "Change" })).toBeInTheDocument();
  });
});

describe("R1973002 R3324000 the patch tabs", () => {
  /** Newest first: 0.7.0 (newest, short of games), then the older patches with their games. */
  const PATCHES = [
    { versions: ["0.7.0", "0.7.0b"], games: 300, liveGames: 0 },
    { versions: ["0.6.0"], games: 1500, liveGames: 0 },
    { versions: ["0.5.0"], games: 999, liveGames: 0 },
    { versions: ["0.4.0", "0.4.0b"], games: 2000, liveGames: 0 },
    { versions: ["0.3.0"], games: 1000, liveGames: 0 },
    { versions: ["0.2.0"], games: 5000, liveGames: 0 },
    { versions: ["0.1.0"], games: 4000, liveGames: 0 },
    { versions: ["0.0.9"], games: 3000, liveGames: 0 },
  ];

  /** Answers the card statistics at the version asked for (the newest, 0.7.0b, when none is), with `patches`. */
  function servePatches(patches: readonly unknown[] = PATCHES): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        const patch = url.searchParams.get("patch") ?? "0.7.0b";
        const body = { ...MOCK_CARD_STATS_PROVISIONAL, patch, previousPatch: null, patches };
        return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
      }),
    );
  }

  /** A patch tab's name, the version that opened its patch. */
  const nameOf = (tab: HTMLElement): string | null => tab.querySelector(".stats-patch-tab-name")?.textContent ?? null;

  /** The patch tabs as their names, the names of those pressed, and each tab's words. */
  function tabs(): { names: (string | null)[]; pressed: (string | null)[]; texts: string[] } {
    const all = screen.getAllByTestId(statsTestid.patchTab);
    return {
      names: all.map(nameOf),
      pressed: all.filter((tab) => tab.getAttribute("aria-pressed") === "true").map(nameOf),
      texts: all.map((tab) => tab.textContent ?? ""),
    };
  }

  it("R5974000 the tab of the patch shown is scrolled into view when the patch changes", async () => {
    servePatches();
    const scrolled: Element[] = [];
    Object.defineProperty(Element.prototype, "scrollIntoView", {
      configurable: true,
      writable: true,
      value(this: Element) {
        scrolled.push(this);
      },
    });
    try {
      const user = userEvent.setup();
      render(<StatsRoute />);
      await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
      await user.click(screen.getByTestId(statsTestid.patchPrevious));
      await waitFor(() => {
        const last = scrolled.at(-1) as HTMLElement | undefined;
        expect(last?.getAttribute("data-testid")).toBe(statsTestid.patchTab);
        expect(last?.getAttribute("aria-pressed")).toBe("true");
        expect(nameOf(last!)).toBe("0.6.0");
      }, SLOW);
    } finally {
      Reflect.deleteProperty(Element.prototype, "scrollIntoView");
    }
  });

  it("R1973002 R3324000 a tab for the newest patch, the newest five with 1,000 games and the one shown, and steps to the patch before and after", async () => {
    servePatches();
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
    // The newest, shown, is short of games but has a tab, first; 0.5.0 (999) and the sixth, 0.0.9, have none.
    expect(tabs()).toEqual({
      names: ["0.7.0", "0.6.0", "0.4.0", "0.3.0", "0.2.0", "0.1.0"],
      pressed: ["0.7.0"],
      texts: [
        "0.7.0Collecting data",
        "0.6.01,500 games",
        "0.4.02,000 games",
        "0.3.01,000 games",
        "0.2.05,000 games",
        "0.1.04,000 games",
      ],
    });
    // The tabs are a Segmented (#3222): pressed-state buttons in one group, as the page's other one-of-a-few choices are (R3324003).
    expect(screen.getByRole("group", { name: "Patch" })).toContainElement(screen.getAllByTestId(statsTestid.patchTab)[0]!);
    for (const tab of screen.getAllByTestId(statsTestid.patchTab)) {
      expect(tab.tagName).toBe("BUTTON");
      expect(tab).toHaveClass("segmented__item");
    }
    expect(screen.getByTestId(statsTestid.patchNext)).toBeDisabled();

    // Back one patch: 0.6.0, asked for at its version.
    const previous = screen.getByTestId(statsTestid.patchPrevious);
    expect(previous).toHaveAccessibleName("Older patch (0.6.0)");
    await user.click(previous);
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.0"), SLOW);
    expect(requested("/api/stats/cards").at(-1)?.searchParams.get("patch")).toBe("0.6.0");
    await waitFor(() => expect(tabs().pressed).toEqual(["0.6.0"]), SLOW);
    // R7324000: the patch shown's own figures, so no collected-on line.
    expect(screen.queryByTestId(statsTestid.collectedOn)).toBeNull();
    // Back again, to 0.5.0: no tab for its 999 games until it is shown, and then its figures, since it is not the newest.
    await user.click(screen.getByTestId(statsTestid.patchPrevious));
    await waitFor(() => expect(window.location.search).toBe("?patch=0.5.0"), SLOW);
    await waitFor(() => expect(tabs().pressed).toEqual(["0.5.0"]), SLOW);
    expect(tabs().names).toEqual(["0.7.0", "0.6.0", "0.5.0", "0.4.0", "0.3.0", "0.2.0", "0.1.0"]);
    expect(screen.getByTestId(statsTestid.cardsTable)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.patchCollecting)).toBeNull();

    // Forward: the next patch, then the newest, which is the plain address.
    const next = screen.getByTestId(statsTestid.patchNext);
    expect(next).toHaveAccessibleName("Newer patch (0.6.0)");
    await user.click(next);
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.0"), SLOW);
    await user.click(screen.getByTestId(statsTestid.patchNext));
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);

    // A tab asks for its patch at its newest version.
    await user.click(screen.getAllByTestId(statsTestid.patchTab).find((tab) => nameOf(tab) === "0.4.0")!);
    await waitFor(() => expect(window.location.search).toBe("?patch=0.4.0b"), SLOW);
    await waitFor(() => expect(tabs().pressed).toEqual(["0.4.0"]), SLOW);
    expect(screen.queryByTestId(statsTestid.collectedOn)).toBeNull();
  });

  it("an older patch with one game reads 1 game on its tab, 1,200 games grouped, the newest collecting", async () => {
    servePatches([
      { versions: ["0.7.0", "0.7.0b"], games: 300, liveGames: 0 },
      { versions: ["0.6.0"], games: 1200, liveGames: 0 },
      { versions: ["0.5.0"], games: 1, liveGames: 0 },
    ]);
    at("/stats?patch=0.5.0");
    render(<StatsRoute />);
    await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
    // The 1-game patch has no tab of its own until it is shown; shown, it reads 1 game.
    expect(screen.getAllByTestId(statsTestid.patchTab).map((tab) => tab.textContent ?? "")).toEqual([
      "0.7.0Collecting data",
      "0.6.01,200 games",
      "0.5.01 game",
    ]);
  });

  it("R4674000 the left arrow steps newer and the right arrow steps older, each disabled at its end with its label", async () => {
    servePatches();
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
    // The arrows follow the tabs as drawn: the left arrow steps toward the current patch (newer),
    // the right arrow toward the older tabs (older). The test ids stay tied to direction, not side.
    const left = screen.getByTestId(statsTestid.patchNext);
    const right = screen.getByTestId(statsTestid.patchPrevious);
    expect(left).toHaveTextContent("←");
    expect(right).toHaveTextContent("→");
    expect(left.compareDocumentPosition(right) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // On the newest patch there is nothing newer: the left arrow is disabled with no patch to name.
    expect(left).toBeDisabled();
    expect(left).toHaveAccessibleName("Newer patch");
    expect(left).toHaveAttribute("title", "Newer patch");
    expect(right).toBeEnabled();
    expect(right).toHaveAccessibleName("Older patch (0.6.0)");
    expect(right).toHaveAttribute("title", "Older patch (0.6.0)");
    // Right steps older: 0.6.0, then 0.5.0.
    await user.click(right);
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.0"), SLOW);
    expect(screen.getByTestId(statsTestid.patchNext)).toHaveAccessibleName("Newer patch (0.7.0)");
    expect(screen.getByTestId(statsTestid.patchNext)).toHaveAttribute("title", "Newer patch (0.7.0)");
    await user.click(screen.getByTestId(statsTestid.patchPrevious));
    await waitFor(() => expect(window.location.search).toBe("?patch=0.5.0"), SLOW);
    expect(screen.getByTestId(statsTestid.patchNext)).toHaveAccessibleName("Newer patch (0.6.0)");
    expect(screen.getByTestId(statsTestid.patchPrevious)).toHaveAccessibleName("Older patch (0.4.0)");
    expect(screen.getByTestId(statsTestid.patchPrevious)).toHaveAttribute("title", "Older patch (0.4.0)");
    // Left steps newer again: 0.6.0, then the newest, which is the plain address.
    await user.click(screen.getByTestId(statsTestid.patchNext));
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.0"), SLOW);
    await user.click(screen.getByTestId(statsTestid.patchNext));
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);
    expect(screen.getByTestId(statsTestid.patchNext)).toBeDisabled();
    // Arrow keys still move along the tabs as drawn: right goes to the older tab beside it.
    const drawn = screen.getAllByTestId(statsTestid.patchTab);
    drawn[0]!.focus();
    fireEvent.keyDown(drawn[0]!, { key: "ArrowRight" });
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.0"), SLOW);
    // On the oldest patch there is nothing older: the right arrow is disabled with no patch to name.
    cleanup();
    at("/stats?patch=0.0.9");
    render(<StatsRoute />);
    await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
    const oldestRight = screen.getByTestId(statsTestid.patchPrevious);
    expect(oldestRight).toBeDisabled();
    expect(oldestRight).toHaveAccessibleName("Older patch");
    expect(oldestRight).toHaveAttribute("title", "Older patch");
    const oldestLeft = screen.getByTestId(statsTestid.patchNext);
    expect(oldestLeft).toBeEnabled();
    expect(oldestLeft).toHaveAccessibleName("Newer patch (0.1.0)");
    expect(oldestLeft).toHaveAttribute("title", "Newer patch (0.1.0)");
  });

  it("R3324000 the newest patch short of games says its data is still being collected, on the Cards and Sets tabs, with no figures and no count", async () => {
    servePatches();
    const user = userEvent.setup();
    render(<StatsRoute />);

    const note = await screen.findByTestId(statsTestid.patchCollecting, undefined, SLOW);
    expect(note).toHaveTextContent("Data for patch 0.7.0 is still being collected at this time.");
    expect(screen.getByRole("tabpanel")).toContainElement(note);
    // No figures, no collected-on line and no count (R661): not the patch's 300 games, nor the response's 1,200.
    expect(screen.queryByTestId(statsTestid.cardsTable)).toBeNull();
    expect(screen.queryByTestId(statsTestid.searchInput)).toBeNull();
    expect(screen.queryByTestId(statsTestid.gamesPanel)).toBeNull();
    expect(screen.queryByTestId(statsTestid.collectedOn)).toBeNull();
    expect(document.body.textContent).not.toContain("300");
    expect(document.body.textContent).not.toContain("1,200");

    // The Sets tab says the same and reads no sets.
    const asked = requested("/api/stats/cards").length;
    await user.click(screen.getByTestId(statsTestid.tabSets));
    expect(screen.getByTestId(statsTestid.patchCollecting)).toHaveTextContent("Data for patch 0.7.0 is still being collected at this time.");
    expect(screen.queryByTestId(statsTestid.setsTable)).toBeNull();
    expect(requested("/api/stats/cards")).toHaveLength(asked);
    // The Players tab is no patch's.
    await user.click(screen.getByTestId(statsTestid.tabPlayers));
    expect(screen.queryByTestId(statsTestid.patchCollecting)).toBeNull();

    // Its way back is the patch before, which shows its figures.
    await user.click(screen.getByTestId(statsTestid.tabCards));
    const back = screen.getByTestId(statsTestid.patchCollectingBack);
    expect(back).toHaveTextContent("See patch 0.6.0");
    await user.click(back);
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.0"), SLOW);
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.patchCollecting)).toBeNull();
    // The newest patch's tab still says it is collecting.
    expect(tabs().texts[0]).toBe("0.7.0Collecting data");
  });

  it("R3324000 the newest patch with 1,000 games is collecting no more, and a micro opens no tab of its own", async () => {
    // A micro, 0.6.0b, is a version of 0.6.0's window (R1973001), never a patch of its own.
    servePatches([
      { versions: ["0.6.0", "0.6.0b"], games: 1000, liveGames: 0 },
      { versions: ["0.5.0"], games: 4000, liveGames: 0 },
    ]);
    render(<StatsRoute />);
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => expect(screen.getAllByTestId(statsTestid.patchTab)).toHaveLength(2), SLOW);
    expect(tabs().texts).toEqual(["0.6.01,000 games", "0.5.04,000 games"]);
    expect(screen.queryByTestId(statsTestid.patchCollecting)).toBeNull();
    expect(screen.queryByText("Collecting data")).toBeNull();
  });

  it("R1973002 a server with no patch list shows no patch bar and nothing collecting", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.queryByTestId(statsTestid.patchBar)).toBeNull();
    expect(screen.queryByTestId(statsTestid.patchCollecting)).toBeNull();
  });
});

describe("R4677000 R4677001 the patch search, and older patches for dev accounts", () => {
  /** The patches anyone may read, newest first: three of 0.6 and two of 0.5, 0.5.8 a micro folded into 0.5.7's patch. */
  const LISTED = [
    { versions: ["0.6.2", "0.6.2b"], games: 300, liveGames: 0 },
    { versions: ["0.6.1"], games: 1500, liveGames: 0 },
    { versions: ["0.6.0"], games: 2500, liveGames: 0 },
    { versions: ["0.5.9"], games: 4000, liveGames: 0 },
    { versions: ["0.5.7", "0.5.8", "0.5.8b"], games: 999, liveGames: 0 },
  ];
  /** A patch older than anyone but a dev account reads. */
  const OLDER = { versions: ["0.4.0", "0.4.0b"], games: 6000, liveGames: 0 };

  /**
   * Answers as the server would (R4677000): anyone is listed `LISTED` and refused an older patch, 403
   * `patch_dev_only`; a dev account, told by its token, is listed every patch.
   */
  function serveReader(devToken: string | null = null): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
        const url = new URL(String(input), window.location.origin);
        const dev = devToken !== null && new Headers(init?.headers).get("authorization") === `Bearer ${devToken}`;
        const patch = url.searchParams.get("patch") ?? "0.6.2b";
        if (!dev && OLDER.versions.includes(patch)) {
          const refused = { error: { code: "patch_dev_only", message: "Older patches are for dev accounts." } };
          return Promise.resolve(new Response(JSON.stringify(refused), { status: 403 }));
        }
        if (url.pathname === "/api/stats/cards/core-001") {
          return Promise.resolve(new Response(JSON.stringify(MOCK_DRILL_DOWN), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        const body = {
          ...MOCK_CARD_STATS_PROVISIONAL,
          patch,
          previousPatch: null,
          patches: dev ? [...LISTED, OLDER] : LISTED,
          olderPatchesForDevs: !dev,
        };
        return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
      }),
    );
  }

  /** Opens the search from the patch bar's end and answers its dialog. */
  async function openSearch(user: ReturnType<typeof userEvent.setup>): Promise<HTMLElement> {
    const button = await screen.findByTestId(statsTestid.patchSearch, undefined, SLOW);
    await user.click(button);
    return screen.findByRole("dialog", { name: "Find a patch" });
  }

  /** The dialog's lines as their names, and each patch's words. */
  function lines(dialog: HTMLElement): { names: string[]; patches: string[] } {
    return {
      names: within(dialog)
        .queryAllByTestId(statsTestid.patchSearchLine)
        .map((line) => line.querySelector("h3")?.textContent ?? ""),
      patches: within(dialog)
        .queryAllByTestId(statsTestid.patchSearchOption)
        .map((option) => option.textContent ?? ""),
    };
  }

  it("R4677001 one search button at the patch bar's end opens a dialog of the patches by line, newest first, with their games", async () => {
    serveReader();
    const user = userEvent.setup();
    render(<StatsRoute />);
    const button = await screen.findByTestId(statsTestid.patchSearch, undefined, SLOW);
    // One button, named for what it does, last in the bar, after the arrows.
    expect(button).toHaveAccessibleName("Find a patch");
    expect(button).toHaveAttribute("title", "Find a patch");
    expect(screen.getByTestId(statsTestid.patchBar).lastElementChild).toBe(button);
    expect(screen.getByTestId(statsTestid.patchPrevious).compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    const dialog = await openSearch(user);
    expect(lines(dialog)).toEqual({
      names: ["0.6", "0.5"],
      patches: ["0.6.2Collecting data", "0.6.11,500 games", "0.6.02,500 games", "0.5.94,000 games", "0.5.7999 games"],
    });
    // The patch shown is marked; the box has the focus.
    const options = within(dialog).getAllByTestId(statsTestid.patchSearchOption);
    expect(options[0]).toHaveAttribute("aria-current", "true");
    expect(options.slice(1).every((option) => !option.hasAttribute("aria-current"))).toBe(true);
    expect(within(dialog).getByTestId(statsTestid.patchSearchInput)).toHaveFocus();
    // Escape closes it, and the patch is unchanged.
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Find a patch" })).toBeNull(), SLOW);
    expect(window.location.search).toBe("");
  });

  it("an older patch with one game reads 1 game in the search, 1,200 games grouped, the newest collecting", async () => {
    const patches = [
      { versions: ["0.6.2", "0.6.2b"], games: 300, liveGames: 0 },
      { versions: ["0.6.1"], games: 1200, liveGames: 0 },
      { versions: ["0.6.0"], games: 1, liveGames: 0 },
    ];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        const body = {
          ...MOCK_CARD_STATS_PROVISIONAL,
          patch: url.searchParams.get("patch") ?? "0.6.2b",
          previousPatch: null,
          patches,
          olderPatchesForDevs: false,
        };
        return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
      }),
    );
    const user = userEvent.setup();
    render(<StatsRoute />);
    const dialog = await openSearch(user);
    expect(lines(dialog).patches).toEqual(["0.6.2Collecting data", "0.6.11,200 games", "0.6.01 game"]);
  });

  it("R4677001 the box filters the patches by version, micros included, and says when none holds it", async () => {
    serveReader();
    const user = userEvent.setup();
    render(<StatsRoute />);
    const dialog = await openSearch(user);
    const box = within(dialog).getByRole("searchbox", { name: "Patch version" });
    // 0.5.8 is a micro of 0.5.7's patch: typing it finds that patch.
    await user.type(box, "0.5.8");
    expect(lines(dialog)).toEqual({ names: ["0.5"], patches: ["0.5.7999 games"] });
    await user.clear(box);
    await user.type(box, "v0.6");
    expect(lines(dialog).patches).toEqual(["0.6.2Collecting data", "0.6.11,500 games", "0.6.02,500 games"]);
    await user.clear(box);
    await user.type(box, "9.9.9");
    expect(lines(dialog)).toEqual({ names: [], patches: [] });
    expect(within(dialog).getByTestId(statsTestid.patchSearchNone)).toHaveTextContent("No patch holds version 9.9.9.");
  });

  it("R4677001 picking a patch shows it as a tab does: in the address, and the bar's shown patch", async () => {
    serveReader();
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
    // 0.5.7, short of games and not the newest, has no tab until it is shown.
    expect(screen.getAllByTestId(statsTestid.patchTab).map((tab) => tab.querySelector(".stats-patch-tab-name")?.textContent)).toEqual([
      "0.6.2",
      "0.6.1",
      "0.6.0",
      "0.5.9",
    ]);
    let dialog = await openSearch(user);
    await user.type(within(dialog).getByTestId(statsTestid.patchSearchInput), "0.5.8");
    await user.click(within(dialog).getByTestId(statsTestid.patchSearchOption));
    // Asked for at its newest version, the dialog closed, and pressed as a tab of its own.
    await waitFor(() => expect(window.location.search).toBe("?patch=0.5.8b"), SLOW);
    expect(screen.queryByRole("dialog", { name: "Find a patch" })).toBeNull();
    expect(requested("/api/stats/cards").at(-1)?.searchParams.get("patch")).toBe("0.5.8b");
    await waitFor(
      () =>
        expect(
          screen
            .getAllByTestId(statsTestid.patchTab)
            .filter((tab) => tab.getAttribute("aria-pressed") === "true")
            .map((tab) => tab.querySelector(".stats-patch-tab-name")?.textContent),
        ).toEqual(["0.5.7"]),
      SLOW,
    );
    // Picking the newest is the plain address, as its tab is.
    dialog = await openSearch(user);
    await user.click(within(dialog).getAllByTestId(statsTestid.patchSearchOption)[0]!);
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);
  });

  it("R4677000 the dialog ends with older patches for dev accounts for anyone else, and a dev account's lists them with no such line", async () => {
    serveReader();
    const user = userEvent.setup();
    render(<StatsRoute />);
    let dialog = await openSearch(user);
    const devs = within(dialog).getByTestId(statsTestid.patchSearchDevs);
    expect(devs).toHaveTextContent("Older patches are for dev accounts.");
    // The line comes after every patch, and no patch the server refuses is listed.
    const options = within(dialog).getAllByTestId(statsTestid.patchSearchOption);
    expect(options.at(-1)!.compareDocumentPosition(devs) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(lines(dialog).names).not.toContain("0.4");
    cleanup();

    // The E2E dev fixture's session (R1310004): the server lists it every patch, and the dialog says nothing more.
    signIn("dev-token");
    serveReader("dev-token");
    render(<StatsRoute />);
    dialog = await openSearch(user);
    expect(lines(dialog).names).toEqual(["0.6", "0.5", "0.4"]);
    expect(within(dialog).queryByTestId(statsTestid.patchSearchDevs)).toBeNull();
    await user.click(within(dialog).getAllByTestId(statsTestid.patchSearchOption).at(-1)!);
    await waitFor(() => expect(window.location.search).toBe("?patch=0.4.0b"), SLOW);
  });

  it("R4677000 an address naming a refused patch opens on the current patch with that same line, never an error page", async () => {
    at("/stats?patch=0.4.0b");
    serveReader();
    const user = userEvent.setup();
    render(<StatsRoute />);
    const refused = await screen.findByTestId(statsTestid.patchRefused, undefined, SLOW);
    expect(refused).toHaveTextContent("Older patches are for dev accounts.");
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);
    expect(requested("/api/stats/cards").at(-1)?.searchParams.get("patch")).toBeNull();
    // The current patch is shown, collecting its data, and nothing says the page failed.
    expect(await screen.findByTestId(statsTestid.patchCollecting, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("The card statistics didn't load.")).toBeNull();
    // Choosing a patch leaves the line behind.
    await user.click(screen.getByTestId(statsTestid.patchPrevious));
    await waitFor(() => expect(window.location.search).toBe("?patch=0.6.1"), SLOW);
    expect(screen.queryByTestId(statsTestid.patchRefused)).toBeNull();
  });

  it("R4677000 the page sends the signed-in token with its statistics reads, and none signed out", async () => {
    const tokens = (): (string | null)[] =>
      vi
        .mocked(fetch)
        .mock.calls.filter(([input]) => {
          const { pathname } = new URL(String(input), window.location.origin);
          // R5186000, R5481000: the loading route is public, so the header's chip asks it without a token.
          return pathname.startsWith("/api/stats/") && pathname !== "/api/stats/loading";
        })
        .map(([, init]) => new Headers(init?.headers).get("authorization"));
    serveReader();
    render(<StatsRoute />);
    await screen.findAllByTestId(statsTestid.patchTab, undefined, SLOW);
    expect(tokens().length).toBeGreaterThan(0);
    expect(tokens().every((token) => token === null)).toBe(true);
    cleanup();

    asDev("dev-token");
    serveReader("dev-token");
    at("/stats?patch=0.6.1&card=core-001");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await openAdvanced();
    await waitFor(() => {
      const asked = vi.mocked(fetch).mock.calls.map(([input]) => new URL(String(input), window.location.origin).pathname);
      expect(asked).toEqual(expect.arrayContaining(["/api/stats/cards", "/api/stats/games", "/api/stats/cards/core-001"]));
    }, SLOW);
    expect(tokens().every((token) => token === "Bearer dev-token")).toBe(true);
  });
});

describe("R3324001 the current patch", () => {
  it("R3324001 the header names the newest version the server lists, whichever patch is shown", async () => {
    at("/stats?patch=0.5.0");
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        const patches = [
          { versions: ["0.6.0", "0.6.0b"], games: 1500, liveGames: 0 },
          { versions: ["0.5.0"], games: 4000, liveGames: 0 },
        ];
        return Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, patch: "0.5.0", patches }), { status: 200 }));
      }),
    );
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const current = screen.getByTestId(statsTestid.currentPatch);
    await waitFor(() => expect(current).toHaveTextContent("Current patch 0.6.0b"), SLOW);
    // It stands in the header, beside the page's one title, outside the title itself.
    expect(screen.getByRole("banner")).toContainElement(current);
    expectOnePageTitle("Statistics");
  });

  it("R3324001 a server with no patch list leaves the client's own catalog version", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.currentPatch)).toHaveTextContent(`Current patch ${CATALOG_VERSION}`);
  });
});

describe("R5481000 the last-updated chip", () => {
  it("R5481000 R7324003 /stats' header shows the chip right of the current patch, its age in words", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/loading") {
          const answer: StatsLoading = {
            loading: false,
            step: 0,
            steps: 3,
            elapsedMs: 0,
            expectedMs: 62_000,
            loadedAgoMs: 8_784_000,
          };
          return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        return Promise.resolve(new Response(JSON.stringify(MOCK_CARD_STATS_PROVISIONAL), { status: 200 }));
      }),
    );
    render(<StatsRoute />);
    const chip = await screen.findByTestId(statsTestid.lastUpdated, undefined, SLOW);
    expect(chip).toHaveTextContent("Last updated 2 h ago");
    expect(screen.getByRole("banner")).toContainElement(chip);
    const current = screen.getByTestId(statsTestid.currentPatch);
    expect(current.compareDocumentPosition(chip) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe("R3838000 the Statistics page's Show card text button", () => {
  it("R3838000 pressing it prints the grid's full-art faces with their words, keeps the choice and leaves the setting alone", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const pup = (): Element | null => grid.querySelector('[data-card-id="core-001"] .cf');
    expect(pup()).toHaveAttribute("data-full-art", "true");
    const toggle = screen.getByTestId(cardTextTestid.toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    // It stands in the header, beside the current patch.
    expect(screen.getByRole("banner")).toContainElement(toggle);

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(pup()).not.toBeNull();
    expect(grid.querySelector('.cf[data-full-art="true"]')).toBeNull();
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("1");
    expect(readCardSettings().fullArt).toBe(true);
  });

  it("R3838000 a breakdown opened while the Almanac left it pressed prints the normal faces, base and Radiant", async () => {
    window.localStorage.setItem(CARD_TEXT_KEY, "1");
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-004");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "true");
    expect(dialog.querySelector(".stats-drilldown-faces .cf")?.hasAttribute("data-full-art")).toBe(false);

    fireEvent.click(screen.getByTestId(statsTestid.drillDownRadiantToggle));
    const faces = dialog.querySelectorAll(".stats-drilldown-faces .cf");
    expect(faces).toHaveLength(2);
    for (const each of faces) expect(each.hasAttribute("data-full-art")).toBe(false);
    expect(readCardSettings().fullArt).toBe(true);
  });
});

describe("R3887000 the Statistics page's Plain text button", () => {
  beforeEach(() => {
    asDev();
  });

  /** A card's two faces as the face model gives them, the text the page must print. */
  function facesOf(id: string): { base: ReturnType<typeof faceModel>; radiant: ReturnType<typeof faceModel> } {
    const def = CATALOG[id];
    if (def === undefined) throw new Error(`no card ${id}`);
    return {
      base: faceModel({ defId: id, def, radiant: false }),
      radiant: faceModel({ defId: id, def, radiant: true }),
    };
  }

  /** The ids a card's text names, each once, the card itself and any the catalog lacks left out. */
  function referencedBy(id: string): string[] {
    return [...new Set(CATALOG[id]?.refs ?? [])].filter((ref) => ref !== id && CATALOG[ref] !== undefined);
  }

  /** A table row's plain card. */
  function plainCardOfRow(id: string): HTMLElement {
    const row = screen.getByTestId(statsTestid.cardsTable).querySelector(`tr[data-card-id="${id}"]`);
    if (row === null) throw new Error(`no row for ${id}`);
    return within(row as HTMLElement).getByTestId(statsTestid.plainCard);
  }

  it("R3887000 R7324002 is an off aria-pressed switch in the Cards tab's Advanced, not the header", async () => {
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const toggle = screen.getByTestId(statsTestid.plainTextToggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(toggle).toHaveClass("stats-switch");
    expect(toggle).toHaveTextContent("Plain text");
    expect(screen.getByTestId(statsTestid.advancedPanel)).toContainElement(toggle);
    expect(screen.getByRole("banner")).not.toContainElement(toggle);
    expect(within(table).queryByTestId(statsTestid.plainCard)).toBeNull();
  });

  it("R3887000 pressing it prints every table row as text with stats, text and Radiant text, and pressing it again brings the names back", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const toggle = screen.getByTestId(statsTestid.plainTextToggle);
    expect(table.querySelector(".stats-card-name-link")).not.toBeNull();

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    const rows = [...table.querySelectorAll("tr[data-card-id]")];
    expect(rows.length).toBeGreaterThan(0);
    for (const row of rows) expect(within(row as HTMLElement).getByTestId(statsTestid.plainCard)).toBeInTheDocument();
    expect(table.querySelector(".stats-card-name-link")).toBeNull();

    const { base, radiant } = facesOf("core-001");
    if (base.stats === null || radiant.stats === null) throw new Error("core-001 has no stats");
    // A face with no words would pass any `toContain` below.
    expect(base.text.full).not.toBe("");
    expect(radiant.text.full).not.toBe("");
    const card = plainCardOfRow("core-001");
    expect(card).toHaveTextContent(readerName(CATALOG["core-001"]!));
    expect(card).toHaveTextContent(`Cost ${base.cost.text}`);
    expect(card).toHaveTextContent(base.typeLine);
    const baseFace = card.querySelector('[data-face="base"]') as HTMLElement;
    const radiantFace = card.querySelector('[data-face="radiant"]') as HTMLElement;
    expect(baseFace.textContent).toContain(base.text.full);
    expect(baseFace.textContent).toContain(`Attack ${base.stats.attack} · Health ${base.stats.health}`);
    expect(radiantFace.textContent).toContain("Radiant");
    expect(radiantFace.textContent).toContain(radiant.text.full);
    expect(radiantFace.textContent).toContain(`Attack ${radiant.stats.attack} · Health ${radiant.stats.health}`);
    expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBe("1");
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBeNull();
    expect(readCardSettings().fullArt).toBe(true);

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(within(table).queryByTestId(statsTestid.plainCard)).toBeNull();
    expect(table.querySelector(".stats-card-name-link")).not.toBeNull();
    expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBe("0");
    expect(readCardSettings().fullArt).toBe(true);
  });

  it("R3887000 in the Grid every card is text in its button, with no face, and off again restores the faces", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    expect(grid.querySelector(".cf")).not.toBeNull();

    await user.click(screen.getByTestId(statsTestid.plainTextToggle));
    const items = [...grid.querySelectorAll("li[data-card-id]")];
    expect(items.length).toBeGreaterThan(0);
    for (const item of items) {
      const button = item.querySelector("button.stats-grid-card--plain");
      expect(button).not.toBeNull();
      expect(within(button as HTMLElement).getByTestId(statsTestid.plainCard)).toHaveAttribute("data-card-id", item.getAttribute("data-card-id"));
      // The figures stay under it.
      expect(item.querySelector("dl.stats-grid-figures")).not.toBeNull();
    }
    expect(grid).toHaveClass("stats-grid--plain");
    expect(grid.querySelector(".cf")).toBeNull();

    await user.click(screen.getByTestId(statsTestid.plainTextToggle));
    expect(grid).not.toHaveClass("stats-grid--plain");
    expect(within(grid).queryByTestId(statsTestid.plainCard)).toBeNull();
    expect(grid.querySelector(".cf")).not.toBeNull();
  });

  it("R3887000 a visit after it was left on opens on, and the choice is the device's own", async () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    const user = userEvent.setup();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const toggle = screen.getByTestId(statsTestid.plainTextToggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(within(table).getAllByTestId(statsTestid.plainCard).length).toBeGreaterThan(0);
    // Show card text is its own button, with its own key.
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "false");

    await user.click(toggle);
    expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBe("0");
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBeNull();
  });

  it("R3887000 the breakdown shows base and Radiant text and a Reference cards list of every ref, token or not", async () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-041");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);

    const { base, radiant } = facesOf("core-041");
    expect(base.text.full).not.toBe("");
    expect(radiant.text.full).not.toBe("");
    const plain = within(dialog).getByTestId(statsTestid.drillDownPlain);
    expect(plain.querySelector('[data-face="base"]')?.textContent).toContain(base.text.full);
    expect(plain.querySelector('[data-face="radiant"]')?.textContent).toContain(radiant.text.full);

    const expected = referencedBy("core-041");
    expect(expected.some((id) => CATALOG[id]?.token === true)).toBe(true);
    expect(expected.some((id) => CATALOG[id]?.token !== true)).toBe(true);
    const entries = within(within(dialog).getByTestId(statsTestid.drillDownRefs)).getAllByTestId(statsTestid.drillDownRef);
    expect(entries.map((entry) => entry.getAttribute("data-card-id"))).toEqual(expected);
    for (const entry of entries) {
      const id = entry.getAttribute("data-card-id") as string;
      const def = CATALOG[id]!;
      expect(within(entry).getByTestId(statsTestid.plainCard)).toHaveAttribute("data-card-id", id);
      const words = facesOf(id).base.text.full;
      if (words !== "") expect(entry.textContent).toContain(words);
      const link = within(entry).getByRole("link", { name: `View ${readerName(def)} in the Almanac` });
      expect(link).toHaveAttribute("href", paths.almanacCard(id));
    }
    expect(within(dialog).queryByTestId(statsTestid.drillDownTokens)).toBeNull();

    const first = within(entries[0]!).getByRole("link");
    fireEvent.click(first);
    expect(window.location.pathname + window.location.search).toBe(`/almanac/${expected[0]}`);
  });

  it("R3887000 the card itself is left out, and a card that names only itself has no list", async () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-095");
    const { unmount } = render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(CATALOG["core-095"]?.refs).toContain("core-095");
    const ids = within(within(dialog).getByTestId(statsTestid.drillDownRefs))
      .getAllByTestId(statsTestid.drillDownRef)
      .map((entry) => entry.getAttribute("data-card-id"));
    expect(ids).toEqual(referencedBy("core-095"));
    expect(ids).not.toContain("core-095");
    expect(ids.length).toBeGreaterThan(0);
    unmount();

    expect(CATALOG["core-003"]?.refs).toEqual(["core-003"]);
    at("/stats?card=core-003");
    render(<StatsRoute />);
    const second = await screen.findByRole("dialog", undefined, SLOW);
    expect(within(second).getByTestId(statsTestid.drillDownPlain)).toBeInTheDocument();
    expect(within(second).queryByTestId(statsTestid.drillDownRefs)).toBeNull();
  });

  it("R3887000 with it off the breakdown keeps its Tokens section and no plain text", async () => {
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-041");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    expect(within(dialog).getByTestId(statsTestid.drillDownTokens)).toBeInTheDocument();
    expect(within(dialog).queryByTestId(statsTestid.drillDownPlain)).toBeNull();
    expect(within(dialog).queryByTestId(statsTestid.drillDownRefs)).toBeNull();
  });
});

describe("R3887000 the Chinese reader", () => {
  beforeEach(() => {
    asDev();
  });

  afterEach(resetLocaleForTests);

  it("R3887000 a reader of Chinese gets the Chinese name, labels and text", async () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    await setLocale("zh-CN");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const card = within(table).getAllByTestId(statsTestid.plainCard).find((each) => each.getAttribute("data-card-id") === "core-001");
    if (card === undefined) throw new Error("no plain card for core-001");
    const name = readerName(CATALOG["core-001"]!);
    expect(name).not.toBe(CATALOG["core-001"]!.name);
    expect(card).toHaveTextContent(name);
    expect(card).toHaveTextContent(t("Attack"));
    expect(card).toHaveTextContent(t("Radiant"));
    expect(t("Attack")).not.toBe("Attack");
    expect(screen.getByTestId(statsTestid.plainTextToggle)).toHaveTextContent(t("Plain text"));
  });
});

describe("R3939000 Show card text in the card breakdown", () => {
  it("R3939000 the breakdown holds it below View in the Almanac; pressing it prints the faces with their words, and the header's follows", async () => {
    holdFetch((url) => url.pathname.startsWith("/api/stats/cards/"));
    at("/stats?card=core-004");
    render(<StatsRoute />);
    const dialog = await screen.findByRole("dialog", undefined, SLOW);
    const inDialog = within(dialog).getByTestId(cardTextTestid.dialog);
    expect(inDialog).toHaveTextContent("Show card text");
    expect(inDialog).toHaveAttribute("aria-pressed", "false");
    expect(inDialog.previousElementSibling).toBe(screen.getByTestId(statsTestid.drillDownAlmanac));
    expect(inDialog.nextElementSibling).toBeNull();
    expect(dialog.querySelector(".stats-drilldown-faces .cf")?.getAttribute("data-full-art-tier")).toBe("Epic");

    fireEvent.click(inDialog);
    expect(inDialog).toHaveAttribute("aria-pressed", "true");
    expect(dialog.querySelector(".stats-drilldown-faces .cf")?.hasAttribute("data-full-art")).toBe(false);
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "true");
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("1");
    expect(readCardSettings().fullArt).toBe(true);

    fireEvent.click(inDialog);
    expect(inDialog).toHaveAttribute("aria-pressed", "false");
    expect(dialog.querySelector(".stats-drilldown-faces .cf")?.getAttribute("data-full-art-tier")).toBe("Epic");
  });
});

describe("R6984000 a refused Show card text or Plain text says so, with Try again", () => {
  afterEach(() => {
    resetCardTextForTests();
    resetPlainTextForTests();
  });

  it("R6984000 refused Show card text still shows text with the kept-failed notice and Try again", async () => {
    const user = userEvent.setup();
    const { unmount } = render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    const pup = (): Element | null => grid.querySelector('[data-card-id="core-001"] .cf');
    expect(pup()).toHaveAttribute("data-full-art", "true");
    const toggle = screen.getByTestId(cardTextTestid.toggle);
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      await user.click(toggle);
      // The choice holds for the page: pressed, with every face printing its words and no full art.
      expect(toggle).toHaveAttribute("aria-pressed", "true");
      expect(pup()).not.toBeNull();
      expect(grid.querySelector('.cf[data-full-art="true"]')).toBeNull();
      expect(readCardText()).toBe(true);
      expect(isCardTextUnsaved()).toBe(true);
      expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBeNull();
      // The pressed switch says so itself: the shared device-phrased notice beside it, with Try again.
      const notice = screen.getByRole("status");
      expect(notice).toHaveAttribute("data-testid", `storage-notice-${cardTextTestid.toggle}`);
      expect(notice).toHaveTextContent("This device couldn't keep this setting");
      expect(toggle.closest(".segmented")?.nextElementSibling).toContainElement(notice);
      expect(screen.getByTestId(`storage-retry-${cardTextTestid.toggle}`)).toBeInTheDocument();
    } finally {
      setItem.mockRestore();
    }
    // Try again keeps the same in-memory choice: storage holds it and the notice clears.
    await user.click(screen.getByTestId(`storage-retry-${cardTextTestid.toggle}`));
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("1");
    expect(isCardTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    // A reload restores the kept choice.
    unmount();
    at("/stats");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "true");
  });

  it("R6984000 refused Plain text still prints text with the kept-failed notice and Try again", async () => {
    asDev();
    const user = userEvent.setup();
    const { unmount } = render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const toggle = screen.getByTestId(statsTestid.plainTextToggle);
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      await user.click(toggle);
      // The choice holds for the page: pressed, with every row printing its card as text.
      expect(toggle).toHaveAttribute("aria-pressed", "true");
      const rows = [...table.querySelectorAll("tr[data-card-id]")];
      expect(rows.length).toBeGreaterThan(0);
      for (const row of rows) expect(within(row as HTMLElement).getByTestId(statsTestid.plainCard)).toBeInTheDocument();
      expect(readPlainText()).toBe(true);
      expect(isPlainTextUnsaved()).toBe(true);
      expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBeNull();
      // The pressed switch says so itself: the shared device-phrased notice beside it, with Try again.
      const notice = screen.getByRole("status");
      expect(notice).toHaveAttribute("data-testid", `storage-notice-${statsTestid.plainTextToggle}`);
      expect(notice).toHaveTextContent("This device couldn't keep this setting");
      expect(toggle.nextElementSibling).toContainElement(notice);
      expect(screen.getByTestId(`storage-retry-${statsTestid.plainTextToggle}`)).toBeInTheDocument();
    } finally {
      setItem.mockRestore();
    }
    // Try again keeps the same in-memory choice and leaves the other toggle's key alone.
    await user.click(screen.getByTestId(`storage-retry-${statsTestid.plainTextToggle}`));
    expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBe("1");
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBeNull();
    expect(isPlainTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    // A reload restores the kept choice.
    unmount();
    at("/stats");
    render(<StatsRoute />);
    const reopened = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.plainTextToggle)).toHaveAttribute("aria-pressed", "true");
    expect(within(reopened).getAllByTestId(statsTestid.plainCard).length).toBeGreaterThan(0);
  });
});

describe("R3447000 R7324000 a line names the patch the figures were collected on", () => {
  /** Newest first: 0.7.0, past the tabs' floor and so not collecting, then 0.6.0. */
  const PATCHES = [
    { versions: ["0.7.0", "0.7.0b"], games: 1500, liveGames: 300 },
    { versions: ["0.6.0"], games: 4000, liveGames: 2000 },
  ];

  /** Answers the newest patch's card statistics, counted from `source`'s window, with `patches` when given. */
  function serveSource(source: "previous" | "live", patches?: readonly unknown[]): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response("{}", { status: 200 }));
        const body = {
          ...MOCK_CARD_STATS_PROVISIONAL,
          patch: "0.7.0b",
          previousPatch: "0.6.0",
          source,
          sourceLabel: source === "previous" ? "Live games (previous patch)" : "Live games",
          patches,
        };
        return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
      }),
    );
  }

  it("R3447000 R7324000 while the shown patch's figures are the previous window's, a line names the patch before, and no source", async () => {
    serveSource("previous", PATCHES);
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await waitFor(() => expect(screen.getAllByTestId(statsTestid.patchTab)).toHaveLength(2), SLOW);
    expect(screen.getByTestId(statsTestid.collectedOn)).toHaveTextContent("Collected on patch 0.6.0");
    // The patch shown is still 0.7.0's tab, and nothing says where the figures come from (R661).
    const pressed = screen.getAllByTestId(statsTestid.patchTab).filter((tab) => tab.getAttribute("aria-pressed") === "true");
    expect(pressed.map((tab) => tab.querySelector(".stats-patch-tab-name")?.textContent)).toEqual(["0.7.0"]);
    expect(document.body.textContent).not.toContain("Live games (previous patch)");
  });

  it("R3447000 R7324000 the shown patch's own figures need no line: its tab names it and carries its games", async () => {
    serveSource("live", PATCHES);
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await waitFor(() => expect(screen.getAllByTestId(statsTestid.patchTab)).toHaveLength(2), SLOW);
    expect(screen.queryByTestId(statsTestid.collectedOn)).toBeNull();
    const pressed = screen.getAllByTestId(statsTestid.patchTab).filter((tab) => tab.getAttribute("aria-pressed") === "true");
    expect(pressed.map((tab) => tab.textContent)).toEqual(["0.7.01,500 games"]);
  });

  it("R3447000 R7324000 a server with no patch list names the version before while the figures are the previous window's", async () => {
    serveSource("previous");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.queryByTestId(statsTestid.patchBar)).toBeNull();
    expect(screen.getByTestId(statsTestid.collectedOn)).toHaveTextContent("Collected on patch 0.6.0");
  });
});

describe("R1973000 the Daily runs tab is gone", () => {
  it("R1973000 R4279001 R4678000 the page offers Cards, Tokens, Sets, Players and Experimental, asks nothing of /api/stats/ci, and ?tab=ci opens the Cards tab", async () => {
    asDev();
    at("/stats?tab=ci");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const names = screen.getAllByRole("tab").map((tab) => tab.textContent);
    expect(names).toEqual(["Cards", "Sets", "Players", "Experimental"]);
    expect(screen.queryByText("Daily runs")).toBeNull();
    expect(requested("/api/stats/ci")).toEqual([]);
  });
});

describe("R4335000 the view tabs show their names alone, in a row that never shrinks", () => {
  it("R4335000 R4678000 each tab holds its name and no line of what it shows", async () => {
    asDev();
    at("/stats");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const tabs = screen.getAllByRole("tab");
    expect(tabs.map((tab) => tab.textContent)).toEqual(["Cards", "Sets", "Players", "Experimental"]);
    for (const tab of tabs) expect(tab.children).toHaveLength(0);
    for (const hint of [
      "Win rate and tier of every card",
      "How each set does",
      "Every player's games and win rate",
    ]) {
      expect(screen.queryByText(hint)).toBeNull();
    }
  });

  it("R4335000 the tab row never shrinks, so a long panel on a one-screen page cannot squeeze it out of sight", () => {
    // jsdom lays nothing out: the rule itself. The row scrolls sideways (overflow-x), so its automatic minimum height
    // is 0, and only flex-shrink 0 keeps the one-screen body (index.css) from taking its height.
    const css = readFileSync(resolve(HERE, "../tabs/tabs.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const rule = css.match(/(?:^|\n)\.tabs__tablist\s*\{([^}]*)\}/)?.[1] ?? "";
    expect(rule).toMatch(/overflow-x:\s*auto/);
    expect(rule).toMatch(/flex-shrink:\s*0\s*;/);
  });
});

describe("R2446000 the Cards table's columns", () => {
  it("R2446000 R7324000 R7324001 offers no Cost, Rarity, Keywords or Your stats column, toggle or sort, signed in with local stats", async () => {
    window.localStorage.setItem(
      SESSION_STORAGE_KEY,
      JSON.stringify({ accessToken: "active-token", refreshToken: "refresh", expiresAt: 9999999999 }),
    );
    recordGame({ ...EMPTY_LOG, seen: ["core-001"], played: { "core-001": 5 } }, "win");

    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    // R7324000: no Decisiveness or Win rate; R7324001: AI competence.
    expect(within(table).getAllByRole("columnheader").map((th) => th.textContent?.replace(/[↑↓]/g, "").trim())).toEqual([
      "Card",
      "Name",
      "Games",
      "Tier",
      "Adjusted",
      "AI competence",
      "Play rate",
    ]);
    for (const label of ["Cost", "Rarity", "Keywords", "Your stats"]) {
      expect(screen.queryByLabelText(label)).toBeNull();
    }
    expect(screen.queryByText(/5×/)).toBeNull();
    expect(
      within(screen.getByTestId(statsTestid.sortSelect))
        .getAllByRole("option")
        .map((option) => option.getAttribute("value")),
    ).toEqual(["name", "games", "tier", "adjustedWinRate", "aiCompetence", "playRate"]);
  });

  it("R2446000 R2777000 R3184000 an old address's sort by cost, rarity, keyword, When drawn, Drawn vs not drawn, Radiant or Normal opens on the default sort, adjusted win rate descending", async () => {
    for (const gone of ["cost", "rarity", "keyword", "drawnWinRate", "drawnDelta", "radiantWinRate", "normalWinRate"]) {
      at(`/stats?sort=${gone}&dir=asc`);
      render(<StatsRoute />);

      const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
      expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
      expect(screen.getByTestId(statsTestid.sortDir)).toHaveTextContent("↓");
      expect(within(table).getByRole("columnheader", { name: /Adjusted/ })).toHaveAttribute("aria-sort", "descending");
      expect([...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"))).toEqual([
        "core-001",
        "core-003",
        "core-002",
      ]);
      await waitFor(() => expect(window.location.search).toBe(""), SLOW);
      cleanup();
    }
  });

  it("R2446000 the rarity, cost and keyword filters stay: the address sets them and the server is asked for rarity and cost", async () => {
    asDev();
    const user = userEvent.setup();
    at("/stats?rarity=Rare&cost=2&keyword=Taunt");
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.screen, undefined, SLOW);
    expect(screen.getByLabelText("Filter by rarity")).toHaveValue("Rare");
    expect(screen.getByLabelText("Filter by cost")).toHaveValue("2");
    expect(screen.getByLabelText("Filter by keyword")).toHaveValue("Taunt");
    await waitFor(
      () =>
        expect(requested("/api/stats/cards").map((url) => [url.searchParams.get("rarity"), url.searchParams.get("cost")])).toContainEqual([
          "Rare",
          "2",
        ]),
      SLOW,
    );

    await user.selectOptions(screen.getByLabelText("Filter by cost"), "3");
    await waitFor(() => expect(requested("/api/stats/cards").some((url) => url.searchParams.get("cost") === "3")).toBe(true), SLOW);
    const params = new URLSearchParams(window.location.search);
    expect(params.get("rarity")).toBe("Rare");
    expect(params.get("cost")).toBe("3");
    expect(params.get("keyword")).toBe("Taunt");
  });

  it("an unknown cost in the address reads as All costs: nothing is asked of the server and the address drops it on the next change", async () => {
    asDev();
    for (const asked of ["abc", "3.5", "7", "-1", "03", "X", "NaN"]) {
      const user = userEvent.setup();
      at(`/stats?cost=${asked}`);
      render(<StatsRoute />);

      await screen.findByTestId(statsTestid.screen, undefined, SLOW);
      expect(screen.getByLabelText("Filter by cost")).toHaveValue("");
      await waitFor(() => expect(requested("/api/stats/cards").length).toBeGreaterThan(0), SLOW);
      expect(requested("/api/stats/cards").every((url) => !url.searchParams.has("cost"))).toBe(true);

      await user.selectOptions(screen.getByLabelText("Filter by rarity"), "Rare");
      await waitFor(() => expect(new URLSearchParams(window.location.search).get("rarity")).toBe("Rare"), SLOW);
      expect(new URLSearchParams(window.location.search).has("cost")).toBe(false);
      expect(requested("/api/stats/cards").every((url) => !url.searchParams.has("cost"))).toBe(true);
      cleanup();
    }
  });

  it("an empty cost in the address reads as All costs", async () => {
    asDev();
    at("/stats?cost=");
    render(<StatsRoute />);

    await screen.findByTestId(statsTestid.screen, undefined, SLOW);
    expect(screen.getByLabelText("Filter by cost")).toHaveValue("");
    await waitFor(() => expect(requested("/api/stats/cards").length).toBeGreaterThan(0), SLOW);
    expect(requested("/api/stats/cards").every((url) => !url.searchParams.has("cost"))).toBe(true);
  });

  it("each offered cost, 0 to 6 and x, still filters: the dropdown shows it and the server is asked for it", async () => {
    asDev();
    for (const asked of ["0", "1", "2", "3", "4", "5", "6", "x"]) {
      at(`/stats?cost=${asked}`);
      render(<StatsRoute />);

      await screen.findByTestId(statsTestid.screen, undefined, SLOW);
      expect(screen.getByLabelText("Filter by cost")).toHaveValue(asked);
      await waitFor(() => expect(requested("/api/stats/cards").some((url) => url.searchParams.get("cost") === asked)).toBe(true), SLOW);
      cleanup();
    }
  });
});

describe("R2089000 R3324002 R8229000 the Created cards and the Tokens group", () => {
  beforeEach(() => {
    asDev();
  });

  /** Advanced's Tokens group on Only or Show. */
  async function openTokens(mode: "show" | "only" = "only"): Promise<void> {
    await openAdvanced();
    fireEvent.click(screen.getByTestId(mode === "only" ? statsTestid.tokensOnly : statsTestid.tokensShow));
  }

  /** A Created card's row. */
  function created(id: string, name: string, games: number) {
    return {
      id,
      name,
      cost: 1,
      rarity: "Token",
      set: "Core",
      games,
      hasEnoughGames: games >= 20,
      window: { from: "0.2.0", liveGames: 412, source: "provisional", counted: ["0.2.0"] },
    };
  }

  /** 55 seats. */
  const RUSH = { ...created("core-t-rush", "Rush Token", 55), tier: "B", adjustedWinRate: 0.521 };
  /** 40 seats. */
  const SHEEP = { ...created("core-t-sheep", "Sheep Token", 40), tier: "A", adjustedWinRate: 0.533 };
  /** 12 seats, below the floor. */
  const GHOUL = { ...created("core-t-ghoul", "Ghoul Token", 12), tier: null, adjustedWinRate: 0.6 };
  /** The Coin, a catalog token. */
  const COIN = { ...created("core-t-coin", "The Coin", 40), cost: 0, tier: "D", adjustedWinRate: 0.471 };
  /** A Created copy of a deck card. */
  const COPY = { ...created("core-001", "Spark Pup", 30), tier: "C", adjustedWinRate: 0.49 };

  function serveCards(body: unknown): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const answer = url.pathname === "/api/stats/cards" ? body : {};
        return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
      }),
    );
  }

  function rowsOf(table: HTMLElement): { ids: (string | null)[]; cells: string[][] } {
    const rows = [...table.querySelectorAll("tbody tr")];
    return {
      ids: rows.map((row) => row.getAttribute("data-card-id")),
      cells: rows.map((row) => [...row.querySelectorAll("td")].map((td) => td.textContent ?? "")),
    };
  }

  const cardsTable = (): HTMLElement => screen.getByTestId(statsTestid.cardsTable);
  const headerOf = (label: string): HTMLElement => within(cardsTable()).getByRole("columnheader", { name: new RegExp(`^${label}`) });
  const idsOf = (): (string | null)[] => rowsOf(cardsTable()).ids;
  const DECK = ["core-001", "core-003", "core-002"];

  const COLUMNS = ["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate"];
  const headers = (): string[] => within(cardsTable()).getAllByRole("columnheader").map((th) => (th.textContent ?? "").trim());

  /** R7324001: a card's AI competence as its cell prints it. */
  function aiText(id: string): string {
    const competence = aiCompetence(id);
    return competence === null ? "—" : `${competence.percent}%`;
  }

  it("R3887000 the Tokens group lists a catalog card as plain text, The Coin among them", async () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN, COPY] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();
    const rowOf = (id: string): HTMLElement => {
      const row = cardsTable().querySelector(`tr[data-card-id="${id}"]`);
      if (row === null) throw new Error(`no row for ${id}`);
      return row as HTMLElement;
    };

    const rush = within(rowOf("core-t-rush")).getByTestId(statsTestid.plainCard);
    expect(rush).toHaveTextContent(readerName(CATALOG["core-t-rush"]!));
    expect(within(rowOf("core-001")).getByTestId(statsTestid.plainCard)).toHaveAttribute("data-card-id", "core-001");
    const coin = within(rowOf("core-t-coin")).getByTestId(statsTestid.plainCard);
    expect(coin).toHaveAttribute("data-card-id", "core-t-coin");
  });

  it("R8229000 Plain text lists the tokens the table lists", async () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN] });
    at("/stats?tokens=only");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const listed = idsOf();
    expect(listed.toSorted()).toEqual(["core-t-coin", "core-t-rush"]);
    const plain = within(cardsTable()).getAllByTestId(statsTestid.plainCard);
    expect(plain.map((card) => card.getAttribute("data-card-id")).toSorted()).toEqual(listed.toSorted());
  });

  it("R2089000 R2370000 R3324002 R4082000 R4155000 R4279001 R8229000 Only lists the tokens and the other Created cards in the deck table's columns, each with its tier and adjusted, and Show adds the deck cards", async () => {
    const tiers = { center: 0, spread: 0.03, cards: 40, baseline: 0.5, bandLow: 0.45, bandHigh: 0.55 };
    const field = { center: 0.052, spread: 0.041, cards: 36, baseline: 0.552 };
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, tiers: { ...tiers, created: field }, created: [RUSH, COIN, SHEEP, COPY, GHOUL] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(idsOf()).toEqual(DECK);
    await openTokens();

    expect(headers()).toEqual(COLUMNS);
    expect(screen.queryByTestId("stats-tokens-panel")).toBeNull();
    expect(screen.queryByRole("heading", { name: "Other created cards" })).toBeNull();
    expect(screen.queryByText(/Each needs 20 games/)).toBeNull();
    expect(screen.queryByText(/generated and Discovered cards/)).toBeNull();
    expect(screen.queryByText(/against the other Created cards/)).toBeNull();
    const rushRow = cardsTable().querySelector('tr[data-card-id="core-t-rush"]') as HTMLElement;
    expect(rushRow.querySelector(".stats-card-thumb-badge")).toHaveTextContent("1");
    expect(rushRow.querySelector(".stats-card-name-link")).toHaveTextContent("Rush Token");
    const coinRow = cardsTable().querySelector('tr[data-card-id="core-t-coin"]') as HTMLElement;
    expect(coinRow.querySelector(".stats-card-thumb-badge")).toHaveTextContent("0");
    expect(rowsOf(cardsTable())).toEqual({
      ids: ["core-t-sheep", "core-t-rush", "core-001", "core-t-coin", "core-t-ghoul"],
      cells: [
        ["1", "Sheep Token", "40", "A", "53.3%", "—", "—", aiText("core-t-sheep"), "—"],
        ["1", "Rush Token", "55", "B", "52.1%", "—", "—", aiText("core-t-rush"), "—"],
        ["1", "Spark Pup", "30", "C", "49.0%", "—", "—", aiText("core-001"), "—"],
        ["0", "The Coin", "40", "D", "47.1%", "—", "—", aiText("core-t-coin"), "—"],
        ["1", "Ghoul Token", "12", "—", "—", "not enough games", "—", aiText("core-t-ghoul"), "—"],
      ],
    });

    fireEvent.click(headerOf("Games"));
    expect(idsOf()).toEqual(["core-t-rush", "core-t-sheep", "core-t-coin", "core-001", "core-t-ghoul"]);

    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "rush" } });
    expect(idsOf()).toEqual(["core-t-rush"]);
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "coin" } });
    expect(idsOf()).toEqual(["core-t-coin"]);
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "zzz" } });
    expect(screen.getByText("No tokens or created cards match the selected filters.")).toBeInTheDocument();
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "rush" } });

    fireEvent.click(screen.getByTestId(statsTestid.tokensHide));
    expect(screen.getByText("No cards match the selected filters.")).toBeInTheDocument();
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "" } });
    expect(idsOf()).toEqual(DECK);
    expect(cardsTable().querySelector('[data-card-id="core-t-rush"]')).toBeNull();

    fireEvent.change(screen.getByTestId(statsTestid.sortSelect), { target: { value: "adjustedWinRate" } });
    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    expect(idsOf()).toEqual(["core-001", "core-t-sheep", "core-t-rush", "core-001", "core-003", "core-t-coin", "core-t-ghoul", "core-002"]);

    fireEvent.click(screen.getByTestId(statsTestid.tabSets));
    const sets = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    expect(sets).not.toHaveTextContent("Rush Token");
  });

  it("R8229000 the page shows four tabs: Cards, Sets, Players, Experimental, and a player sees three", async () => {
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Cards", "Sets", "Players", "Experimental"]);
    expect(screen.queryByText("Tokens")).toBeNull();
    cleanup();

    window.localStorage.clear();
    at("/stats?tokens=only");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Cards", "Sets", "Players"]);
    expect(screen.queryByTestId(statsTestid.advancedToggle)).toBeNull();
  });

  it("R8229000 Advanced's Tokens group is Hide, Show, Only with Hide selected; Hide lists no token, Show deck cards and tokens, Only tokens and no deck card, in the table and the grid", async () => {
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, SHEEP] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();

    const group = screen.getByRole("group", { name: "Tokens" });
    expect(screen.getByTestId(statsTestid.advancedPanel)).toContainElement(group);
    const buttons = within(group).getAllByRole("button");
    expect(buttons.map((button) => button.textContent)).toEqual(["Hide", "Show", "Only"]);
    expect(buttons.map((button) => button.getAttribute("aria-pressed"))).toEqual(["true", "false", "false"]);
    expect(buttons).toEqual([
      screen.getByTestId(statsTestid.tokensHide),
      screen.getByTestId(statsTestid.tokensShow),
      screen.getByTestId(statsTestid.tokensOnly),
    ]);
    expect(idsOf()).toEqual(DECK);
    expect(screen.queryByTestId(statsTestid.advancedCount)).toBeNull();

    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    expect(idsOf().toSorted()).toEqual([...DECK, "core-t-rush", "core-t-sheep"].toSorted());
    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    expect(idsOf().toSorted()).toEqual(["core-t-rush", "core-t-sheep"]);

    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const gridIds = (): (string | null)[] =>
      [...screen.getByTestId(statsTestid.cardsGrid).querySelectorAll("li")].map((li) => li.getAttribute("data-card-id"));
    await screen.findByTestId(statsTestid.cardsGrid, undefined, SLOW);
    expect(gridIds().toSorted()).toEqual(["core-t-rush", "core-t-sheep"]);
    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    expect(gridIds().toSorted()).toEqual([...DECK, "core-t-rush", "core-t-sheep"].toSorted());
    fireEvent.click(screen.getByTestId(statsTestid.tokensHide));
    expect(gridIds()).toEqual(DECK);

    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    fireEvent.click(screen.getByTestId(statsTestid.advancedToggle));
    expect(screen.getByTestId(statsTestid.advancedCount)).toHaveTextContent("1");
    fireEvent.click(screen.getByTestId(statsTestid.advancedToggle));
    fireEvent.click(screen.getByTestId(statsTestid.advancedReset));
    expect(screen.getByTestId(statsTestid.tokensHide)).toHaveAttribute("aria-pressed", "true");
    expect(gridIds()).toEqual(DECK);
  });

  it("R8229000 tokens=show|only round-trips through the address, Hide leaves it out, and ?tab=tokens opens Cards with Only (address rewritten to tokens=only)", async () => {
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const param = (): string | null => new URLSearchParams(window.location.search).get("tokens");
    expect(param()).toBeNull();
    await openAdvanced();
    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    await waitFor(() => expect(param()).toBe("show"), SLOW);
    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    await waitFor(() => expect(param()).toBe("only"), SLOW);
    fireEvent.click(screen.getByTestId(statsTestid.tokensHide));
    await waitFor(() => expect(param()).toBeNull(), SLOW);
    cleanup();

    for (const [address, listed] of [
      ["/stats?tokens=show", [...DECK, "core-t-rush"].toSorted()],
      ["/stats?tokens=only", ["core-t-rush"]],
      ["/stats?tokens=nonsense", DECK.toSorted()],
    ] as const) {
      at(address);
      render(<StatsRoute />);
      await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
      expect(idsOf().toSorted()).toEqual(listed);
      expect(screen.queryByTestId(statsTestid.advancedPanel) !== null).toBe(!address.endsWith("nonsense"));
      cleanup();
    }

    at("/stats?tab=tokens");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.tabCards)).toHaveAttribute("aria-selected", "true");
    expect(idsOf()).toEqual(["core-t-rush"]);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("tokens")).toBe("only"), SLOW);
    expect(new URLSearchParams(window.location.search).has("tab")).toBe(false);
    expect(screen.getByTestId(statsTestid.tokensOnly)).toHaveAttribute("aria-pressed", "true");
  });

  it("R8229000 a player's page reads tokens as Hide", async () => {
    window.localStorage.clear();
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH] });
    at("/stats?tokens=only");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(idsOf()).toEqual(DECK);
    await waitFor(() => expect(window.location.search).not.toContain("tokens="), SLOW);
  });

  it("R3324002 no Show tokens checkbox, and an old address's tokens=1 opens the page as any other", async () => {
    at("/stats?tokens=1");
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN, COPY] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.queryByText("Show tokens")).toBeNull();
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(idsOf()).toEqual(DECK);
    await waitFor(() => expect(window.location.search).not.toContain("tokens="), SLOW);
  });

  it("R2089000 R3324002 R4279001 R8229000 Only says so when the response has no Created card or none matches, and lists what there is", async () => {
    // R7364000
    const none = "No token or created card has games on this patch yet.";
    at("/stats?tokens=only");
    render(<StatsRoute />);
    await screen.findByText(none, undefined, SLOW);
    expect(screen.queryByTestId(statsTestid.cardsTable)).toBeNull();
    cleanup();

    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [] });
    at("/stats?tokens=only");
    render(<StatsRoute />);
    await screen.findByText(none, undefined, SLOW);
    cleanup();
    clearReadCache();
    asDev();

    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [COIN] });
    at("/stats?tokens=only");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(idsOf()).toEqual(["core-t-coin"]);
    expect(screen.queryByText(none)).toBeNull();
    cleanup();
    clearReadCache();
    asDev();
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [] });
    at("/stats?tokens=show");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(idsOf()).toEqual(DECK);
  });

  it("R4155000 R8229000 a token row opens the drill-down and ?card=: a token's face and figures, The Coin's face and figures with empty deck-only sections", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/cards") {
          return Promise.resolve(
            new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN] }), { status: 200 }),
          );
        }
        if (url.pathname.startsWith("/api/stats/cards/")) {
          const id = decodeURIComponent(url.pathname.slice("/api/stats/cards/".length));
          return Promise.resolve(
            new Response(
              JSON.stringify({
                card: {
                  id,
                  name: id === "core-t-coin" ? "The Coin" : "Rush Token",
                  cost: id === "core-t-coin" ? 0 : 1,
                  rarity: "Token",
                },
                patches: [],
                byTurn: [],
                coPlayed: [],
              }),
              { status: 200 },
            ),
          );
        }
        return Promise.resolve(new Response("{}", { status: 200 }));
      }),
    );
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();

    const rushRow = cardsTable().querySelector('tr[data-card-id="core-t-rush"]') as HTMLElement;
    fireEvent.click(rushRow);
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    expect(new URLSearchParams(window.location.search).get("card")).toBe("core-t-rush");
    expect(modal.querySelector(".stats-drilldown-face")).not.toBeNull();
    expect(within(modal).getByText("Win rate by turn played")).toBeInTheDocument();
    expect(within(modal).getByText("No games recorded with this card played.")).toBeInTheDocument();
    expect(within(modal).getByText("No co-played cards recorded.")).toBeInTheDocument();
    expect(within(modal).queryByText(DETAILS_MISSING)).toBeNull();

    press("Escape");
    expect(screen.queryByTestId(statsTestid.drillDownModal)).toBeNull();
    expect(new URLSearchParams(window.location.search).has("card")).toBe(false);

    const coinRow = cardsTable().querySelector('tr[data-card-id="core-t-coin"]') as HTMLElement;
    fireEvent.keyDown(coinRow, { key: "Enter" });
    const coinModal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    expect(new URLSearchParams(window.location.search).get("card")).toBe("core-t-coin");
    expect(coinModal.querySelector(".stats-drilldown-face")).not.toBeNull();
    expect(within(coinModal).getByText("Win rate by turn played")).toBeInTheDocument();
    expect(within(coinModal).getByText("No games recorded with this card played.")).toBeInTheDocument();
    expect(within(coinModal).getByText("No co-played cards recorded.")).toBeInTheDocument();
    expect(within(coinModal).queryByText(DETAILS_MISSING)).toBeNull();
  });

  it("R4155000 the Columns toggle hides Games in the token rows' table too", async () => {
    const user = userEvent.setup();
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN, COPY] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();
    expect(headers()).toContain("Games");

    await user.click(screen.getByTestId(statsTestid.columnGames));
    expect(headers()).toEqual(["Card", "Name", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate"]);

    await user.click(screen.getByTestId(statsTestid.columnGames));
    expect(headers()).toEqual(COLUMNS);
  });

  it("R4083000 R8229000 the Cards tab's sort select, direction and headers sort the token rows, in the address, and a figure a token lacks sorts last either way", async () => {
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN, SHEEP, COPY, GHOUL] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();
    const select = screen.getByTestId(statsTestid.sortSelect);

    expect(select).toHaveValue("adjustedWinRate");
    expect(screen.getByTestId(statsTestid.sortDir)).toHaveTextContent("↓");
    expect(idsOf()).toEqual(["core-t-sheep", "core-t-rush", "core-001", "core-t-coin", "core-t-ghoul"]);

    fireEvent.change(select, { target: { value: "games" } });
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sort")).toBe("games"), SLOW);
    expect(idsOf()).toEqual(["core-t-rush", "core-t-sheep", "core-t-coin", "core-001", "core-t-ghoul"]);
    expect(headerOf("Games")).toHaveAttribute("aria-sort", "descending");

    fireEvent.click(screen.getByTestId(statsTestid.sortDir));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("dir")).toBe("asc"), SLOW);
    expect(idsOf()).toEqual(["core-t-ghoul", "core-001", "core-t-sheep", "core-t-coin", "core-t-rush"]);

    fireEvent.click(headerOf("Tier"));
    expect(select).toHaveValue("tier");
    expect(screen.getByTestId(statsTestid.sortDir)).toHaveTextContent("↓");
    expect(idsOf()).toEqual(["core-t-sheep", "core-t-rush", "core-001", "core-t-coin", "core-t-ghoul"]);

    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    for (const [column, dir, deck] of [
      ["winRate", "desc", ["core-001", "core-003"]],
      ["winRate", "asc", ["core-001", "core-003"]],
      ["playRate", "desc", DECK],
      ["playRate", "asc", DECK],
    ] as const) {
      fireEvent.change(select, { target: { value: column } });
      if (screen.getByTestId(statsTestid.sortDir).textContent !== (dir === "desc" ? "↓" : "↑")) {
        fireEvent.click(screen.getByTestId(statsTestid.sortDir));
      }
      expect(idsOf().slice(0, deck.length).toSorted()).toEqual([...deck].toSorted());
    }
  });

  it("R4083000 R8229000 Grid shows each token as the deck grid does, with its tier chip and Adjusted, and no Win rate figure", async () => {
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, COIN, GHOUL, COPY] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();

    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid, undefined, SLOW);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("view")).toBe("grid"), SLOW);
    expect(screen.queryByTestId(statsTestid.cardsTable)).toBeNull();
    expect(screen.queryByText("Columns")).toBeNull();
    expect([...grid.querySelectorAll("li")].map((li) => li.getAttribute("data-card-id"))).toEqual([
      "core-t-rush",
      "core-001",
      "core-t-coin",
      "core-t-ghoul",
    ]);

    const rush = grid.querySelector('li[data-card-id="core-t-rush"]') as HTMLElement;
    expect(rush.querySelector(".stats-grid-face")).not.toBeNull();
    expect(within(rush).getByTestId(statsTestid.tierCell)).toHaveTextContent("B");
    expect(rush).toHaveTextContent("52.1%");
    const figure = (label: string): string => within(rush).getByText(label).nextElementSibling?.textContent ?? "";
    expect(figure("Win rate")).toBe("—");
    const ghoul = grid.querySelector('li[data-card-id="core-t-ghoul"]') as HTMLElement;
    expect(ghoul.querySelector("dd:nth-of-type(2)")).toHaveTextContent("—");
  });

  it("R4083000 R8229000 Show 95% ranges puts each token's Adjusted range and tier fit under them", async () => {
    const tiers = { center: 0, spread: 0.03, cards: 40, baseline: 0.5, bandLow: 0.45, bandHigh: 0.55 };
    // B is 50% to 52.5% of the band: 2.5 of the range's 6.2 points, 40%.
    const ranged = { ...RUSH, adjustedLow: 0.49, adjustedHigh: 0.552 };
    const few = { ...GHOUL, adjustedLow: 0.4, adjustedHigh: 0.7 };
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, tiers, created: [ranged, few] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();
    expect(screen.queryByTestId(statsTestid.adjustedRange)).toBeNull();

    fireEvent.click(screen.getByTestId(statsTestid.rangesToggle));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("ranges")).toBe("1"), SLOW);
    const rush = cardsTable().querySelector('tr[data-card-id="core-t-rush"]') as HTMLElement;
    expect(within(rush).getByTestId(statsTestid.adjustedRange)).toHaveTextContent("49.0–55.2%");
    expect(within(rush).getByTestId(statsTestid.tierFit)).toHaveTextContent("40%");
    const ghoul = cardsTable().querySelector('tr[data-card-id="core-t-ghoul"]') as HTMLElement;
    expect(within(ghoul).queryByTestId(statsTestid.adjustedRange)).toBeNull();
    expect(within(ghoul).queryByTestId(statsTestid.tierFit)).toBeNull();
  });

  it("R4083000 R8229000 the keyword filter applies to the token rows", async () => {
    serveCards({ ...MOCK_CARD_STATS_PROVISIONAL, created: [RUSH, SHEEP, GHOUL, COPY] });
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openTokens();

    fireEvent.change(screen.getByLabelText("Filter by keyword"), { target: { value: "Rush" } });
    expect(idsOf()).toEqual(["core-t-rush"]);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("keyword")).toBe("Rush"), SLOW);
  });

  it("R4155000 no explanatory paragraph renders on the Cards (tokens listed), Sets or Players tabs", async () => {
    const user = userEvent.setup();
    const tiers = { center: 0.021, spread: 0.034, cards: 412, baseline: 0.4875, bandLow: 0.45, bandHigh: 0.55 };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/cards") {
          return Promise.resolve(
            new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, tiers, created: [RUSH, COIN] }), { status: 200 }),
          );
        }
        if (url.pathname === "/api/stats/players") {
          return Promise.resolve(new Response(JSON.stringify(MOCK_PLAYERS), { status: 200 }));
        }
        return Promise.resolve(new Response("{}", { status: 200 }));
      }),
    );
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();

    for (const words of [
      /nerf candidate/,
      /Read against .* cards/,
      /almost never left undrawn/,
      /Tokens made during/,
      /generated and Discovered cards/,
      /Win rate is of the seats/,
      /against the other Created cards/,
      /Counted over/,
    ]) {
      expect(screen.queryByText(words)).toBeNull();
    }
    expect(screen.getByTestId(statsTestid.gamesFew)).toHaveTextContent("Not enough games on this patch yet.");

    await user.click(screen.getByTestId(statsTestid.rangesToggle));
    expect(screen.queryByText(/true rate most likely/)).toBeNull();
    await user.click(screen.getByTestId(statsTestid.rangesToggle));

    await user.click(screen.getByTestId(statsTestid.tokensOnly));
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    for (const words of [/Tokens made during/, /generated and Discovered cards/, /Win rate is of the seats/, /against the other Created cards/]) {
      expect(screen.queryByText(words)).toBeNull();
    }

    await user.click(screen.getByTestId(statsTestid.tabSets));
    await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    expect(screen.queryByText(/How each set's cards do/)).toBeNull();
    expect(screen.queryByText(/marks the highest win rate/)).toBeNull();

    await user.click(screen.getByTestId(statsTestid.tabPlayers));
    await screen.findByTestId(statsTestid.playersTable, undefined, SLOW);
    expect(screen.queryByText(/public by default/)).toBeNull();
  });
});

describe("R2125000 the Cards tab opens on its last table", () => {
  it("R2125000 the Cards tab draws its kept table at once and keeps it when the read behind it fails", async () => {
    rememberRead(null, cardStatsPath({ mode: "all" }), MOCK_CARD_STATS_CLEARED);
    // R3206000: an answer inside the window needs no read behind it; this one is as old as a past visit's.
    expireRead(null, cardStatsPath({ mode: "all" }));
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    expect(screen.queryByText("Loading card statistics…")).not.toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.cardsTable)).toBeInTheDocument();
    await waitFor(() => expect(held).toHaveLength(1), SLOW);

    await act(async () => {
      held[0]!.answer({}, 503);
    });
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));

    expect(screen.queryByText("Failed to load card statistics.")).not.toBeInTheDocument();
    expect(screen.queryByText("Loading card statistics…")).not.toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.cardsTable)).toBeInTheDocument();
  });

  it("R2125000 a filter with no kept table waits behind its skeleton, a kept one draws at once", async () => {
    asDev();
    rememberRead(null, cardStatsPath({ mode: "all" }), MOCK_CARD_STATS_CLEARED);
    // R3206000: an answer inside the window needs no read behind it; this one is as old as a past visit's.
    expireRead("dev-token", cardStatsPath({ mode: "all" }));
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);
    await waitFor(() => expect(held).toHaveLength(1), SLOW);

    await openAdvanced();
    fireEvent.change(screen.getByTestId(statsTestid.modeSelect), { target: { value: "bo1" } });
    await waitFor(() => expect(held).toHaveLength(2), SLOW);

    expect(screen.getByText("Loading card statistics…")).toBeInTheDocument();
  });
});

describe("#4511 the statistics grid builds each card's face once", () => {
  afterEach(() => {
    faceCalls.length = 0;
    resetLocaleForTests();
  });

  it("#4511 typing a letter into the grid search builds no face for a card that was already listed, and a language switch rebuilds every face", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);

    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    await screen.findByTestId(statsTestid.cardsGrid, undefined, SLOW);

    const listed = ["core-001", "core-002", "core-003"];
    const gridCalls = (id: string): number =>
      faceCalls.filter((request) => request.call === "card" && request.source.defId === id).length;
    for (const id of listed) expect(gridCalls(id)).toBeGreaterThan(0);
    faceCalls.length = 0;

    // Every mock card's name holds an "a", so all three stay listed.
    await user.type(screen.getByTestId(statsTestid.searchInput), "a");
    for (const id of listed) {
      expect(screen.getByTestId(statsTestid.cardsGrid).querySelector(`[data-card-id="${id}"]`)).not.toBeNull();
    }
    expect(faceCalls.filter((request) => request.call === "card")).toHaveLength(0);

    await act(async () => {
      await setLocale("zh-CN");
    });
    for (const id of listed) expect(gridCalls(id)).toBeGreaterThan(0);
  });
});

describe("R4673000 R4673001 the Face control", () => {
  beforeEach(() => {
    asDev();
  });

  function faced(rows: Record<string, object>, tiers: object, created: object[]) {
    return {
      ...MOCK_CARD_STATS_PROVISIONAL,
      cards: MOCK_CARD_STATS_PROVISIONAL.cards.map((card) => ({ ...card, ...rows[card.id] })),
      tiers,
      created,
    };
  }

  /** Rush Token, a Created card, on one face: `games` seats used a copy of it. */
  function rush(games: number, tier: string, adjustedWinRate: number) {
    return {
      id: "core-t-rush",
      name: "Rush Token",
      cost: 1,
      rarity: "Token",
      set: "Core",
      games,
      tier,
      adjustedWinRate,
      hasEnoughGames: true,
      window: { from: "0.2.0", liveGames: 412, source: "provisional", counted: ["0.2.0"] },
    };
  }

  // All: Spark Pup A and Aqua Warden C on the band 45% to 55%.
  const ALL = faced(
    {
      "core-001": { adjustedWinRate: 0.534, adjustedLow: 0.53, adjustedHigh: 0.538, tier: "A" },
      "core-003": { adjustedWinRate: 0.486, adjustedLow: 0.48, adjustedHigh: 0.49, tier: "C" },
    },
    { center: 0.02, spread: 0.03, cards: 40, baseline: 0.5, bandLow: 0.45, bandHigh: 0.55 },
    [rush(55, "B", 0.521)],
  );
  // Radiant, on a band of its own (40% to 60%): Aqua Warden S over Spark Pup A, Lava Hound still short of games.
  const RADIANT = faced(
    {
      "core-001": { games: 20, winRate: 0.7, adjustedWinRate: 0.58, adjustedLow: 0.56, adjustedHigh: 0.6, tier: "A" },
      "core-002": { games: 4, winRate: 0.75, hasEnoughGames: false },
      "core-003": { games: 25, winRate: 0.72, adjustedWinRate: 0.62, adjustedLow: 0.61, adjustedHigh: 0.63, tier: "S" },
    },
    { center: 0.14, spread: 0.05, cards: 40, baseline: 0.5, bandLow: 0.4, bandHigh: 0.6 },
    [rush(20, "S", 0.61)],
  );
  // Normal: Lava Hound B over Spark Pup C, Aqua Warden short of games.
  const NORMAL = faced(
    {
      "core-001": { games: 30, winRate: 0.5, adjustedWinRate: 0.49, adjustedLow: 0.47, adjustedHigh: 0.51, tier: "C" },
      "core-002": { games: 25, winRate: 0.56, adjustedWinRate: 0.52, adjustedLow: 0.5, adjustedHigh: 0.54, tier: "B", hasEnoughGames: true },
      "core-003": { games: 5, winRate: 0.4, hasEnoughGames: false },
    },
    { center: 0.02, spread: 0.03, cards: 40, baseline: 0.5, bandLow: 0.45, bandHigh: 0.55 },
    [rush(35, "C", 0.49)],
  );

  /** A card's Normal and Radiant figures and the gap between them, both faces over the floor. */
  const FACES_SEEN = {
    normal: { games: 30, adjustedWinRate: 0.512, adjustedLow: 0.48, adjustedHigh: 0.544, tier: "B", hasEnoughGames: true },
    radiant: { games: 25, adjustedWinRate: 0.58, adjustedLow: 0.552, adjustedHigh: 0.608, tier: "A", hasEnoughGames: true },
    gap: { gap: 0.068, low: 0.012, high: 0.124 },
  };
  /** Radiant below the floor: the server's rate is not shown, and there is no gap. */
  const FACES_FEW = {
    normal: { games: 40, adjustedWinRate: 0.495, adjustedLow: 0.47, adjustedHigh: 0.52, tier: "C", hasEnoughGames: true },
    radiant: { games: 4, adjustedWinRate: 0.7, adjustedLow: 0.4, adjustedHigh: 0.9, tier: null, hasEnoughGames: false },
    gap: null,
  };

  /**
   * Answers the card statistics with the face asked for (All when none is), and a card's details with that face's
   * turn (All 1, Normal 2, Radiant 3); Spark Pup's faces are both seen, Aqua Warden's Radiant is short of games, and
   * Lava Hound's details come from a server that sends no faces.
   */
  function serveFaces(): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const face = url.searchParams.get("face");
        const json = (body: unknown): Promise<Response> => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
        if (url.pathname === "/api/stats/cards") return json(face === "radiant" ? RADIANT : face === "normal" ? NORMAL : ALL);
        if (url.pathname.startsWith("/api/stats/cards/")) {
          const id = decodeURIComponent(url.pathname.slice("/api/stats/cards/".length));
          const turn = face === "radiant" ? 3 : face === "normal" ? 2 : 1;
          const details = { ...MOCK_DRILL_DOWN, byTurn: [{ turn, games: 25, winRate: 0.64 }] };
          if (id === "core-002") return json(details);
          return json({ ...details, face: face ?? "all", faces: id === "core-003" ? FACES_FEW : FACES_SEEN });
        }
        return json({});
      }),
    );
  }

  const faceButtons = (): HTMLElement[] =>
    [statsTestid.faceAll, statsTestid.faceNormal, statsTestid.faceRadiant].map((id) => screen.getByTestId(id));
  const pressed = (): (string | null)[] => faceButtons().map((button) => button.getAttribute("aria-pressed"));
  const facesAsked = (): (string | null)[] => requested("/api/stats/cards").map((url) => url.searchParams.get("face"));
  /** The cards table as it stands: a face with no kept answer draws a skeleton while it loads, then a new table. */
  const cardsTable = (): HTMLElement => screen.getByTestId(statsTestid.cardsTable);
  const order = (): (string | null)[] =>
    [...cardsTable().querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"));
  const tiersOf = (scope: HTMLElement): (string | null)[] =>
    within(scope).getAllByTestId(statsTestid.tierCell).map((cell) => cell.textContent);

  it("R4673001 R7324000 the Face control sits in a dev account's Advanced, opens on All asking for no face, and asks for and keeps the face pressed", async () => {
    serveFaces();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();

    // One group named Face in Advanced, its buttons' words alone.
    const group = screen.getByRole("group", { name: "Face" });
    expect(screen.getByTestId(statsTestid.advancedPanel)).toContainElement(group);
    expect(within(group).getAllByRole("button")).toEqual(faceButtons());
    expect(faceButtons().map((button) => button.textContent)).toEqual(["All", "Normal", "Radiant"]);
    for (const button of faceButtons()) {
      expect(button).toHaveClass("stats-view-btn");
      expect(button).toHaveClass("segmented__item");
      expect(button).not.toHaveAttribute("aria-label");
    }

    // All: pressed, and no read asks for a face, so its path is the one it always was.
    expect(pressed()).toEqual(["true", "false", "false"]);
    expect(facesAsked().length).toBeGreaterThan(0);
    expect(facesAsked().every((face) => face === null)).toBe(true);
    expect(requested("/api/stats/cards").map((url) => url.pathname + url.search)).toContain(cardStatsPath({ mode: "all" }));
    expect(window.location.search).not.toContain("face=");

    fireEvent.click(screen.getByTestId(statsTestid.faceNormal));
    await waitFor(() => expect(facesAsked()).toContain("normal"), SLOW);
    expect(pressed()).toEqual(["false", "true", "false"]);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("face")).toBe("normal"), SLOW);

    fireEvent.click(screen.getByTestId(statsTestid.faceRadiant));
    await waitFor(() => expect(facesAsked()).toContain("radiant"), SLOW);
    expect(pressed()).toEqual(["false", "false", "true"]);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("face")).toBe("radiant"), SLOW);

    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(pressed()).toEqual(["false", "false", "true"]);
    expect(new URLSearchParams(window.location.search).get("face")).toBe("radiant");

    // Back to All: the address drops the face, and a read after the kept one's window asks for none.
    expireRead("dev-token", cardStatsPath({ mode: "all" }));
    vi.mocked(fetch).mockClear();
    fireEvent.click(screen.getByTestId(statsTestid.faceAll));
    await waitFor(() => expect(facesAsked().length).toBeGreaterThan(0), SLOW);
    expect(facesAsked().every((face) => face === null)).toBe(true);
    expect(pressed()).toEqual(["true", "false", "false"]);
    await waitFor(() => expect(window.location.search).not.toContain("face="), SLOW);
  });

  it("R4673001 face=radiant in the address opens Radiant on the Cards tab, tokens listed or not, and an unknown face reads All", async () => {
    serveFaces();
    at("/stats?face=radiant");
    const { unmount } = render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(pressed()).toEqual(["false", "false", "true"]);
    expect(facesAsked().length).toBeGreaterThan(0);
    expect(facesAsked().every((face) => face === "radiant")).toBe(true);
    expect(new URLSearchParams(window.location.search).get("face")).toBe("radiant");
    unmount();

    at("/stats?tokens=only&face=radiant");
    const tokens = render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(pressed()).toEqual(["false", "false", "true"]);
    expect(within(table).getByTestId(statsTestid.tierCell)).toHaveTextContent("S");
    tokens.unmount();

    vi.mocked(fetch).mockClear();
    for (const address of ["/stats?face=nonsense", "/stats?face=all"]) {
      at(address);
      const { unmount: leave } = render(<StatsRoute />);
      await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
      await openAdvanced();
      expect(pressed()).toEqual(["true", "false", "false"]);
      await waitFor(() => expect(window.location.search).not.toContain("face="), SLOW);
      leave();
    }
    // All's table was asked for, and never with a face.
    expect(facesAsked().length).toBeGreaterThan(0);
    expect(facesAsked().every((face) => face === null)).toBe(true);
  });

  it("R4673000 R4673001 the table and the grid show each face's rows and tiers", async () => {
    serveFaces();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const row = (id: string): HTMLElement => cardsTable().querySelector<HTMLElement>(`tbody tr[data-card-id="${id}"]`)!;
    const games = (): (string | null)[] =>
      [...cardsTable().querySelectorAll("tbody tr")].map((tr) => tr.querySelectorAll("td")[2]?.textContent ?? null);
    const adjusted = (): (string | null)[] =>
      within(cardsTable()).getAllByTestId(statsTestid.adjustedCell).map((cell) => cell.textContent);
    const tierHeader = (): HTMLElement => within(cardsTable()).getByRole("columnheader", { name: /^Tier/ });
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);
    expect(tiersOf(cardsTable())).toEqual(["A", "C", "—"]);

    // Radiant: its rows, sorted by its adjusted rates, with its games and tiers; Lava Hound still last.
    fireEvent.click(screen.getByTestId(statsTestid.faceRadiant));
    await waitFor(() => expect(order()).toEqual(["core-003", "core-001", "core-002"]), SLOW);
    expect(tiersOf(cardsTable())).toEqual(["S", "A", "—"]);
    expect(adjusted()).toEqual(["62.0%", "58.0%", "—"]);
    expect(games()).toEqual(["25", "20", "4"]);

    // Its ranges and tier fit read its own band: Spark Pup's 56% to 60% is all inside Radiant's A (55% to 60%),
    // where All's A (52.5% to 55%) would hold none of it.
    fireEvent.click(screen.getByTestId(statsTestid.rangesToggle));
    expect(within(row("core-001")).getByTestId(statsTestid.tierFit)).toHaveTextContent("100%");
    expect(within(row("core-001")).getByTestId(statsTestid.adjustedRange)).toHaveTextContent("56.0–60.0%");

    // The sort by tier follows the face's tiers.
    fireEvent.click(tierHeader());
    expect(order()).toEqual(["core-003", "core-001", "core-002"]);
    fireEvent.click(tierHeader());
    expect(order()).toEqual(["core-001", "core-003", "core-002"]);

    // Normal: its own rows and tiers, Aqua Warden now short of games.
    fireEvent.click(screen.getByTestId(statsTestid.faceNormal));
    await waitFor(() => expect(tiersOf(cardsTable())).toContain("B"), SLOW);
    fireEvent.click(within(cardsTable()).getByRole("columnheader", { name: /^Adjusted/ }));
    expect(order()).toEqual(["core-002", "core-001", "core-003"]);
    expect(tiersOf(cardsTable())).toEqual(["B", "C", "—"]);
    expect(games()).toEqual(["25", "30", "5"]);

    // The grid shows the face's tiers too.
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    await screen.findByTestId(statsTestid.cardsGrid, undefined, SLOW);
    const gridTier = (id: string): HTMLElement =>
      within(screen.getByTestId(statsTestid.cardsGrid).querySelector<HTMLElement>(`[data-card-id="${id}"]`)!).getByTestId(
        statsTestid.tierCell,
      );
    expect(gridTier("core-002")).toHaveTextContent("B");
    expect(gridTier("core-003")).toHaveTextContent("—");
    fireEvent.click(screen.getByTestId(statsTestid.faceRadiant));
    await waitFor(() => expect(gridTier("core-003")).toHaveTextContent("S"), SLOW);
    expect(gridTier("core-001")).toHaveTextContent("A");

    fireEvent.click(screen.getByTestId(statsTestid.viewTable));
    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const rushCells = (): (string | null)[] =>
      [...screen.getByTestId(statsTestid.cardsTable).querySelectorAll('tr[data-card-id="core-t-rush"] td')].map((td) => td.textContent);
    // R4552004's Decisiveness, the mock's none "—" (R4673000: All's on every face), then R7324001's AI competence.
    const competence = aiCompetence("core-t-rush");
    const ai = competence === null ? "—" : `${competence.percent}%`;
    expect(rushCells()).toEqual(["1", "Rush Token", "20", "S", "61.0%", "—", "—", ai, "—"]);
    fireEvent.click(screen.getByTestId(statsTestid.faceAll));
    await waitFor(() => expect(rushCells()).toEqual(["1", "Rush Token", "55", "B", "52.1%", "—", "—", ai, "—"]), SLOW);
  });

  it("R4673001 R4676001 a row opens the drill-down on the page's face and patch, with the Normal, Radiant and gap table in Extended statistics on every face, not enough games below the floor", async () => {
    serveFaces();
    at("/stats?patch=0.1.0");
    const { unmount } = render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    const asked = (id: string): Record<string, string> => Object.fromEntries(requested(`/api/stats/cards/${id}`).at(-1)!.searchParams);
    const open = async (id: string): Promise<HTMLElement> => {
      fireEvent.click(cardsTable().querySelector<HTMLElement>(`tbody tr[data-card-id="${id}"]`)!);
      const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
      await within(modal).findByText("Win rate by turn played", undefined, SLOW);
      return modal;
    };
    const close = (): void => {
      fireEvent.click(screen.getByTestId(statsTestid.drillDownClose));
    };
    // R4676001: the faces' figures are Extended statistics' Radiant vs normal, each face's Adjusted, then the gap.
    const line = (modal: HTMLElement): string[] => {
      if (within(modal).getByTestId(statsTestid.extendedToggle).getAttribute("aria-pressed") !== "true") {
        fireEvent.click(within(modal).getByTestId(statsTestid.extendedToggle));
      }
      const adjusted = (id: string): string => within(within(modal).getByTestId(id)).getAllByRole("cell")[1]?.textContent ?? "";
      return [
        adjusted(statsTestid.drillDownFaceNormal),
        adjusted(statsTestid.drillDownFaceRadiant),
        within(modal).getByTestId(statsTestid.drillDownFaceGap).textContent ?? "",
      ];
    };
    const seen = ["51.2%", "58.0%", "Radiant gap +6.8% (+1.2% to +12.4%)"];

    // All: asked for the page's patch and no face; no line under the faces, the figures inside Extended statistics.
    let modal = await open("core-001");
    expect(asked("core-001")).toEqual({ mode: "all", patch: "0.1.0" });
    expect(within(modal).getByText("Turn 1:")).toBeInTheDocument();
    expect(within(modal).queryByTestId(statsTestid.drillDownFaceLine)).toBeNull();
    expect(line(modal)).toEqual(seen);
    expect(within(modal).getByTestId(statsTestid.drillDownFaceLine).closest(".stats-drilldown-details")).not.toBeNull();
    expect(within(modal).queryByTestId(statsTestid.drillDownFaceShown)).toBeNull();
    close();

    // Radiant: the row opens on Radiant and the patch, its details that face's alone, the same line.
    fireEvent.click(screen.getByTestId(statsTestid.faceRadiant));
    await waitFor(() => expect(order()).toEqual(["core-003", "core-001", "core-002"]), SLOW);
    modal = await open("core-001");
    expect(asked("core-001")).toEqual({ mode: "all", face: "radiant", patch: "0.1.0" });
    expect(within(modal).getByText("Turn 3:")).toBeInTheDocument();
    expect(within(modal).getByTestId(statsTestid.drillDownFaceShown)).toHaveTextContent("Radiant faces only");
    expect(line(modal)).toEqual(seen);
    close();

    // Normal, on a card whose Radiant face is short of games: no Radiant rate though the server sent one, and no gap.
    fireEvent.click(screen.getByTestId(statsTestid.faceNormal));
    await waitFor(() => expect(order()).toEqual(["core-002", "core-001", "core-003"]), SLOW);
    modal = await open("core-003");
    expect(asked("core-003")).toEqual({ mode: "all", face: "normal", patch: "0.1.0" });
    expect(within(modal).getByText("Turn 2:")).toBeInTheDocument();
    expect(within(modal).getByTestId(statsTestid.drillDownFaceShown)).toHaveTextContent("Normal faces only");
    expect(line(modal)).toEqual(["49.5%", "not enough games", "Radiant gap not enough games"]);
    close();

    // A server that sends no faces draws no table.
    modal = await open("core-002");
    fireEvent.click(within(modal).getByTestId(statsTestid.extendedToggle));
    expect(within(modal).queryByTestId(statsTestid.drillDownFaceLine)).toBeNull();
    close();
    unmount();

    // On the newest patch the details ask for no patch.
    at("/stats?face=radiant");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.click(screen.getByText("Spark Pup"));
    modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await within(modal).findByText("Win rate by turn played", undefined, SLOW);
    expect(asked("core-001")).toEqual({ mode: "all", face: "radiant" });
  });

  it("R4673001 the Sets tab reads the face", async () => {
    const card = (id: string, name: string, set: string, wins: number, games: number) => ({
      ...MOCK_CARD_STATS_PROVISIONAL.cards[0]!,
      id,
      name,
      set,
      games,
      winRate: wins / games,
      hasEnoughGames: true,
    });
    // All: Classic ahead at 52%; Radiant: Core ahead at 70%.
    const sets = { ...MOCK_CARD_STATS_PROVISIONAL, patch: "0.2.0", previousPatch: "0.1.0" };
    const allSets = { ...sets, cards: [card("core-001", "Spark Pup", "Core", 500, 1000), card("classic-001", "Palantir", "Classic", 520, 1000)] };
    const radiantSets = { ...sets, cards: [card("core-001", "Spark Pup", "Core", 700, 1000), card("classic-001", "Palantir", "Classic", 400, 1000)] };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const body = url.pathname !== "/api/stats/cards" ? {} : url.searchParams.get("face") === "radiant" ? radiantSets : allSets;
        return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
      }),
    );
    at("/stats?set=core&mode=bo1&face=radiant");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    fireEvent.click(screen.getByTestId(statsTestid.tabSets));
    let table = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    const setsAsked = (): (string | null)[][] =>
      requested("/api/stats/cards")
        .filter((url) => !url.searchParams.has("set"))
        .map((url) => [url.searchParams.get("patch"), url.searchParams.get("mode"), url.searchParams.get("face")]);
    await waitFor(() => expect(setsAsked()).toHaveLength(2), SLOW);
    expect(setsAsked()).toEqual([
      [null, "bo1", "radiant"],
      ["0.1.0", "bo1", "radiant"],
    ]);
    const setsShown = (): (string | null)[] => within(table).getAllByRole("row").slice(1).map((r) => r.getAttribute("data-set"));
    expect(setsShown()).toEqual(["Core", "Classic"]);
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("70.0%");

    // All, pressed on the Cards tab: the Sets tab asks for no face and sums All's figures.
    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    fireEvent.click(await screen.findByTestId(statsTestid.faceAll, undefined, SLOW));
    vi.mocked(fetch).mockClear();
    fireEvent.click(screen.getByTestId(statsTestid.tabSets));
    table = await screen.findByTestId(statsTestid.setsTable, undefined, SLOW);
    await waitFor(() => expect(setsShown()).toEqual(["Classic", "Core"]), SLOW);
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("52.0%");
    expect(setsAsked().length).toBeGreaterThan(0);
    expect(setsAsked().every(([, , face]) => face === null)).toBe(true);
  });
});

describe("R4678000 R4678001 the Experimental tab and its Running view", () => {
  const json = (body: unknown): Response => new Response(JSON.stringify(body), { status: 200 });

  // A card statistics read kept by an earlier test would answer for these filters without asking (R3206000).
  beforeEach(() => {
    clearReadCache();
    asDev();
  });

  /** R5033000: the shipped history the fixture's play versions began in, oldest first: a row's `firstShipped` is its place. */
  const SHIPPED = ["v0.0.1", "v0.1.0", "v0.1.5", "v0.2.0"];

  /** A play version as `GET /api/stats/versions` sends it: no games and no figure unless given. */
  function playVersion(card: string, name: string, first: string, live: boolean, figures: Record<string, unknown> = {}) {
    return {
      id: `${card}~${first}`,
      card,
      name,
      first,
      last: live ? "v0.2.0" : first,
      live,
      patches: 1,
      firstShipped: SHIPPED.indexOf(first),
      iteration: "v1",
      iterationSort: [1, 0, ""],
      games: 0,
      adjustedWinRate: null,
      adjustedLow: null,
      adjustedHigh: null,
      tier: null,
      hasEnoughGames: false,
      ...figures,
    };
  }

  /** Every play version, read against a band of its own (47% to 53%), apart from the cards' (45% to 55%). */
  const VERSIONS = {
    pilot: "merged",
    mode: "all",
    field: { center: 0, spread: 0.05, cards: 4, baseline: 0.5, drawnFloor: 20 },
    bandLow: 0.47,
    bandHigh: 0.53,
    minSample: 20,
    versions: [
      // Spark Pup before it last changed: closed, so no row of its own.
      playVersion("core-001", "Spark Pup", "v0.1.0", false, {
        games: 900,
        adjustedWinRate: 0.61,
        adjustedLow: 0.58,
        adjustedHigh: 0.64,
        tier: "S",
        hasEnoughGames: true,
      }),
      // R5035000: it plays differently, its face the same.
      playVersion("core-001", "Spark Pup", "v0.1.5", true, {
        patches: 3,
        iteration: "v1b",
        iterationSort: [1, 1, "b"],
        games: 140,
        adjustedWinRate: 0.512,
        adjustedLow: 0.49,
        adjustedHigh: 0.534,
        tier: "B",
        hasEnoughGames: true,
      }),
      // Below the floor: a rate the row does not show, and no tier.
      playVersion("core-002", "Lava Hound", "v0.0.1", true, { patches: 7, games: 12, adjustedWinRate: 0.55 }),
      playVersion("core-003", "Aqua Warden", "v0.2.0", true, {
        iteration: "v2",
        iterationSort: [2, 0, ""],
        games: 60,
        adjustedWinRate: 0.455,
        adjustedLow: 0.43,
        adjustedHigh: 0.48,
        tier: "F",
        hasEnoughGames: true,
      }),
      // A card the Cards tab does not list: no row either.
      playVersion("core-099", "Unlisted", "v0.0.1", true, { games: 50, adjustedWinRate: 0.5, tier: "C", hasEnoughGames: true }),
    ],
  };

  /** The patches, so the bar shows on the other tabs. */
  const PATCHES = [
    { versions: ["0.2.0"], games: 1200, liveGames: 0 },
    { versions: ["0.1.0"], games: 1500, liveGames: 0 },
  ];

  /**
   * R5037000: the same play versions from a server that sends their Win rate and Play rate: Spark Pup's live one
   * 51% and 62%, Lava Hound's, below the floor, 55% and 40%, and Aqua Warden's 46% and none (never seen).
   */
  const RATES_OF: Record<string, { winRate: number | null; playRate: number | null }> = {
    "core-001~v0.1.5": { winRate: 0.51, playRate: 0.62 },
    "core-002~v0.0.1": { winRate: 0.55, playRate: 0.4 },
    "core-003~v0.2.0": { winRate: 0.46, playRate: null },
  };
  const RATES = {
    ...VERSIONS,
    versions: VERSIONS.versions.map((row) => ({ ...row, ...(RATES_OF[row.id] ?? { winRate: null, playRate: null }) })),
  };

  /**
   * Answers the play versions with `versions`, a drill-down with Spark Pup's, and the card statistics with the cost
   * filter applied as the server applies it, the cards' own band and the patches.
   */
  function serveRunning(versions: (url: URL) => Response = () => json(VERSIONS)): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/versions") return Promise.resolve(versions(url));
        // The Hall of Fame has no figures here: its read fails, which leaves its options row to read.
        if (url.pathname === "/api/stats/hall-of-fame") return Promise.resolve(new Response("{}", { status: 500 }));
        if (url.pathname.startsWith("/api/stats/cards/")) return Promise.resolve(json(MOCK_DRILL_DOWN));
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(json({}));
        const cost = url.searchParams.get("cost");
        const cards = MOCK_CARD_STATS_PROVISIONAL.cards.filter((card) => cost === null || card.cost === Number(cost));
        const tiers = { center: 0, spread: 0.05, cards: 3, bandLow: 0.45, bandHigh: 0.55 };
        return Promise.resolve(json({ ...MOCK_CARD_STATS_PROVISIONAL, cards, tiers, patches: PATCHES }));
      }),
    );
  }

  /** A table's rows as their card ids, and each row's cells. */
  function rowsOf(table: HTMLElement): { ids: (string | null)[]; cells: string[][] } {
    const rows = [...table.querySelectorAll("tbody tr")];
    return {
      ids: rows.map((row) => row.getAttribute("data-card-id")),
      cells: rows.map((row) => [...row.querySelectorAll("td")].map((td) => td.textContent ?? "")),
    };
  }

  const headers = (table: HTMLElement): string[] => within(table).getAllByRole("columnheader").map((th) => th.textContent ?? "");
  const address = (): URLSearchParams => new URLSearchParams(window.location.search);

  it("R4678000 ?tab=experimental opens the Experimental tab, named alone, and the address follows the tab", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const tab = screen.getByTestId(statsTestid.tabExperimental);
    expect(tab).toHaveAttribute("aria-selected", "true");
    expect(tab).toHaveTextContent(/^Experimental$/);
    expect(tab.children).toHaveLength(0);
    expect(screen.queryByTestId(statsTestid.cardsTable)).toBeNull();

    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    await waitFor(() => expect(address().has("tab")).toBe(false), SLOW);
    fireEvent.click(screen.getByTestId(statsTestid.tabExperimental));
    await waitFor(() => expect(address().get("tab")).toBe("experimental"), SLOW);
  });

  it("R4678000 R4680000 R4681001 R5040000 R7324000 on the Experimental tab the patch bar and Face are hidden, one line above the tabs names what it shows, and its Segmented offers Major patch running, Historical, Versions and Hall of Fame", async () => {
    at("/stats?patch=0.1.0&face=radiant");
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.patchBar)).toBeInTheDocument();
    // R7324000: the address's setting opens Advanced.
    expect(screen.getByTestId(statsTestid.advancedPanel)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.faceRadiant)).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByTestId(statsTestid.experimentalLine)).toBeNull();

    fireEvent.click(screen.getByTestId(statsTestid.tabExperimental));
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    for (const hidden of [
      statsTestid.patchBar,
      statsTestid.patchSearch,
      statsTestid.faceAll,
      statsTestid.faceNormal,
      statsTestid.faceRadiant,
    ]) {
      expect(screen.queryByTestId(hidden), hidden).toBeNull();
    }
    const line = screen.getByTestId(statsTestid.experimentalLine);
    expect(line).toHaveTextContent(/^Every card's current version, over this major's patches since it last changed$/);
    const tablist = screen.getByRole("tablist", { name: "Statistics views" });
    expect(line.compareDocumentPosition(tablist) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // R4680000, R4681001, R5040000: four views, so the Segmented of views shows, Major patch running first and
    // pressed; the options row keeps its View, ranges, Plain text and Columns.
    const panel = screen.getByRole("tabpanel");
    const views = within(panel).getByRole("group", { name: "Experimental views" });
    expect(within(views).getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Major patch running",
      "Historical",
      "Versions",
      "Hall of fame",
    ]);
    expect(within(views).getByRole("button", { name: "Major patch running" })).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).queryByRole("group", { name: "Face" })).toBeNull();
    expect(within(panel).getByRole("group", { name: "View" })).toBeInTheDocument();
    expect(within(panel).getByTestId(statsTestid.rangesToggle)).toBeInTheDocument();
    expect(within(panel).getByTestId(statsTestid.plainTextToggle)).toBeInTheDocument();

    // The patch and face stay the page's, in the address and on the other tabs.
    expect(address().get("patch")).toBe("0.1.0");
    expect(address().get("face")).toBe("radiant");
    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.patchBar)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.faceRadiant)).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByTestId(statsTestid.experimentalLine)).toBeNull();
  });

  it("R4678001 R5037000 Running lists each card the Cards tab lists on its live play version: Card, Name, Games, Tier, Adjusted, Decisiveness, Win rate, Play rate and Since with the patches it reaches", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    await openAdvanced();
    expect(headers(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
    // Adjusted best first, the row below the floor last with no tier or rate; no closed version and no unlisted card.
    // This server sends no Win rate or Play rate (R5037000): "—" in both.
    expect(rowsOf(table)).toEqual({
      ids: ["core-001", "core-003", "core-002"],
      cells: [
        ["1", "Spark Pup", "140", "B", "51.2%", "—", "—", aiOf("core-001"), "—", "v0.1.5 across 3 patches", "v1b"],
        ["2", "Aqua Warden", "60", "F", "45.5%", "—", "—", aiOf("core-003"), "—", "v0.2.0 across 1 patch", "v2"],
        ["4", "Lava Hound", "12", "—", "—", "—", "—", aiOf("core-002"), "—", "v0.0.1 across 7 patches", "v1"],
      ],
    });
    // The cost badge wears the card's rarity, as a deck row's does.
    expect(table.querySelector('tr[data-card-id="core-002"] .stats-card-thumb-badge')).toHaveAttribute("data-rarity", "Rare");
    // Asked once, on the page's match type and, on Major patch running, the newest major's line (R5040000).
    expect(requested("/api/stats/versions").map((url) => url.search)).toEqual(["?mode=all&scope=major"]);

    // Games is behind the Columns toggle, as Play rate is (R5037000).
    fireEvent.click(screen.getByTestId(statsTestid.columnGames));
    expect(headers(table)).toEqual(["Card", "Name", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
    cleanup();

    // A server deployed before the patches were counted: the version alone.
    serveRunning(() => json({ ...VERSIONS, versions: VERSIONS.versions.map((row) => ({ ...row, patches: undefined })) }));
    render(<StatsRoute />);
    const older = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(within(older).getAllByTestId(statsTestid.runningSince).map((since) => since.textContent)).toEqual(["v0.1.5", "v0.2.0", "v0.0.1"]);
  });

  /** R8228000: Major patch running's cards and play versions with one more, a card the catalog lacks, which has no AI competence. */
  function serveRunningWithNone(): void {
    serveRunning();
    const served = globalThis.fetch;
    const none = { ...MOCK_CARD_STATS_PROVISIONAL.cards[0]!, id: "no-such-card", name: "Nobody's Card", games: 40 };
    const version = playVersion("no-such-card", "Nobody's Card", "v0.2.0", true, { games: 40, adjustedWinRate: 0.5, tier: "C", hasEnoughGames: true });
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = new URL(String(input), window.location.origin);
        const answer = await served(input, init);
        if (url.pathname === "/api/stats/cards") return json({ ...(await answer.json()), cards: [...MOCK_CARD_STATS_PROVISIONAL.cards, none] });
        if (url.pathname === "/api/stats/versions") return json({ ...VERSIONS, versions: [...VERSIONS.versions, version] });
        return answer;
      }),
    );
  }

  /** R8228000: a table's AI competence cells, top to bottom; a card with none as null. */
  const competenceCells = (scope: HTMLElement): (number | null)[] =>
    within(scope)
      .getAllByTestId(statsTestid.aiCompetenceCell)
      .map((cell) => (cell.textContent === "—" ? null : Number.parseFloat(cell.textContent ?? "")));

  it("R8228000 Major patch running and Historical show the module's AI competence in each row, — for a card with none", async () => {
    at("/stats?tab=experimental");
    serveRunningWithNone();
    render(<StatsRoute />);
    for (const view of [null, statsTestid.experimentalHistorical]) {
      if (view !== null) fireEvent.click(screen.getByTestId(view));
      const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
      await waitFor(() => expect(rowsOf(table).ids).toContain("no-such-card"), SLOW);
      expect(headers(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
      const ids = rowsOf(table).ids;
      expect(ids).toHaveLength(4);
      for (const id of ids as string[]) {
        const cell = within(table.querySelector<HTMLElement>(`tbody tr[data-card-id="${id}"]`)!).getByTestId(statsTestid.aiCompetenceCell);
        expect(cell).toHaveTextContent(aiOf(id));
        expect(cell.getAttribute("title") ?? "").toMatch(/^AI competence/);
      }
      expect(aiOf("core-001")).toMatch(/^\d+%$/);
      expect(within(table.querySelector<HTMLElement>('tr[data-card-id="no-such-card"]')!).getByTestId(statsTestid.aiCompetenceCell)).toHaveTextContent("—");
    }
  });

  it("R8228000 sorting by AI competence puts the highest first on the first press and a card with none last in both directions", async () => {
    at("/stats?tab=experimental");
    serveRunningWithNone();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    await waitFor(() => expect(rowsOf(table).ids).toContain("no-such-card"), SLOW);
    const percent = (id: string): number => aiCompetence(id)!.percent;
    const known = ["core-001", "core-002", "core-003"];
    expect(new Set(known.map(percent)).size).toBe(known.length);
    const highestFirst = [...known].sort((a, b) => percent(b) - percent(a));

    const header = within(table).getByRole("columnheader", { name: /^AI competence/ });
    expect(header.getAttribute("title") ?? "").toMatch(/^AI competence/);
    fireEvent.click(header);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("aiCompetence");
    await waitFor(() => expect(address().get("sort")).toBe("aiCompetence"), SLOW);
    expect(rowsOf(table).ids).toEqual([...highestFirst, "no-such-card"]);
    expect(competenceCells(table)).toEqual([...highestFirst.map(percent), null]);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^AI competence/ }));
    await waitFor(() => expect(address().get("dir")).toBe("asc"), SLOW);
    expect(rowsOf(table).ids).toEqual([...highestFirst].reverse().concat("no-such-card"));

    // The Sort select sets the same sort, highest first, from another column.
    fireEvent.change(screen.getByTestId(statsTestid.sortSelect), { target: { value: "name" } });
    await waitFor(() => expect(address().get("sort")).toBe("name"), SLOW);
    fireEvent.change(screen.getByTestId(statsTestid.sortSelect), { target: { value: "aiCompetence" } });
    await waitFor(() => expect(address().get("sort")).toBe("aiCompetence"), SLOW);
    expect(rowsOf(table).ids).toEqual([...highestFirst, "no-such-card"]);
  });

  it("R8228000 the grid shows AI competence before Games", async () => {
    at("/stats?tab=experimental");
    serveRunningWithNone();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    await waitFor(() => expect(grid.querySelector('[data-card-id="no-such-card"]')).not.toBeNull(), SLOW);
    const first = grid.querySelector<HTMLElement>("li")!;
    expect([...first.querySelectorAll("dt")].map((dt) => dt.textContent)).toEqual(["Tier", "Adjusted", "Decisiveness", "Win rate", "AI competence", "Games", "Since", "Iteration"]);
    for (const id of ["core-001", "core-003", "no-such-card"]) {
      const cell = within(grid.querySelector<HTMLElement>(`[data-card-id="${id}"]`)!).getByTestId(statsTestid.aiCompetenceCell);
      expect(cell).toHaveTextContent(aiOf(id));
      expect(cell.getAttribute("title") ?? "").toMatch(/^AI competence/);
    }
    expect(aiOf("no-such-card")).toBe("—");
  });

  const ITERATION_TIP =
    "v1 is the card's first version. A new number (v2, v3) means what the card shows changed: its name, cost, text, keywords or stats. A new letter (v1b, v1c) means only how it plays changed.";

  it("R5035000 Running shows each card's live play version's Iteration right of Since in the table and grid, its header's tooltip saying what a number and a letter mean, and — from a server deployed before it", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const iterations = (root: HTMLElement): (string | null)[] =>
      within(root)
        .getAllByTestId(statsTestid.runningIteration)
        .map((cell) => cell.textContent);
    expect(headers(table).slice(-2)).toEqual(["Since", "Iteration"]);
    const header = within(table).getByRole("columnheader", { name: "Iteration" });
    expect(header).toHaveAttribute("title", ITERATION_TIP);
    expect(iterations(table)).toEqual(["v1b", "v2", "v1"]);

    // The Grid: each card's figures end with it, under the same tooltip.
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    expect(iterations(grid)).toEqual(["v1b", "v2", "v1"]);
    const term = within(grid).getAllByText("Iteration")[0];
    expect(term?.tagName).toBe("DT");
    expect(term).toHaveAttribute("title", ITERATION_TIP);
    cleanup();
    clearReadCache();
    asDev();

    // A server deployed before the iteration was sent: "—", in the table and the grid.
    at("/stats?tab=experimental");
    serveRunning(() => json({ ...VERSIONS, versions: VERSIONS.versions.map((row) => ({ ...row, iteration: undefined })) }));
    render(<StatsRoute />);
    const older = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(iterations(older)).toEqual(["—", "—", "—"]);
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    expect(iterations(await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW))).toEqual(["—", "—", "—"]);
  });

  it("R5479000 Iteration sorts the running views and grid ascending first, keeps missing rows last and falls back on Cards and Tokens", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    let table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const order = (root: HTMLElement, attribute: "data-card-id" | "data-version-id" = "data-card-id"): (string | null)[] =>
      [...root.querySelectorAll(`tbody tr[${attribute}], li[${attribute}]`)].map((row) => row.getAttribute(attribute));
    const select = screen.getByTestId(statsTestid.sortSelect);
    const iterationHeader = (): HTMLElement => within(table).getByRole("columnheader", { name: /^Iteration/ });

    expect(within(select).getAllByRole("option").map((option) => option.getAttribute("value"))).toContain("iteration");
    fireEvent.click(iterationHeader());
    expect(select).toHaveValue("iteration");
    expect(iterationHeader()).toHaveAttribute("aria-sort", "ascending");
    expect(order(table)).toEqual(["core-002", "core-001", "core-003"]);
    await waitFor(() => {
      expect(address().get("sort")).toBe("iteration");
      expect(address().get("dir")).toBe("asc");
    }, SLOW);

    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    expect(order(grid)).toEqual(["core-002", "core-001", "core-003"]);
    fireEvent.click(screen.getByTestId(statsTestid.viewTable));
    table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    fireEvent.click(iterationHeader());
    expect(iterationHeader()).toHaveAttribute("aria-sort", "descending");
    expect(order(table)).toEqual(["core-003", "core-001", "core-002"]);

    // Historical offers and restores the same sort as Major patch running.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalHistorical));
    table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("iteration");
    expect(iterationHeader()).toHaveAttribute("aria-sort", "descending");
    expect(order(table)).toEqual(["core-003", "core-001", "core-002"]);

    // Cards omits Iteration and shows Adjusted in the retained direction without replacing the address.
    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    const cards = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
    expect(within(screen.getByTestId(statsTestid.sortSelect)).getAllByRole("option").map((option) => option.getAttribute("value"))).not.toContain(
      "iteration",
    );
    expect(within(cards).getByRole("columnheader", { name: /^Adjusted/ })).toHaveAttribute("aria-sort", "descending");
    expect(address().get("sort")).toBe("iteration");

    await openAdvanced();
    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
    expect(address().get("sort")).toBe("iteration");
    fireEvent.click(screen.getByTestId(statsTestid.tokensHide));

    fireEvent.click(screen.getByTestId(statsTestid.tabExperimental));
    table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("iteration");
    expect(iterationHeader()).toHaveAttribute("aria-sort", "descending");
    expect(order(table)).toEqual(["core-003", "core-001", "core-002"]);

    cleanup();
    clearReadCache();
    asDev();
    at("/stats?tab=experimental&sort=iteration&dir=asc");
    const tied = VERSIONS.versions.map((row) => {
      if (row.id === "core-001~v0.1.5" || row.id === "core-003~v0.2.0") {
        return { ...row, iteration: "v1", iterationSort: [1, 0, ""] };
      }
      if (row.id === "core-002~v0.0.1") return { ...row, iteration: undefined, iterationSort: undefined };
      return row;
    });
    serveRunning(() => json({ ...VERSIONS, versions: tied }));
    render(<StatsRoute />);
    const older = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const iterations = (): (string | null)[] =>
      within(older)
        .getAllByTestId(statsTestid.runningIteration)
        .map((cell) => cell.textContent);
    // Equal keys keep the server's card order; the absent label and key stay last in both directions.
    expect(order(older)).toEqual(["core-001", "core-003", "core-002"]);
    expect(iterations()).toEqual(["v1", "v1", "—"]);
    fireEvent.click(screen.getByTestId(statsTestid.sortDir));
    expect(order(older)).toEqual(["core-001", "core-003", "core-002"]);
    expect(iterations()).toEqual(["v1", "v1", "—"]);
  });

  it("R4678001 Running shares the Cards tab's filters: the search and the server's cost, and the match type, which it asks the route for", async () => {
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "Warden" } });
    fireEvent.click(screen.getByTestId(statsTestid.tabExperimental));
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(rowsOf(table).ids).toEqual(["core-003"]);
    expect(screen.getByTestId(statsTestid.searchInput)).toHaveValue("Warden");

    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "" } });
    expect(rowsOf(table).ids).toEqual(["core-001", "core-003", "core-002"]);

    // The cost is the server's: Running lists the cards its read lists.
    fireEvent.change(screen.getByRole("combobox", { name: "Filter by cost" }), { target: { value: "4" } });
    await waitFor(() => expect(rowsOf(screen.getByTestId(statsTestid.runningTable)).ids).toEqual(["core-002"]), SLOW);
    expect(requested("/api/stats/cards").at(-1)?.searchParams.get("cost")).toBe("4");
    fireEvent.change(screen.getByRole("combobox", { name: "Filter by cost" }), { target: { value: "3" } });
    expectEmptyState(await screen.findByText("No cards match the selected filters.", undefined, SLOW));

    // The match type asks the route again, and the address keeps every filter.
    await openAdvanced();
    fireEvent.change(screen.getByTestId(statsTestid.modeSelect), { target: { value: "bo1" } });
    await waitFor(() => expect(requested("/api/stats/versions").at(-1)?.searchParams.get("mode")).toBe("bo1"), SLOW);
    await waitFor(() => expect(address().get("mode")).toBe("bo1"), SLOW);
    expect(address().get("cost")).toBe("3");
    expect(address().get("tab")).toBe("experimental");
  });

  it("R4678001 R5037000 Running sorts by the page's one sort: Name, Games, Tier, Adjusted, Decisiveness, Win rate and Play rate, set by the select, the direction and the headers, and a Cards sort carries back to it as itself", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const select = screen.getByTestId(statsTestid.sortSelect);
    expect(within(select).getAllByRole("option").map((option) => option.getAttribute("value"))).toEqual([
      "name",
      "games",
      "tier",
      "adjustedWinRate",
      "decisiveness",
      "winRate",
      "aiCompetence",
      "playRate",
      "date",
      "iteration",
    ]);
    expect(select).toHaveValue("adjustedWinRate");

    fireEvent.change(select, { target: { value: "name" } });
    await waitFor(() => expect(address().get("sort")).toBe("name"), SLOW);
    expect(rowsOf(table).ids).toEqual(["core-003", "core-002", "core-001"]);

    // A header sets it; the direction button flips it; a row with no tier stays last either way.
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Tier/ }));
    expect(select).toHaveValue("tier");
    expect(rowsOf(table).ids).toEqual(["core-001", "core-003", "core-002"]);
    fireEvent.click(screen.getByTestId(statsTestid.sortDir));
    expect(rowsOf(table).ids).toEqual(["core-003", "core-001", "core-002"]);
    await waitFor(() => expect(address().get("dir")).toBe("asc"), SLOW);

    // The Cards tab follows it, and a Cards sort comes back to Running as itself: since R5036000 and R5037000 Running
    // offers every sort the Cards tab does, so none reads as Adjusted.
    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("tier");
    fireEvent.change(screen.getByTestId(statsTestid.sortSelect), { target: { value: "decisiveness" } });
    fireEvent.click(screen.getByTestId(statsTestid.tabExperimental));
    const again = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("decisiveness");
    expect(within(again).getByRole("columnheader", { name: /^Decisiveness/ })).toHaveAttribute("aria-sort", "descending");
  });

  it("R5033000 Date sorts Running newest first, then oldest first, by the select and by the Since header", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const select = screen.getByTestId(statsTestid.sortSelect);
    // The first press sorts newest first, the next oldest first.
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Since/ }));
    expect(within(table).getByRole("columnheader", { name: /^Since/ })).toHaveAttribute("aria-sort", "descending");
    expect(select).toHaveValue("date");
    expect(rowsOf(table).ids).toEqual(["core-003", "core-001", "core-002"]);
    await waitFor(() => expect(address().get("sort")).toBe("date"), SLOW);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Since/ }));
    expect(within(table).getByRole("columnheader", { name: /^Since/ })).toHaveAttribute("aria-sort", "ascending");
    expect(rowsOf(table).ids).toEqual(["core-002", "core-001", "core-003"]);
    await waitFor(() => expect(address().get("dir")).toBe("asc"), SLOW);
    // The select sets it too, newest first.
    fireEvent.change(select, { target: { value: "name" } });
    fireEvent.change(select, { target: { value: "date" } });
    expect(rowsOf(table).ids).toEqual(["core-003", "core-001", "core-002"]);
  });

  it("R5033000 a row with no position sorts last either way, and ties keep the server's order", async () => {
    // core-003 shares core-001's position, and core-002 is a row from a server deployed before the field.
    const versions = VERSIONS.versions.map((row) => {
      if (row.id === "core-003~v0.2.0") return { ...row, firstShipped: 2 };
      if (row.id === "core-002~v0.0.1") return { ...row, firstShipped: undefined };
      return row;
    });
    at("/stats?tab=experimental&sort=date");
    serveRunning(() => json({ ...VERSIONS, versions }));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(rowsOf(table).ids).toEqual(["core-001", "core-003", "core-002"]);
    // Tied rows keep one order both ways: the Cards tab's Adjusted, descending, whatever the Date sort's direction.
    fireEvent.click(screen.getByTestId(statsTestid.sortDir));
    expect(rowsOf(table).ids).toEqual(["core-001", "core-003", "core-002"]);
    cleanup();

    // A null position is no position either (the address still asks for oldest first).
    serveRunning(() => json({ ...VERSIONS, versions: versions.map((row) => (row.firstShipped === undefined ? { ...row, firstShipped: null } : row)) }));
    render(<StatsRoute />);
    const nulled = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(rowsOf(nulled).ids).toEqual(["core-001", "core-003", "core-002"]);
  });

  it("R5033000 Versions sorts each row by its own first version", async () => {
    at("/stats?tab=experimental&experimental=versions");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Since/ }));
    const order = (): (string | null)[] => [...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-version-id"));
    expect(order()).toEqual(["core-003~v0.2.0", "core-001~v0.1.5", "core-001~v0.1.0", "core-002~v0.0.1"]);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Since/ }));
    expect(order()).toEqual(["core-002~v0.0.1", "core-001~v0.1.0", "core-001~v0.1.5", "core-003~v0.2.0"]);
  });

  it("R5033000 ?sort=date restores the sort", async () => {
    at("/stats?tab=experimental&sort=date");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("date");
    expect(within(table).getByRole("columnheader", { name: /^Since/ })).toHaveAttribute("aria-sort", "descending");
    expect(rowsOf(table).ids).toEqual(["core-003", "core-001", "core-002"]);
    cleanup();

    at("/stats?tab=experimental&sort=date&dir=asc");
    render(<StatsRoute />);
    const oldest = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(within(oldest).getByRole("columnheader", { name: /^Since/ })).toHaveAttribute("aria-sort", "ascending");
    expect(rowsOf(oldest).ids).toEqual(["core-002", "core-001", "core-003"]);
  });

  it("R5033000 R8229000 Cards, tokens listed or not, reads a Date sort as Adjusted, in its direction", async () => {
    at("/stats?tab=experimental&sort=date&dir=asc");
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const optionsOf = (): (string | null)[] =>
      within(screen.getByTestId(statsTestid.sortSelect)).getAllByRole("option").map((option) => option.getAttribute("value"));

    fireEvent.click(screen.getByTestId(statsTestid.tabCards));
    const cards = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
    expect(optionsOf()).not.toContain("date");
    expect(within(cards).getByRole("columnheader", { name: /^Adjusted/ })).toHaveAttribute("aria-sort", "ascending");
    expect(address().get("sort")).toBe("date");

    await openAdvanced();
    fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
    expect(optionsOf()).not.toContain("date");
    expect(address().get("sort")).toBe("date");

    // The state kept Date: Experimental still sorts by it. R8230000: Experimental reads the same Tokens group, so Hide
    // lists its deck cards.
    fireEvent.click(screen.getByTestId(statsTestid.tokensHide));
    fireEvent.click(screen.getByTestId(statsTestid.tabExperimental));
    const again = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("date");
    expect(rowsOf(again).ids).toEqual(["core-002", "core-001", "core-003"]);
  });

  it("R4678001 R5037000 Running's Grid and Show 95% ranges are the page's: each card's tier, Adjusted, Win rate, games and Since, its range and tier fit read against the play versions' band", async () => {
    at("/stats?tab=experimental&view=grid&ranges=1");
    serveRunning();
    render(<StatsRoute />);
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    const items = [...grid.querySelectorAll<HTMLElement>("li")];
    expect(items.map((item) => item.getAttribute("data-card-id"))).toEqual(["core-001", "core-003", "core-002"]);
    const [pup, warden, hound] = items as [HTMLElement, HTMLElement, HTMLElement];
    expect(within(pup).getByRole("button", { name: "Spark Pup" })).toBeInTheDocument();
    // 49.0–53.4% holds 1.5 points of B's 50.0–51.5% on the versions' band, 34%; the cards' band would read 57%.
    expect(within(pup).getByTestId(statsTestid.tierFit)).toHaveTextContent("34%");
    expect(within(pup).getByTestId(statsTestid.adjustedRange)).toHaveTextContent("49.0–53.4%");
    expect(within(pup).getByTestId(statsTestid.runningSince)).toHaveTextContent("v0.1.5 across 3 patches");
    expect(within(warden).getByTestId(statsTestid.tierFit)).toHaveTextContent("80%");
    expect(within(hound).queryByTestId(statsTestid.tierFit)).toBeNull();
    expect(within(hound).queryByTestId(statsTestid.adjustedRange)).toBeNull();
    expect(within(hound).getByTestId(statsTestid.tierCell)).toHaveTextContent("—");

    // The Table, ranges off: no range and no fit.
    fireEvent.click(screen.getByTestId(statsTestid.viewTable));
    fireEvent.click(screen.getByTestId(statsTestid.rangesToggle));
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(within(table).queryByTestId(statsTestid.tierFit)).toBeNull();
    expect(within(table).queryByTestId(statsTestid.adjustedRange)).toBeNull();
    await waitFor(() => expect(address().has("view")).toBe(false), SLOW);
    expect(address().has("ranges")).toBe(false);
  });

  it("R5037000 Running shows Win rate right after Adjusted and Play rate after it: 'not enough games' below the floor, '—' for a play version never seen, and the Grid shows Win rate before Games", async () => {
    at("/stats?tab=experimental");
    serveRunning(() => json(RATES));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(headers(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
    // The server's figures as the Cards tab prints them, whole percents: Lava Hound's 55% is below the floor and so
    // unread, its Play rate not (as on the Cards tab); Aqua Warden was never seen, so no Play rate and not 0%.
    expect(rowsOf(table)).toEqual({
      ids: ["core-001", "core-003", "core-002"],
      cells: [
        ["1", "Spark Pup", "140", "B", "51.2%", "—", "51%", aiOf("core-001"), "62%", "v0.1.5 across 3 patches", "v1b"],
        ["2", "Aqua Warden", "60", "F", "45.5%", "—", "46%", aiOf("core-003"), "—", "v0.2.0 across 1 patch", "v2"],
        ["4", "Lava Hound", "12", "—", "—", "—", "not enough games", aiOf("core-002"), "40%", "v0.0.1 across 7 patches", "v1"],
      ],
    });
    expect(within(table).getAllByTestId(statsTestid.winRateCell)).toHaveLength(3);
    expect(within(table).getAllByTestId(statsTestid.playRateCell)).toHaveLength(3);

    // The Grid: Win rate between Adjusted (and R5036000's Decisiveness) and Games, no Play rate, as the Cards tab's grid.
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    type Figures = { terms: string[]; values: string[] };
    const figures = (item: Element): Figures => ({
      terms: [...item.querySelectorAll("dt")].map((term) => term.textContent ?? ""),
      values: [...item.querySelectorAll("dd")].map((value) => value.textContent ?? ""),
    });
    const items = [...grid.querySelectorAll("li")].map(figures);
    expect(items).toHaveLength(3);
    const [pup, warden, hound] = items as [Figures, Figures, Figures];
    expect(pup.terms).toEqual(["Tier", "Adjusted", "Decisiveness", "Win rate", "AI competence", "Games", "Since", "Iteration"]);
    expect(pup.values.slice(1, 6)).toEqual(["51.2%", "—", "51%", aiOf("core-001"), "140"]);
    expect(warden.values[3]).toBe("46%");
    expect(hound.values[3]).toBe("not enough games");
  });

  it("R5037000 the Columns toggle offers Play rate on Running and Versions beside Games, and hides it with the column", async () => {
    at("/stats?tab=experimental");
    serveRunning(() => json({ ...RATES, versions: RATES.versions.filter((version) => version.live) }));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    await openAdvanced();
    const columns = screen.getByRole("group", { name: "Columns" });
    expect(within(columns).getAllByRole("button").map((button) => button.textContent)).toEqual(["Games", "Play rate"]);
    expect(screen.getByTestId(statsTestid.columnPlayRate)).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByTestId(statsTestid.columnPlayRate));
    expect(screen.getByTestId(statsTestid.columnPlayRate)).toHaveAttribute("aria-pressed", "false");
    expect(headers(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Since", "Iteration"]);
    expect(within(table).queryByTestId(statsTestid.playRateCell)).toBeNull();
    expect(rowsOf(table).cells[0]).toEqual(["1", "Spark Pup", "140", "B", "51.2%", "—", "51%", aiOf("core-001"), "v0.1.5 across 3 patches", "v1b"]);

    // Versions offers the same toggle, left as it was set, and takes its column back.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalVersions));
    const versions = await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW);
    expect(within(screen.getByRole("group", { name: "Columns" })).getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Games",
      "Play rate",
    ]);
    expect(screen.getByTestId(statsTestid.columnPlayRate)).toHaveAttribute("aria-pressed", "false");
    expect(headers(versions)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Since", "Iteration"]);
    fireEvent.click(screen.getByTestId(statsTestid.columnPlayRate));
    expect(headers(versions)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
    expect(within(versions).getAllByTestId(statsTestid.playRateCell).map((cell) => cell.textContent)).toEqual(["62%", "—", "40%"]);
    fireEvent.click(screen.getByTestId(statsTestid.columnGames));
    expect(headers(versions)).toEqual(["Card", "Name", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);

    // The Hall of Fame's options keep only the ranges.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalHall));
    await waitFor(() => expect(address().get("experimental")).toBe("hall"), SLOW);
    expect(screen.queryByTestId(statsTestid.columnPlayRate)).toBeNull();
    expect(screen.queryByTestId(statsTestid.columnGames)).toBeNull();
  });

  it("R5037000 Win rate and Play rate sort highest first and flip, a row with no figure staying last", async () => {
    at("/stats?tab=experimental");
    serveRunning(() => json(RATES));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const select = screen.getByTestId(statsTestid.sortSelect);
    const [pup, warden, hound] = ["core-001", "core-003", "core-002"];

    // Win rate: Spark Pup 51%, Aqua Warden 46%, and Lava Hound's 55% unread below the floor, so last either way.
    fireEvent.change(select, { target: { value: "winRate" } });
    await waitFor(() => expect(address().get("sort")).toBe("winRate"), SLOW);
    expect(rowsOf(table).ids).toEqual([pup, warden, hound]);
    fireEvent.click(screen.getByTestId(statsTestid.sortDir));
    expect(rowsOf(table).ids).toEqual([warden, pup, hound]);

    // Play rate: Spark Pup 62%, Lava Hound 40%, and Aqua Warden's none last either way.
    fireEvent.change(select, { target: { value: "playRate" } });
    await waitFor(() => expect(address().get("sort")).toBe("playRate"), SLOW);
    expect(rowsOf(table).ids).toEqual([pup, hound, warden]);
    fireEvent.click(screen.getByTestId(statsTestid.sortDir));
    expect(rowsOf(table).ids).toEqual([hound, pup, warden]);

    // The headers set the same sorts: a first press highest first, the next flips it.
    fireEvent.change(select, { target: { value: "name" } });
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Win rate/ }));
    expect(select).toHaveValue("winRate");
    expect(within(table).getByRole("columnheader", { name: /^Win rate/ })).toHaveAttribute("aria-sort", "descending");
    expect(rowsOf(table).ids).toEqual([pup, warden, hound]);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Win rate/ }));
    expect(rowsOf(table).ids).toEqual([warden, pup, hound]);
    await waitFor(() => expect(address().get("sort")).toBe("winRate"), SLOW);
    expect(address().get("dir")).toBe("asc");
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Play rate/ }));
    expect(select).toHaveValue("playRate");
    expect(rowsOf(table).ids).toEqual([pup, hound, warden]);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Play rate/ }));
    expect(rowsOf(table).ids).toEqual([hound, pup, warden]);
    await waitFor(() => expect(address().get("sort")).toBe("playRate"), SLOW);
  });

  it("R5037000 a server deployed before the fields shows '—' for both, and sorting by them leaves the Cards tab's order", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const cells = (testid: string): (string | null)[] => within(table).getAllByTestId(testid).map((cell) => cell.textContent);
    expect(cells(statsTestid.winRateCell)).toEqual(["—", "—", "—"]);
    expect(cells(statsTestid.playRateCell)).toEqual(["—", "—", "—"]);

    // No row has a figure, so every row ties and Running keeps the order of the cards it is given: the Cards tab's
    // own under the same sort (R4678001), by the cards' win rates (Lava Hound's below the floor, so last) and play rates.
    const order = {
      winRate: { desc: ["core-001", "core-003", "core-002"], asc: ["core-003", "core-001", "core-002"] },
      playRate: { desc: ["core-001", "core-003", "core-002"], asc: ["core-002", "core-003", "core-001"] },
    };
    for (const col of ["winRate", "playRate"] as const) {
      fireEvent.change(screen.getByTestId(statsTestid.sortSelect), { target: { value: col } });
      await waitFor(() => expect(address().get("sort")).toBe(col), SLOW);
      expect(rowsOf(table).ids).toEqual(order[col].desc);
      fireEvent.click(screen.getByTestId(statsTestid.sortDir));
      expect(rowsOf(table).ids).toEqual(order[col].asc);
    }

    // The Grid reads "—" too, not "not enough games".
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    const winRates = [...grid.querySelectorAll("li")].map((item) => {
      const terms = [...item.querySelectorAll("dt")].map((term) => term.textContent);
      return item.querySelectorAll("dd")[terms.indexOf("Win rate")]?.textContent;
    });
    expect(winRates).toEqual(["—", "—", "—"]);
  });

  it("R4678001 a Running row opens the card's drill-down on All and the newest patch, whatever face and patch the address holds for the other tabs", async () => {
    at("/stats?tab=experimental&face=radiant&patch=0.1.0");
    serveRunning();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const row = table.querySelector<HTMLElement>('tbody tr[data-card-id="core-001"]')!;
    fireEvent.click(row);
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await within(modal).findByText("Win rate by turn played", undefined, SLOW);
    expect(Object.fromEntries(requested("/api/stats/cards/core-001").at(-1)!.searchParams)).toEqual({ mode: "all" });
    expect(within(modal).queryByTestId(statsTestid.drillDownFaceShown)).toBeNull();
    await waitFor(() => expect(address().get("card")).toBe("core-001"), SLOW);
    expect(address().get("face")).toBe("radiant");
    expect(address().get("patch")).toBe("0.1.0");

    fireEvent.click(screen.getByTestId(statsTestid.drillDownClose));
    await waitFor(() => expect(screen.queryByTestId(statsTestid.drillDownModal)).toBeNull(), SLOW);
    expect(document.activeElement).toBe(row);

    // Enter on a row opens it too.
    fireEvent.keyDown(table.querySelector<HTMLElement>('tbody tr[data-card-id="core-003"]')!, { key: "Enter" });
    expect(await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW)).toBeInTheDocument();
  });

  it("R4678001 a read that fails offers Retry, which asks the route again", async () => {
    let up = false;
    serveRunning(() => (up ? json(VERSIONS) : new Response("{}", { status: 500 })));
    at("/stats?tab=experimental");
    render(<StatsRoute />);
    expect(await screen.findByText("The card statistics didn't load.", undefined, SLOW)).toBeInTheDocument();
    up = true;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByTestId(statsTestid.runningTable, undefined, SLOW)).toBeInTheDocument();
    expect(requested("/api/stats/versions")).toHaveLength(2);
  });

  /** R5040000: the cut table `?scope=major` answers: the live versions alone, Spark Pup's counted from the major. */
  const MAJOR = {
    ...VERSIONS,
    versions: VERSIONS.versions
      .filter((row) => row.live)
      .map((row) => (row.card === "core-001" ? { ...row, first: "v0.2.0", patches: 1, games: 40 } : row)),
  };
  const MAJOR_TIP =
    "Each card's current version, over the patches since the newest major or since it last changed, whichever is later. Every row starts again at each major, so it has too few games for a tier until games accrue.";
  const HISTORICAL_TIP = "Each card's current version, over every patch since it last changed, across majors.";

  /** One Hall of Fame entry and answer, enough to prove its view replaces the skeleton after a repeated read. */
  const hallEntry = (before: unknown, after: unknown) => ({
    before,
    after,
    beforeDate: "2026-09-18",
    afterDate: "2026-11-25",
    balance: null,
    changesBetween: null,
  });
  const HALL = {
    pilot: "merged",
    mode: "all",
    minSample: 20,
    bandLow: 0.47,
    bandHigh: 0.53,
    broken: [hallEntry(VERSIONS.versions[0], VERSIONS.versions[1])],
    nerfed: [],
    buffed: [],
    changed: [],
  };

  /**
   * Makes the selected statistics read unreachable once, answers its loading probe, then holds its repeated read.
   * The other statistics routes answer normally so the selected surface is the only one still waiting.
   */
  function serveRepeated(
    target: (url: URL) => boolean,
    answer: unknown,
    loading: boolean,
  ): { targetCalls: () => number; loadingCalls: () => number; finish: () => void } {
    let targets = 0;
    let probes = 0;
    let finish: (() => void) | undefined;
    const cards = {
      ...MOCK_CARD_STATS_PROVISIONAL,
      tiers: { center: 0, spread: 0.05, cards: 3, bandLow: 0.45, bandHigh: 0.55 },
      patches: PATCHES,
    };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (target(url)) {
          targets += 1;
          if (targets === 1) return Promise.reject(new TypeError("Failed to fetch"));
          return new Promise<Response>((resolve) => {
            finish = () => resolve(json(answer));
          });
        }
        if (url.pathname === "/api/stats/loading") {
          probes += 1;
          const body: StatsLoading = {
            loading,
            step: loading ? 2 : 0,
            steps: 3,
            elapsedMs: loading ? 40_000 : 0,
            expectedMs: null,
            loadedAgoMs: null,
          };
          return Promise.resolve(json(body));
        }
        if (url.pathname === "/api/stats/versions") return Promise.resolve(json(VERSIONS));
        if (url.pathname === "/api/stats/hall-of-fame") return Promise.resolve(json(HALL));
        if (url.pathname.startsWith("/api/stats/cards/")) return Promise.resolve(json(MOCK_DRILL_DOWN));
        if (url.pathname === "/api/stats/cards") return Promise.resolve(json(cards));
        return Promise.resolve(json({}));
      }),
    );
    return {
      targetCalls: () => targets,
      loadingCalls: () => probes,
      finish: () => {
        if (finish === undefined) throw new Error("The repeated statistics read has not started");
        finish();
      },
    };
  }

  async function showProgress(): Promise<void> {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(STATS_LOADING_AFTER_MS);
    });
  }

  it("R5449000 Major patch running asks again behind its progress bar while the server loads the statistics", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/versions" && url.searchParams.get("scope") === "major", MAJOR, true);
    at("/stats?tab=experimental");
    render(<StatsRoute />);

    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    expectSkeleton(screen.getByText("Loading card statistics…"), "table");
    expect(screen.queryByText("The card statistics didn't load.")).toBeNull();
    await showProgress();
    expect(screen.getByRole("progressbar", { name: "Loading card statistics…" })).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBeGreaterThanOrEqual(1);

    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.runningTable, undefined, SLOW)).toBeInTheDocument();
  });

  it("R5449000 Versions asks again behind its progress bar while the server loads the statistics", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/versions" && !url.searchParams.has("scope"), VERSIONS, true);
    at("/stats?tab=experimental&experimental=versions");
    render(<StatsRoute />);

    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    expectSkeleton(screen.getByText("Loading card statistics…"), "table");
    expect(screen.queryByText("The card statistics didn't load.")).toBeNull();
    await showProgress();
    expect(screen.getByRole("progressbar", { name: "Loading card statistics…" })).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBeGreaterThanOrEqual(1);

    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW)).toBeInTheDocument();
  });

  it("R5449000 Hall of Fame asks again behind its progress bar while the server loads the statistics", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/hall-of-fame", HALL, true);
    at("/stats?tab=experimental&experimental=hall");
    render(<StatsRoute />);

    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    expectSkeleton(screen.getByText("Loading card statistics…"), "table");
    expect(screen.queryByText("The card statistics didn't load.")).toBeNull();
    await showProgress();
    expect(screen.getByRole("progressbar", { name: "Loading card statistics…" })).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBeGreaterThanOrEqual(1);

    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.hallSection, undefined, SLOW)).toBeInTheDocument();
  });

  it("R5449000 the card drill-down asks again behind its skeleton while the server loads the statistics", async () => {
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/cards/core-001", MOCK_DRILL_DOWN, true);
    at("/stats?card=core-001");
    render(<StatsRoute />);

    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    const modal = screen.getByTestId(statsTestid.drillDownModal);
    expectSkeleton(within(modal).getByText("Loading this card's details…"), "rows");
    expect(within(modal).queryByText(DETAILS_MISSING)).toBeNull();
    expect(within(modal).queryByRole("button", { name: "Try again" })).toBeNull();
    expect(screen.queryByRole("progressbar")).toBeNull();
    expect(repeated.loadingCalls()).toBe(1);

    await act(async () => repeated.finish());
    expect(await within(modal).findByText("Win rate by patch", undefined, SLOW)).toBeInTheDocument();
  });

  it("R5449000 Versions keeps its error and Retry when the server is not loading the statistics", async () => {
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/versions" && !url.searchParams.has("scope"), VERSIONS, false);
    at("/stats?tab=experimental&experimental=versions");
    render(<StatsRoute />);

    expect(await screen.findByText("The card statistics didn't load.", undefined, SLOW)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW)).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBe(1);
  });

  it("R5449000 Hall of Fame keeps its error and Retry when the server is not loading the statistics", async () => {
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/hall-of-fame", HALL, false);
    at("/stats?tab=experimental&experimental=hall");
    render(<StatsRoute />);

    expect(await screen.findByText("The card statistics didn't load.", undefined, SLOW)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.hallSection, undefined, SLOW)).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBe(1);
  });

  it("R5449000 Hall of Fame shows and retries an ordinary versions error", async () => {
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/versions" && !url.searchParams.has("scope"), VERSIONS, false);
    at("/stats?tab=experimental&experimental=hall");
    render(<StatsRoute />);

    expect(await screen.findByText("The card statistics didn't load.", undefined, SLOW)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.hallSection, undefined, SLOW)).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBe(1);
  });

  it("R5449000 the unavailable play-version dialog offers Retry and reads the versions again", async () => {
    const repeated = serveRepeated((url) => url.pathname === "/api/stats/versions" && !url.searchParams.has("scope"), VERSIONS, false);
    at("/stats?card=core-001&version=v0.1.5");
    render(<StatsRoute />);

    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    expect(await within(modal).findByText("This card's details didn't load.", undefined, SLOW)).toBeInTheDocument();
    fireEvent.click(within(modal).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(repeated.targetCalls()).toBe(2), SLOW);
    await act(async () => repeated.finish());
    expect(await screen.findByTestId(statsTestid.versionDrillDown, undefined, SLOW)).toBeInTheDocument();
    expect(repeated.loadingCalls()).toBe(1);
  });

  it("R5040000 the Segmented reads Major patch running, Historical and Versions, the first pressed, and each running view's tooltip says what it pools", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const views = within(screen.getByRole("tabpanel")).getByRole("group", { name: "Experimental views" });
    const buttons = within(views).getAllByRole("button");
    expect(buttons.map((button) => button.textContent).slice(0, 3)).toEqual(["Major patch running", "Historical", "Versions"]);
    expect(buttons.map((button) => button.getAttribute("aria-pressed"))).toEqual(["true", "false", "false", "false"]);
    expect(screen.getByTestId(statsTestid.experimentalRunning)).toHaveAttribute("title", MAJOR_TIP);
    expect(screen.getByTestId(statsTestid.experimentalHistorical)).toHaveAttribute("title", HISTORICAL_TIP);
  });

  it("R5040000 ?experimental=running opens Major patch running and ?experimental=historical opens Historical, each with its line", async () => {
    at("/stats?tab=experimental&experimental=running");
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.experimentalRunning)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(statsTestid.experimentalLine)).toHaveTextContent(
      /^Every card's current version, over this major's patches since it last changed$/,
    );
    cleanup();

    at("/stats?tab=experimental&experimental=historical");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(screen.getByTestId(statsTestid.experimentalHistorical)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(statsTestid.experimentalRunning)).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(statsTestid.experimentalLine)).toHaveTextContent(/^Every card's current version, over every patch since it last changed$/);
    expect(address().get("experimental")).toBe("historical");

    // The first view needs no address.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalRunning));
    await waitFor(() => expect(address().has("experimental")).toBe(false), SLOW);
    expect(screen.getByTestId(statsTestid.experimentalLine)).toHaveTextContent(
      /^Every card's current version, over this major's patches since it last changed$/,
    );
  });

  it("R5040000 each running view asks the route with its scope and draws its answer: Major patch running the cut table, Historical the whole", async () => {
    at("/stats?tab=experimental");
    serveRunning((url) => json(url.searchParams.get("scope") === "major" ? MAJOR : VERSIONS));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    await waitFor(() => expect(rowsOf(table).ids).toHaveLength(3), SLOW);
    // R5035000: the cut row keeps its play version's iteration.
    expect(rowsOf(table).cells[0]).toEqual(["1", "Spark Pup", "40", "B", "51.2%", "—", "—", aiOf("core-001"), "—", "v0.2.0 across 1 patch", "v1b"]);

    fireEvent.click(screen.getByTestId(statsTestid.experimentalHistorical));
    await waitFor(
      () =>
        expect(rowsOf(screen.getByTestId(statsTestid.runningTable)).cells[0]).toEqual([
          "1",
          "Spark Pup",
          "140",
          "B",
          "51.2%",
          "—",
          "—",
          aiOf("core-001"),
          "—",
          "v0.1.5 across 3 patches",
          "v1b",
        ]),
      SLOW,
    );
    expect(requested("/api/stats/versions").map((url) => url.search)).toEqual(["?mode=all&scope=major", "?mode=all"]);
    await waitFor(() => expect(address().get("experimental")).toBe("historical"), SLOW);
  });

  /** R5036000: each play version's Decisiveness, by id; the others have none. */
  const BY_ID: Record<string, number> = { "core-001~v0.1.5": 0.142, "core-003~v0.2.0": 0.087, "core-099~v0.0.1": 0.1 };
  const DECISIVE = {
    ...VERSIONS,
    decisiveness: 0.121,
    versions: VERSIONS.versions.map((row) => ({ ...row, decisiveness: BY_ID[row.id] ?? null })),
  };
  const decisivenessTip = (typical: string): string =>
    `Decisiveness: how far playing a card typically moves your chance of winning, one way or the other; ± is the swing itself, not a margin of error. A typical card: ${typical}. Versions played before games recorded their turns have none.`;
  const decisivenessCells = (root: HTMLElement): string[] =>
    within(root)
      .getAllByTestId(statsTestid.decisivenessCell)
      .map((cell) => cell.textContent ?? "");

  it("R5036000 the running views and Versions show each play version's Decisiveness after Adjusted with its tooltip, sort by it both ways, and read — from an older server", async () => {
    at("/stats?tab=experimental&experimental=historical");
    serveRunning(() => json(DECISIVE));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(headers(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted ↓", "Decisiveness", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
    const header = within(table).getByRole("columnheader", { name: /^Decisiveness/ });
    expect(header).toHaveAttribute("title", decisivenessTip("±12.1%"));
    // Lava Hound is below the floor.
    expect(decisivenessCells(table)).toEqual(["±14.2%", "±8.7%", "not enough games"]);

    // Highest first, then flipped; a row with none stays last either way. The select offers it after Adjusted.
    fireEvent.click(header);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("decisiveness");
    expect(rowsOf(table).ids).toEqual(["core-001", "core-003", "core-002"]);
    fireEvent.click(within(table).getByRole("columnheader", { name: /^Decisiveness/ }));
    expect(rowsOf(table).ids).toEqual(["core-003", "core-001", "core-002"]);
    await waitFor(() => expect(address().get("dir")).toBe("asc"), SLOW);
    expect(address().get("sort")).toBe("decisiveness");

    // The Grid shows it after Adjusted, in the same order.
    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.runningGrid, undefined, SLOW);
    const first = grid.querySelector<HTMLElement>("li")!;
    expect([...first.querySelectorAll("dt")].map((dt) => dt.textContent)).toEqual(["Tier", "Adjusted", "Decisiveness", "Win rate", "AI competence", "Games", "Since", "Iteration"]);
    expect(decisivenessCells(grid)).toEqual(["±8.7%", "±14.2%", "not enough games"]);

    // Versions shows it too: Spark Pup's first version has its games but no turns, as every version before them.
    fireEvent.click(screen.getByTestId(statsTestid.viewTable));
    fireEvent.click(screen.getByTestId(statsTestid.experimentalVersions));
    const versions = await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW);
    expect(headers(versions)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted", "Decisiveness ↑", "Win rate", "AI competence", "Play rate", "Since", "Iteration"]);
    const old = versions.querySelector<HTMLElement>('tr[data-version-id="core-001~v0.1.0"]')!;
    expect(within(old).getByTestId(statsTestid.decisivenessCell)).toHaveTextContent(/^not enough games$/);
    cleanup();

    // A server deployed before it: Major patch running reads "—" in every row, and the tooltip no typical value.
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    const older = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(decisivenessCells(older)).toEqual(["—", "—", "—"]);
    expect(within(older).getByRole("columnheader", { name: /^Decisiveness/ })).toHaveAttribute("title", decisivenessTip("—"));
  });

  it("R10172000 the running views and Versions print the Iteration and Decisiveness meanings under the table and the grid, each its header's title word for word", async () => {
    const expectedIteration = ITERATION_TIP;
    // DECISIVE's typical value, served: the header names it.
    const expectedDecisiveness = decisivenessTip("±12.1%");
    const cases = [
      { address: "/stats?tab=experimental", table: statsTestid.runningTable, grid: statsTestid.runningGrid },
      { address: "/stats?tab=experimental&experimental=historical", table: statsTestid.runningTable, grid: statsTestid.runningGrid },
      { address: "/stats?tab=experimental&experimental=versions", table: statsTestid.versionsTable, grid: statsTestid.versionsGrid },
    ] as const;
    for (const { address, table, grid } of cases) {
      at(address);
      serveRunning(() => json(DECISIVE));
      render(<StatsRoute />);
      const shown = await screen.findByTestId(table, undefined, SLOW);
      expect(within(shown).getByRole("columnheader", { name: "Iteration" })).toHaveAttribute("title", expectedIteration);
      expect(within(shown).getByRole("columnheader", { name: /^Decisiveness/ })).toHaveAttribute("title", expectedDecisiveness);
      const legend = screen.getByTestId(statsTestid.runningLegend);
      expect(legend).toContainElement(screen.getByTestId(statsTestid.runningLegendIteration));
      expect(legend).toContainElement(screen.getByTestId(statsTestid.runningLegendDecisiveness));
      expect(screen.getByTestId(statsTestid.runningLegendIteration).textContent).toContain(expectedIteration);
      expect(screen.getByTestId(statsTestid.runningLegendDecisiveness).textContent).toBe(expectedDecisiveness);
      // The legend sits after the table's scroll box, never inside it.
      expect(shown.closest(".stats-table-wrapper")).not.toContainElement(legend);

      fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
      const shownGrid = await screen.findByTestId(grid, undefined, SLOW);
      expect(screen.getByTestId(statsTestid.runningLegendIteration).textContent).toContain(expectedIteration);
      expect(screen.getByTestId(statsTestid.runningLegendDecisiveness).textContent).toBe(expectedDecisiveness);
      expect(shownGrid).not.toContainElement(screen.getByTestId(statsTestid.runningLegend));
      cleanup();
      clearReadCache();
      // clearReadCache drops the kept dev session too.
      asDev();
    }
  }, 60_000);

  it("R10172000 the legend reads in the reader's language", async () => {
    at("/stats?tab=experimental&experimental=historical");
    serveRunning(() => json(DECISIVE));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const english = screen.getByTestId(statsTestid.runningLegend).textContent;
    try {
      await act(async () => {
        await setLocale("zh-CN");
      });
      // Iteration is the panel's last column; Decisiveness' title carries the served typical value in any language.
      const heads = within(table).getAllByRole("columnheader");
      const iterationHead = heads[heads.length - 1];
      if (iterationHead === undefined) throw new Error("no Iteration header");
      const decisivenessHead = heads.find((head) => (head.getAttribute("title") ?? "").includes("±12.1%"));
      if (decisivenessHead === undefined) throw new Error("no Decisiveness header");
      const iterationTitle = iterationHead.getAttribute("title");
      const decisivenessTitle = decisivenessHead.getAttribute("title");
      expect(iterationTitle).not.toBe(ITERATION_TIP);
      expect(decisivenessTitle).not.toBe(decisivenessTip("±12.1%"));
      expect(screen.getByTestId(statsTestid.runningLegendIteration).textContent).toContain(iterationTitle);
      expect(screen.getByTestId(statsTestid.runningLegendDecisiveness).textContent).toBe(decisivenessTitle);
      expect(screen.getByTestId(statsTestid.runningLegend).textContent).not.toBe(english);
    } finally {
      resetLocaleForTests();
    }
  });

  it("R10172000 a tap on the Iteration or Decisiveness header only sorts", async () => {
    at("/stats?tab=experimental&experimental=historical");
    serveRunning(() => json(DECISIVE));
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    const legendBefore = screen.getByTestId(statsTestid.runningLegend).textContent;
    const iteration = within(table).getByRole("columnheader", { name: "Iteration" });
    expect(iteration).toHaveAttribute("aria-sort", "none");
    fireEvent.click(iteration);
    expect(iteration).toHaveAttribute("aria-sort", "ascending");
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("iteration");
    const decisiveness = within(table).getByRole("columnheader", { name: /^Decisiveness/ });
    fireEvent.click(decisiveness);
    expect(decisiveness).toHaveAttribute("aria-sort", "descending");
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("decisiveness");
    // No drill-down opens and the legend stays.
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByTestId(statsTestid.runningLegend).textContent).toBe(legendBefore);
  });

  it("R10172000 the Experimental views switch prints the picked view's explanation", async () => {
    at("/stats?tab=experimental");
    serveRunning();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    // Major patch running: the line equals the pressed button's title.
    expect(screen.getByTestId(statsTestid.experimentalRunning)).toHaveAttribute("title", MAJOR_TIP);
    expect(screen.getByTestId(statsTestid.experimentalViewExplanation)).toHaveTextContent(MAJOR_TIP);
    expect(screen.getByTestId(statsTestid.experimentalViewExplanation).textContent).toBe(
      screen.getByTestId(statsTestid.experimentalRunning).getAttribute("title"),
    );

    fireEvent.click(screen.getByTestId(statsTestid.experimentalHistorical));
    await waitFor(() => expect(screen.getByTestId(statsTestid.experimentalViewExplanation)).toHaveTextContent(HISTORICAL_TIP), SLOW);
    expect(screen.getByTestId(statsTestid.experimentalHistorical)).toHaveAttribute("title", HISTORICAL_TIP);
    expect(screen.getByTestId(statsTestid.experimentalViewExplanation).textContent).toBe(
      screen.getByTestId(statsTestid.experimentalHistorical).getAttribute("title"),
    );

    // Versions and Hall of fame have no explanation: nothing is printed.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalVersions));
    expect(await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.experimentalViewExplanation)).toBeNull();
    fireEvent.click(screen.getByTestId(statsTestid.experimentalHall));
    await waitFor(() => expect(screen.getByTestId(statsTestid.experimentalHall)).toHaveAttribute("aria-pressed", "true"), SLOW);
    expect(screen.queryByTestId(statsTestid.experimentalViewExplanation)).toBeNull();
  });

  /** R8230000: a Created card's row on the Cards tab's response. */
  function madeRow(id: string, name: string, games: number) {
    return {
      id,
      name,
      cost: 1,
      rarity: "Token",
      set: "Core",
      games,
      hasEnoughGames: games >= 20,
      tier: "B",
      adjustedWinRate: 0.52,
      window: { from: "0.2.0", liveGames: 412, source: "provisional", counted: ["0.2.0"] },
    };
  }

  /** R8230000: the play versions with the tokens' after them, marked, read against their own typical Decisiveness. */
  const TOKEN_VERSIONS = {
    ...VERSIONS,
    decisiveness: 0.137,
    createdDecisiveness: 0.2,
    versions: [
      ...VERSIONS.versions.map((row) => ({ ...row, token: false })),
      playVersion("core-t-rush", "Rush Token", "v0.0.1", false, { token: true, games: 30, adjustedWinRate: 0.5, tier: "C", hasEnoughGames: true }),
      playVersion("core-t-rush", "Rush Token", "v0.1.0", true, { token: true, games: 55, adjustedWinRate: 0.521, tier: "B", hasEnoughGames: true }),
      playVersion("core-t-sheep", "Sheep Token", "v0.1.5", true, { token: true, games: 40, adjustedWinRate: 0.533, tier: "A", hasEnoughGames: true }),
      // A token the Cards tab lists no Created row of: no row either.
      playVersion("core-t-ghoul", "Ghoul Token", "v0.1.0", true, { token: true, games: 25, adjustedWinRate: 0.6, tier: "S", hasEnoughGames: true }),
    ],
  };

  /** R8230000: Running's answers, the Cards tab's with `created` as its Created rows and `versions` as the play versions. */
  function serveTokens(created: unknown[], versions: unknown = TOKEN_VERSIONS): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/versions") return Promise.resolve(json(versions));
        if (url.pathname === "/api/stats/hall-of-fame") return Promise.resolve(new Response("{}", { status: 500 }));
        if (url.pathname.startsWith("/api/stats/cards/")) return Promise.resolve(json(MOCK_DRILL_DOWN));
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(json({}));
        const tiers = { center: 0, spread: 0.05, cards: 3, bandLow: 0.45, bandHigh: 0.55 };
        return Promise.resolve(json({ ...MOCK_CARD_STATS_PROVISIONAL, tiers, patches: PATCHES, created }));
      }),
    );
  }

  const RUSH_ROW = madeRow("core-t-rush", "Rush Token", 55);
  const SHEEP_ROW = madeRow("core-t-sheep", "Sheep Token", 40);
  /** A Created copy of a deck card, Spark Pup's. */
  const COPY_ROW = madeRow("core-001", "Spark Pup", 30);
  const RUNNING_DECK = ["core-001", "core-002", "core-003"];

  it("R8230000 Experimental's Advanced has the Tokens group; Hide, Show and Only on Major patch running, Historical and Versions", async () => {
    at("/stats?tab=experimental");
    serveTokens([RUSH_ROW, SHEEP_ROW]);
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    await openAdvanced();
    const group = screen.getByRole("group", { name: "Tokens" });
    expect(screen.getByTestId(statsTestid.advancedPanel)).toContainElement(group);
    expect(within(group).getAllByRole("button").map((button) => button.textContent)).toEqual(["Hide", "Show", "Only"]);
    expect(screen.getByTestId(statsTestid.tokensHide)).toHaveAttribute("aria-pressed", "true");
    const tip = (): string | null =>
      within(screen.getByTestId(statsTestid.runningTable)).getByRole("columnheader", { name: /^Decisiveness/ }).getAttribute("title");

    for (const view of [statsTestid.experimentalRunning, statsTestid.experimentalHistorical]) {
      fireEvent.click(screen.getByTestId(view));
      fireEvent.click(screen.getByTestId(statsTestid.tokensHide));
      const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
      expect(rowsOf(table).ids.toSorted(), view).toEqual(RUNNING_DECK);
      expect(tip()).toBe(decisivenessTip("±13.7%"));
      fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
      expect(rowsOf(table).ids.toSorted(), view).toEqual([...RUNNING_DECK, "core-t-rush", "core-t-sheep"]);
      expect(tip()).toBe(decisivenessTip("±13.7%"));
      fireEvent.click(screen.getByTestId(statsTestid.tokensOnly));
      // Each token on its live play version, with its own figures.
      expect(rowsOf(table).ids.toSorted(), view).toEqual(["core-t-rush", "core-t-sheep"]);
      expect(rowsOf(table).cells.map((cells) => cells.slice(1, 5))).toEqual([
        ["Sheep Token", "40", "A", "53.3%"],
        ["Rush Token", "55", "B", "52.1%"],
      ]);
      // The header names the token rows' typical Decisiveness.
      expect(tip()).toBe(decisivenessTip("±20.0%"));
      await waitFor(() => expect(address().get("tokens")).toBe("only"), SLOW);
    }

    fireEvent.click(screen.getByTestId(statsTestid.experimentalVersions));
    const versions = await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW);
    const versionIds = (): (string | null)[] =>
      [...versions.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-version-id")).toSorted();
    // Every play version of each token listed, its closed one included.
    const TOKEN_IDS = ["core-t-rush~v0.0.1", "core-t-rush~v0.1.0", "core-t-sheep~v0.1.5"];
    expect(versionIds()).toEqual(TOKEN_IDS);
    fireEvent.click(screen.getByTestId(statsTestid.tokensHide));
    const DECK_IDS = ["core-001~v0.1.0", "core-001~v0.1.5", "core-002~v0.0.1", "core-003~v0.2.0"];
    expect(versionIds()).toEqual(DECK_IDS);
    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    expect(versionIds()).toEqual([...DECK_IDS, ...TOKEN_IDS].toSorted());

    // The Hall of Fame lists no token, so it offers no Tokens group.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalHall));
    await waitFor(() => expect(screen.queryByRole("group", { name: "Tokens" })).toBeNull(), SLOW);
  });

  it("R8230000 a Created copy of a deck card adds no Experimental row", async () => {
    at("/stats?tab=experimental&tokens=only");
    serveTokens([RUSH_ROW, COPY_ROW]);
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    // Spark Pup's Created copy is no token's row; the token its own.
    expect(rowsOf(table).ids).toEqual(["core-t-rush"]);
    await openAdvanced();
    fireEvent.click(screen.getByTestId(statsTestid.tokensShow));
    expect(rowsOf(table).ids.filter((id) => id === "core-001")).toHaveLength(1);
    expect(rowsOf(table).ids.toSorted()).toEqual([...RUNNING_DECK, "core-t-rush"]);
    // Versions: each of Spark Pup's play versions once.
    fireEvent.click(screen.getByTestId(statsTestid.experimentalVersions));
    const versions = await screen.findByTestId(statsTestid.versionsTable, undefined, SLOW);
    const sparkPup = [...versions.querySelectorAll('tbody tr[data-card-id="core-001"]')];
    expect(sparkPup).toHaveLength(VERSIONS.versions.filter((row) => row.card === "core-001").length);
    cleanup();

    // An older server sends no marker: every row a deck card's, so Only lists none and says so.
    at("/stats?tab=experimental&tokens=only");
    serveTokens([RUSH_ROW, COPY_ROW], { ...VERSIONS, versions: [...VERSIONS.versions, playVersion("core-t-rush", "Rush Token", "v0.1.0", true)] });
    render(<StatsRoute />);
    expect(await screen.findByText("No token or created card has games on this patch yet.", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(statsTestid.runningTable)).toBeNull();
  });
});

describe("R4676000 R4676001 Extended statistics", () => {
  // A card statistics read kept by an earlier test would answer for these filters without asking (R3206000).
  beforeEach(() => {
    clearReadCache();
  });

  const FACES = {
    normal: { games: 30, adjustedWinRate: 0.512, adjustedLow: 0.48, adjustedHigh: 0.544, tier: "B", hasEnoughGames: true },
    radiant: { games: 25, adjustedWinRate: 0.58, adjustedLow: 0.552, adjustedHigh: 0.608, tier: "A", hasEnoughGames: true },
    gap: { gap: 0.068, low: 0.012, high: 0.124 },
  };
  const row = (key: string, label: string, games: number, share: number, rate: number, tier: string | null) => ({
    key,
    label,
    games,
    share,
    adjustedWinRate: rate,
    adjustedLow: rate - 0.02,
    adjustedHigh: rate + 0.02,
    tier,
    hasEnoughGames: tier !== null,
  });
  /** Spark Pup offers two options and an X; Lava Hound offers no choice. */
  const VARIANTS = [
    { kind: "mode", rows: [row("deal", "deal", 60, 0.6, 0.56, "A"), row("heal", "heal", 10, 0.1, 0.44, null)] },
    { kind: "x", rows: [row("top", "X ≥ 5", 40, 0.4, 0.51, "B")] },
  ];
  /** Efficiency Dividend's options as the server names them: each row's options apart, a pair for two. */
  const DIVIDEND = [
    {
      kind: "mode",
      rows: [
        { ...row("heal", "heal", 40, 0.5, 0.52, "B"), options: ["heal"] },
        { ...row("damage + mana", "damage + mana", 20, 0.25, 0.5, "B"), options: ["damage", "mana"] },
      ],
    },
    { kind: "x", rows: [row("2", "X = 2", 30, 0.375, 0.5, "B")] },
  ];

  /** R9123001: The Power to Punish's options with their uses a game, Contraption's one ability, and Gold Treant's sides. */
  const PUNISH = [
    {
      kind: "activate",
      rows: [
        { ...row("punish:deal damage", "deal damage", 60, 0.6, 0.55, "A"), options: ["deal damage"], uses: 2.348 },
        { ...row("punish:opponent discards", "opponent discards", 30, 0.3, 0.45, "D"), options: ["opponent discards"], uses: 1 },
        { ...row("never", "Never activated", 25, 0.25, 0, null), adjustedWinRate: null, adjustedLow: null, adjustedHigh: null, hasEnoughGames: true },
      ],
    },
  ];
  const CONTRAPTION = [
    { kind: "activate", rows: [{ ...row("tinker", "Discover a ({spellCost}) Cost Spell", 60, 0.6, 0.55, "A"), uses: 3 }] },
  ];
  const TREANT = [
    { kind: "side", rows: [row("yourSide", "Your side", 40, 0.6, 0.46, "C"), row("otherSide", "Enemy side", 30, 0.4, 0.54, "A")] },
  ];

  function serve(): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const json = (body: unknown): Promise<Response> => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
        if (url.pathname === "/api/stats/cards") return json(MOCK_CARD_STATS_PROVISIONAL);
        if (url.pathname.startsWith("/api/stats/cards/")) {
          const id = decodeURIComponent(url.pathname.slice("/api/stats/cards/".length));
          const variants =
            id === "core-001" ? VARIANTS : id === "core-024" ? DIVIDEND : id === "classic-020" ? PUNISH : id === "vainglorious-116" ? CONTRAPTION : id === "vainglorious-141" ? TREANT : [];
          return json({ ...MOCK_DRILL_DOWN, face: "all", faces: FACES, variants });
        }
        return json({});
      }),
    );
  }

  const openModal = async (): Promise<HTMLElement> => {
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await within(modal).findByText("Win rate by turn played", undefined, SLOW);
    return modal;
  };
  const toggle = (modal: HTMLElement): HTMLElement => within(modal).getByTestId(statsTestid.extendedToggle);

  it("R4676001 the Extended statistics toggle sits beside Show Radiant and swaps the details for the panel and back", async () => {
    serve();
    at("/stats?card=core-001");
    render(<StatsRoute />);
    const modal = await openModal();
    const button = toggle(modal);
    expect(button.previousElementSibling).toBe(within(modal).getByTestId(statsTestid.drillDownRadiantToggle));
    expect(button).toHaveAttribute("aria-pressed", "false");

    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-pressed", "true");
    const panel = within(modal).getByTestId(statsTestid.extendedPanel);
    expect(within(modal).queryByText("Win rate by turn played")).toBeNull();
    // Choices first: one table per kind, rows as the server ordered them, with the deck table's cells.
    expect(within(panel).getByTestId(statsTestid.extendedChoicesTab)).toHaveAttribute("aria-pressed", "true");
    const tables = within(panel).getAllByTestId(statsTestid.extendedKind);
    expect(tables.map((table) => table.getAttribute("data-kind"))).toEqual(["mode", "x"]);
    const rows = within(tables[0]!).getAllByTestId(statsTestid.extendedRow);
    expect(rows.map((one) => one.getAttribute("data-key"))).toEqual(["deal", "heal"]);
    expect(rows[0]).toHaveTextContent("deal");
    expect(rows[0]).toHaveTextContent("60%");
    expect(rows[0]).toHaveTextContent("56.0%");
    expect(within(rows[0]!).getByTestId(statsTestid.extendedTier)).toHaveTextContent("A");
    expect(rows[1]).toHaveTextContent("not enough games");
    expect(within(tables[1]!).getByTestId(statsTestid.extendedRow)).toHaveTextContent("X ≥ 5");
    expect(within(panel).queryByTestId(statsTestid.adjustedRange)).toBeNull();
    expect(window.location.search).toContain("extended=choices");

    // Radiant vs normal: the faces' two rows and the gap.
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedFacesTab));
    expect(within(panel).getByTestId(statsTestid.drillDownFaceNormal)).toHaveTextContent("51.2%");
    expect(within(panel).getByTestId(statsTestid.drillDownFaceGap)).toHaveTextContent("Radiant gap +6.8% (+1.2% to +12.4%)");
    expect(within(panel).queryByTestId(statsTestid.extendedChoices)).toBeNull();
    expect(window.location.search).toContain("extended=faces");

    // Pressed again, the details come back and the address forgets the panel.
    fireEvent.click(button);
    expect(within(modal).queryByTestId(statsTestid.extendedPanel)).toBeNull();
    expect(within(modal).getByText("Win rate by turn played")).toBeInTheDocument();
    expect(window.location.search).not.toContain("extended=");
  });

  it("R4676001 a card with no choice shows no Choices segment, and a shared link opens the panel on its section", async () => {
    asDev();
    serve();
    at("/stats?card=core-002&extended=choices");
    render(<StatsRoute />);
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    const panel = await within(modal).findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await within(panel).findByTestId(statsTestid.drillDownFaceLine, undefined, SLOW);
    // Its one section needs no Segmented, and none for Choices.
    expect(within(panel).queryByTestId(statsTestid.extendedChoicesTab)).toBeNull();
    expect(within(panel).queryByTestId(statsTestid.extendedFacesTab)).toBeNull();
    expect(toggle(modal)).toHaveAttribute("aria-pressed", "true");
    cleanup();

    at("/stats?card=core-001&extended=faces&ranges=1");
    render(<StatsRoute />);
    const shared = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await within(shared).findByTestId(statsTestid.drillDownFaceLine, undefined, SLOW);
    expect(within(shared).getByTestId(statsTestid.extendedFacesTab)).toHaveAttribute("aria-pressed", "true");
    // With the ranges shown, each face's range sits under its Adjusted.
    expect(within(shared).getAllByTestId(statsTestid.adjustedRange)).toHaveLength(2);
  });

  it("R4676000 R4676001 a Choose One row names each option as the card does in play, its numbers from the face the page reads", async () => {
    asDev();
    serve();
    at("/stats?card=core-024&extended=choices");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const named = async (scope: HTMLElement): Promise<(string | null)[]> =>
      (await within(scope).findAllByTestId(statsTestid.extendedRow, undefined, SLOW)).map((one) => one.querySelector("th")?.textContent ?? null);
    // The normal face's words, its heal filled from the card's numbers; a pair joined; X keeps the server's label.
    expect(await named(panel)).toEqual(["Heal 4X", "Deal 2X damage + Mana next turn", "X = 2"]);
    cleanup();

    at("/stats?card=core-024&extended=choices&face=radiant");
    render(<StatsRoute />);
    const radiant = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    expect(await named(radiant)).toEqual(["Heal 8X", "Deal 4X damage + Mana next turn", "X = 2"]);
  });

  it("R9123002 an Activate's options read with their uses a game, its numbers filled, and a side by its name", async () => {
    asDev();
    serve();
    const cellsOf = async (card: string): Promise<{ title: string | null; heads: (string | null)[]; rows: (string | null)[][] }> => {
      at(`/stats?card=${card}&extended=choices`);
      render(<StatsRoute />);
      const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
      const table = await within(panel).findByTestId(statsTestid.extendedKind, undefined, SLOW);
      const read = {
        title: table.querySelector("caption")?.textContent ?? null,
        heads: [...table.querySelectorAll("thead th")].map((one) => one.textContent),
        rows: within(table)
          .getAllByTestId(statsTestid.extendedRow)
          .map((one) => [...one.querySelectorAll("th, td")].map((cell) => cell.textContent)),
      };
      cleanup();
      return read;
    };

    const punish = await cellsOf("classic-020");
    expect(punish.title).toBe("Activated");
    expect(punish.heads).toEqual(["Choice", "Share", "Uses a game", "Tier", "Adjusted", "Games"]);
    expect(punish.rows.map((cells) => cells.slice(1, 3))).toEqual([
      ["60%", "2.3"],
      ["30%", "1.0"],
      ["25%", "—"],
    ]);
    // An option in the card's own words, as play names it; the seats that never used it read no rate.
    expect(punish.rows[0]?.[0]).toBe("Deal damage");
    expect(punish.rows[2]?.[0]).toBe("Never activated");
    expect(punish.rows[2]?.[4]).toBe("—");

    const contraption = await cellsOf("vainglorious-116");
    expect(contraption.rows[0]?.[0]).toBe("Discover a (2) Cost Spell");

    const treant = await cellsOf("vainglorious-141");
    expect(treant.title).toBe("Side played on");
    expect(treant.heads).not.toContain("Uses a game");
    expect(treant.rows.map((cells) => cells[0])).toEqual(["Your side", "Enemy side"]);
  });

  it("R5695000 the Choices section says each choice is read against the card's other choices, not the card's own tier", async () => {
    serve();
    at("/stats?card=core-024&extended=choices");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const note = await within(panel).findByTestId(statsTestid.extendedChoicesNote, undefined, SLOW);
    expect(note).toHaveTextContent("Each choice is read against the card's other choices of its kind: 50% is even with them.");
  });

  it("R4676001 Escape closes the dialog with the panel open, and the address forgets both", async () => {
    serve();
    at("/stats?card=core-001&extended=choices");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await within(panel).findByTestId(statsTestid.extendedChoices, undefined, SLOW);
    press("Escape");
    await waitFor(() => expect(screen.queryByTestId(statsTestid.drillDownModal)).toBeNull());
    expect(window.location.search).not.toContain("card=");
    expect(window.location.search).not.toContain("extended=");
  });
});

describe("R4679000 R4679001 Extended statistics' Outputs", () => {
  // A card statistics read kept by an earlier test would answer for these filters without asking (R3206000).
  beforeEach(() => {
    clearReadCache();
  });

  const FACES = {
    normal: { games: 30, adjustedWinRate: 0.512, adjustedLow: 0.48, adjustedHigh: 0.544, tier: "B", hasEnoughGames: true },
    radiant: { games: 25, adjustedWinRate: 0.58, adjustedLow: 0.552, adjustedHigh: 0.608, tier: "A", hasEnoughGames: true },
    gap: { gap: 0.068, low: 0.012, high: 0.124 },
  };
  const output = (key: string, label: string, cost: number, games: number, share: number, rate: number, tier: string | null) => ({
    key,
    label,
    cost,
    rarity: "Token",
    games,
    share,
    adjustedWinRate: rate,
    adjustedLow: rate - 0.02,
    adjustedHigh: rate + 0.02,
    tier,
    hasEnoughGames: tier !== null,
  });
  /** Jlockeed's Evil Blueprints built School most, offered and picked, and Empty Plot too few times to read. */
  const BLUEPRINTS = [
    { ...output("meditative-097-3", "School", 2, 30, 0.5, 0.56, "A"), offered: 60, pickRate: 0.667 },
    { ...output("meditative-097-1", "Empty Plot", 0, 10, 0.167, 0.47, null), offered: 40, pickRate: 0.25 },
  ];
  /** The Mother Pancake's Pancakes, made at random: none was offered. */
  const PANCAKES = [
    output("classicplus-012-1", "Devour", 0, 40, 0.571, 0.53, "B"),
    output("classicplus-012-2", "Death Boil", 1, 30, 0.429, 0.47, "C"),
  ];
  /** R5697000: Drone Assembler mk4 made its Drone Interceptor, and a 6-game stray the server calls not relevant. */
  const DRONES = [
    { ...output("stinkyscape-t-drone-interceptor", "Drone Interceptor", 1, 1869, 1, 0.55, "A"), relevant: true },
    { ...output("felinorsvshumans-021", "Scandalous Top Hat", 2, 6, 0, 0.5, null), relevant: false },
  ];
  /** R5697000: a card whose every output is a stray. */
  const STRAYS = [
    { ...output("felinorsvshumans-021", "Scandalous Top Hat", 2, 6, 0.6, 0.5, null), relevant: false },
    { ...output("classicplus-012-1", "Devour", 0, 4, 0.4, 0.5, null), relevant: false },
  ];

  function serve(): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const json = (body: unknown): Promise<Response> => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
        if (url.pathname === "/api/stats/cards") return json(MOCK_CARD_STATS_PROVISIONAL);
        if (url.pathname.startsWith("/api/stats/cards/")) {
          const id = decodeURIComponent(url.pathname.slice("/api/stats/cards/".length));
          const outputs =
            id === "meditative-097"
              ? BLUEPRINTS
              : id === "classicplus-012"
                ? PANCAKES
                : id === "stinkyscapeplus-009"
                  ? DRONES
                  : id === "core-003"
                    ? STRAYS
                    : [];
          return json({ ...MOCK_DRILL_DOWN, face: "all", faces: FACES, variants: [], outputs });
        }
        return json({});
      }),
    );
  }

  const openModal = async (): Promise<HTMLElement> => {
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await within(modal).findByText("Win rate by turn played", undefined, SLOW);
    return modal;
  };
  const toggle = (modal: HTMLElement): HTMLElement => within(modal).getByTestId(statsTestid.extendedToggle);
  const outputRows = (scope: HTMLElement): Promise<HTMLElement[]> =>
    within(scope).findAllByTestId(statsTestid.extendedOutputRow, undefined, SLOW);
  const headers = (scope: HTMLElement): (string | null)[] => [...scope.querySelectorAll("thead th")].map((cell) => cell.textContent);

  it("R5692000 an Outcomes link for a card that rolled nothing opens its first section, Outputs, and shows no Outcomes", async () => {
    serve();
    at("/stats?card=meditative-097&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await within(panel).findByTestId(statsTestid.extendedOutputs, undefined, SLOW);
    expect(within(panel).getByTestId(statsTestid.extendedOutputsTab)).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).queryByTestId(statsTestid.extendedOutcomesTab)).toBeNull();
    expect(within(panel).queryByTestId(statsTestid.extendedRolled)).toBeNull();
  });

  it("R4679001 the Outputs segment lists each output with its thumbnail, name, share, games, tier and adjusted in the server's order, and a Discover's offered and pick rate", async () => {
    asDev();
    serve();
    at("/stats?card=meditative-097");
    render(<StatsRoute />);
    const modal = await openModal();
    // A card with no choice opens the panel on its first section, Outputs, before Radiant vs normal.
    fireEvent.click(toggle(modal));
    const panel = within(modal).getByTestId(statsTestid.extendedPanel);
    expect(within(panel).getByTestId(statsTestid.extendedOutputsTab)).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).getByTestId(statsTestid.extendedOutputsTab).nextElementSibling).toBe(
      within(panel).getByTestId(statsTestid.extendedFacesTab),
    );
    expect(window.location.search).toContain("extended=outputs");
    const rows = await outputRows(panel);
    expect(rows.map((one) => one.getAttribute("data-key"))).toEqual(["meditative-097-3", "meditative-097-1"]);
    const badge = rows[0]!.querySelector(".stats-card-thumb-badge");
    expect(badge).toHaveAttribute("data-rarity", "Token");
    expect(badge).toHaveTextContent("2");
    expect(headers(panel)).toEqual(["Card", "Name", "Share", "Games", "Tier", "Adjusted", "Offered", "Pick rate"]);
    expect([...rows[0]!.querySelectorAll("th, td")].map((cell) => cell.textContent)).toEqual([
      "2",
      "School",
      "50%",
      "30",
      "A",
      "56.0%",
      "60",
      "67%",
    ]);
    expect(within(rows[0]!).getByTestId(statsTestid.extendedTier)).toHaveTextContent("A");
    expect(rows[1]).toHaveTextContent("not enough games");
    expect(rows[1]).toHaveTextContent("25%");
    expect(within(panel).queryByTestId(statsTestid.adjustedRange)).toBeNull();
    cleanup();

    // With the ranges shown, the row that reads a rate shows its range under it.
    at("/stats?card=meditative-097&extended=outputs&ranges=1");
    render(<StatsRoute />);
    const ranged = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await outputRows(ranged);
    expect(within(ranged).getAllByTestId(statsTestid.adjustedRange)).toHaveLength(1);
    cleanup();

    // A card that offers nothing shows neither Offered nor Pick rate.
    at("/stats?card=classicplus-012&extended=outputs");
    render(<StatsRoute />);
    const pancakes = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const made = await outputRows(pancakes);
    expect(made.map((one) => one.getAttribute("data-key"))).toEqual(["classicplus-012-1", "classicplus-012-2"]);
    expect(made[0]).toHaveTextContent("Devour");
    expect(headers(pancakes)).toEqual(["Card", "Name", "Share", "Games", "Tier", "Adjusted"]);
  });

  it("R4679001 the segment shows for a card whose text names a token with none recorded, and not for a card with neither", async () => {
    serve();
    // Call to Chaos names its Chaos Golem and Rush Token, and nothing it made was recorded.
    at("/stats?card=core-095&extended=outputs");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const outputs = await within(panel).findByTestId(statsTestid.extendedOutputs, undefined, SLOW);
    expect(within(panel).getByTestId(statsTestid.extendedOutputsTab)).toHaveAttribute("aria-pressed", "true");
    expect(outputs).toHaveTextContent("No outputs recorded yet.");
    expect(within(outputs).queryByTestId(statsTestid.extendedOutputRow)).toBeNull();
    cleanup();

    // A card that made nothing and names no token: a link to its Outputs opens the section it has.
    at("/stats?card=core-002&extended=outputs");
    render(<StatsRoute />);
    const plain = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await within(plain).findByTestId(statsTestid.drillDownFaceLine, undefined, SLOW);
    expect(within(plain).queryByTestId(statsTestid.extendedOutputsTab)).toBeNull();
    expect(within(plain).queryByTestId(statsTestid.extendedOutputs)).toBeNull();
  });

  it("R4679001 pressing an output row opens that output's drill-down, and the tokens section gives way while the panel is open", async () => {
    serve();
    at("/stats?card=meditative-097");
    render(<StatsRoute />);
    const modal = await openModal();
    // The buildings its text names show until the panel opens, and come back once it closes.
    expect(within(modal).getByTestId(statsTestid.drillDownTokens)).toBeInTheDocument();
    fireEvent.click(toggle(modal));
    expect(within(modal).queryByTestId(statsTestid.drillDownTokens)).toBeNull();
    fireEvent.click(toggle(modal));
    expect(within(modal).getByTestId(statsTestid.drillDownTokens)).toBeInTheDocument();

    const opensSchool = async (open: (row: HTMLElement) => void): Promise<void> => {
      const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
      const [school] = await outputRows(panel);
      open(school!);
      await waitFor(() => expect(new URLSearchParams(window.location.search).get("card")).toBe("meditative-097-3"), SLOW);
      expect(window.location.search).not.toContain("extended=");
      await waitFor(() => expect(requested("/api/stats/cards/meditative-097-3")).not.toHaveLength(0), SLOW);
      const opened = await openModal();
      expect(within(opened).queryByTestId(statsTestid.extendedPanel)).toBeNull();
      expect(toggle(opened)).toHaveAttribute("aria-pressed", "false");
      // The row went with the panel: the focus is on the toggle, inside the dialog.
      expect(toggle(opened)).toHaveFocus();
    };
    // A click on a row.
    fireEvent.click(toggle(modal));
    await opensSchool((row) => fireEvent.click(row));
    cleanup();

    // Enter on a row.
    at("/stats?card=meditative-097&extended=outputs");
    render(<StatsRoute />);
    await opensSchool((row) => fireEvent.keyDown(row, { key: "Enter" }));
  });

  const shownKeys = (rows: HTMLElement[]): (string | null)[] => rows.map((one) => one.getAttribute("data-key"));

  it("R5697000 Outputs opens on Relevant only with the relevant rows alone, says how many it hid, and All shows every row in the server's order", async () => {
    serve();
    at("/stats?card=stinkyscapeplus-009&extended=outputs");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    expect(shownKeys(await outputRows(panel))).toEqual(["stinkyscape-t-drone-interceptor"]);
    expect(within(panel).getByTestId(statsTestid.extendedRelevantOnly)).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).getByTestId(statsTestid.extendedAllRows)).toHaveAttribute("aria-pressed", "false");
    expect(within(panel).getByTestId(statsTestid.extendedHiddenRows)).toHaveTextContent("1 output hidden: not enough games");
    expect(window.location.search).not.toContain("show=");

    // Its link selects All: every row, as the server sent them, and nothing hidden to tell of.
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedShowAll));
    expect(within(panel).getByTestId(statsTestid.extendedAllRows)).toHaveAttribute("aria-pressed", "true");
    expect(shownKeys(await outputRows(panel))).toEqual(["stinkyscape-t-drone-interceptor", "felinorsvshumans-021"]);
    expect(within(panel).queryByTestId(statsTestid.extendedHiddenRows)).toBeNull();
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("show")).toBe("all"), SLOW);

    // Relevant only takes it out of the address again.
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedRelevantOnly));
    expect(shownKeys(await outputRows(panel))).toEqual(["stinkyscape-t-drone-interceptor"]);
    await waitFor(() => expect(window.location.search).not.toContain("show="), SLOW);
    cleanup();

    // Rows from a server that sends no flag, or that hid none, all show, with no line about hidden rows.
    at("/stats?card=meditative-097&extended=outputs");
    render(<StatsRoute />);
    const blueprints = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    expect(await outputRows(blueprints)).toHaveLength(2);
    expect(within(blueprints).queryByTestId(statsTestid.extendedHiddenRows)).toBeNull();
  });

  it("R5697000 show=all opens on All and another card keeps it, and a card whose every row is hidden says so with the count", async () => {
    serve();
    at("/stats?card=core-003&extended=outputs");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    expect(await within(panel).findByTestId(statsTestid.extendedNoneRelevant, undefined, SLOW)).toHaveTextContent(
      "No output has enough games yet.",
    );
    expect(within(panel).queryByTestId(statsTestid.extendedOutputRow)).toBeNull();
    expect(within(panel).queryByText("No outputs recorded yet.")).toBeNull();
    expect(within(panel).getByTestId(statsTestid.extendedHiddenRows)).toHaveTextContent("2 outputs hidden: not enough games");
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedShowAll));
    expect(shownKeys(await outputRows(panel))).toEqual(["felinorsvshumans-021", "classicplus-012-1"]);
    expect(within(panel).queryByTestId(statsTestid.extendedNoneRelevant)).toBeNull();
    cleanup();

    at("/stats?card=stinkyscapeplus-009&extended=outputs&show=all");
    render(<StatsRoute />);
    const all = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const rows = await outputRows(all);
    expect(shownKeys(rows)).toEqual(["stinkyscape-t-drone-interceptor", "felinorsvshumans-021"]);
    expect(within(all).getByTestId(statsTestid.extendedAllRows)).toHaveAttribute("aria-pressed", "true");
    // Opening an output's own drill-down keeps the choice.
    fireEvent.click(rows[0]!);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("card")).toBe("stinkyscape-t-drone-interceptor"), SLOW);
    expect(new URLSearchParams(window.location.search).get("show")).toBe("all");
  });
});

describe("R4707001 R4707002 Extended statistics' rolled outcomes", () => {
  // A card statistics read kept by an earlier test would answer for these filters without asking (R3206000).
  beforeEach(() => {
    clearReadCache();
  });

  const FACES = {
    normal: { games: 30, adjustedWinRate: 0.512, adjustedLow: 0.48, adjustedHigh: 0.544, tier: "B", hasEnoughGames: true },
    radiant: { games: 25, adjustedWinRate: 0.58, adjustedLow: 0.552, adjustedHigh: 0.608, tier: "A", hasEnoughGames: true },
    gap: { gap: 0.068, low: 0.012, high: 0.124 },
  };
  const rolledRow = (key: string, label: string, expected: number, share: number, games: number, rate: number, tier: string | null) => ({
    key,
    label,
    expected,
    share,
    games,
    adjustedWinRate: rate,
    adjustedLow: rate - 0.02,
    adjustedHigh: rate + 0.02,
    tier,
    hasEnoughGames: tier !== null,
  });
  /** Gary the Gambler's six coins: three heads read best, and six heads too seldom to read. */
  const GARY = [
    {
      kind: "coin",
      rows: [
        rolledRow("core-004:3/6", "3 of 6 heads", 0.3125, 0.32, 64, 0.55, "A"),
        rolledRow("core-004:2/6", "2 of 6 heads", 0.234375, 0.25, 50, 0.49, "C"),
        rolledRow("core-004:6/6", "6 of 6 heads", 0.015625, 0.02, 4, 0.6, null),
      ],
    },
  ];
  /** Call to Chaos's ten effects, a tenth each; in neither share's nor the labels' order. */
  const CHAOS = [
    {
      kind: "effect",
      rows: [
        rolledRow("core-095:4", "Make your hand Radiant", 0.1, 0.11, 44, 0.63, "S"),
        rolledRow("core-095:7", "Summon a Chaos Golem", 0.1, 0.09, 36, 0.55, "A"),
        rolledRow("core-095:1", "Heal your hero 30", 0.1, 0.12, 48, 0.5, "B"),
        rolledRow("core-095:9", "Cast a random Call to Chaos", 0.1, 0.08, 5, 0.4, null),
      ],
    },
  ];
  /** The Chaos Golem Call to Chaos summoned. */
  const GOLEM = [
    {
      key: "core-095-1",
      label: "Chaos Golem",
      cost: 10,
      rarity: "Token",
      games: 36,
      share: 1,
      adjustedWinRate: 0.55,
      adjustedLow: 0.53,
      adjustedHigh: 0.57,
      tier: "A",
      hasEnoughGames: true,
    },
  ];
  /** Dice of Doom's 100-sided die: a hit on 67, rare and the best, and every miss. */
  const DOOM = [
    {
      kind: "die",
      rows: [
        rolledRow("stinkyscape-154:hit", "Lands on 67", 0.01, 0.012, 24, 0.71, "S"),
        rolledRow("stinkyscape-154:miss", "Misses 67", 0.99, 0.988, 1976, 0.48, "C"),
      ],
    },
  ];

  /**
   * R5698000: Call to Chaos (Classic+ Edition)'s own entries, each with its group, in the server's order, and two
   * rows of the editions its recast cast, which are not its own.
   */
  const own = (place: number, label: string, rate: number, group: string, unique?: number) => ({
    ...rolledRow(`classicplus-073:${place}`, label, 0.1, 0.1, 30, rate, "B"),
    relevant: true,
    group,
    ...(unique === undefined ? {} : { unique }),
  });
  const chained = (key: string, label: string, rate: number, group: string) => ({
    ...rolledRow(key, label, 1, 1, 6, rate, null),
    relevant: false,
    group,
  });
  const CLASSIC = [
    {
      kind: "effect",
      rows: [
        own(2, "Destroy all enemy permanents", 0.6, "unique", 3),
        own(9, "Cast a random Call to Chaos", 0.58, "other"),
        own(7, "Summon a Classic Golem", 0.55, "golem"),
        own(8, "Replace your deck with random Call to Chaos cards, which cost (0)", 0.52, "more"),
        own(0, "Add 5 random Fruits to your hand, which cost (0)", 0.5, "unique", 1),
        chained("core-095:1", "Call to Chaos (Core Edition): Heal your hero 30", 0.5, "unique"),
        chained("meditative-095:8", "Call to Chaos (Meditative Edition): For the rest of the game, …", 0.5, "more"),
      ],
    },
  ];
  /** R5698000: what Call to Chaos (Classic+ Edition) made: its Golem, and a stray the server calls not relevant. */
  const CLASSIC_OUTPUTS = [
    { ...GOLEM[0]!, key: "classicplus-073-1", label: "Classic Golem", relevant: true },
    { ...GOLEM[0]!, key: "felinorsvshumans-021", label: "Scandalous Top Hat", games: 6, tier: null, hasEnoughGames: false, relevant: false },
  ];

  /** R8850000: Angry Alex's crits, none with enough games yet. */
  const CRITS = [
    {
      kind: "crit",
      rows: [
        rolledRow("vainglorious-068:crit", "Crit", 0.61, 0.58, 12, 0.5, null),
        rolledRow("vainglorious-068:miss", "No crit", 0.39, 0.42, 9, 0.5, null),
      ],
    },
  ];
  /** R8856000: what Book of Knowledge drew, a range of its own. */
  const CHANCES = [
    {
      kind: "chance",
      rows: [
        rolledRow("classic-024:2", "Draw 2", 0.5, 0.48, 40, 0.52, "B"),
        rolledRow("classic-024:1", "Draw 1", 0.5, 0.52, 41, 0.48, "C"),
      ],
    },
  ];
  /** R8850001: Money Machine's flips, one a rare number of coins the server calls not relevant. */
  const RARE_COINS = [
    {
      kind: "coin",
      rows: [
        { ...rolledRow("meditative-054:1/1", "Heads", 0.5, 0.5, 40, 0.52, "B"), relevant: true },
        { ...rolledRow("meditative-054:0/2", "0 of 2 heads", 0.01, 0, 0, 0.5, null), relevant: false },
      ],
    },
  ];
  /** R8850003: a card whose definition flips a coin and whose games recorded none. */
  const UNROLLED = "stinkyscapeplus-020";

  /** Stubs the reads; an older server sends no `rolled`. */
  function serve(older = false): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const json = (body: unknown): Promise<Response> => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
        if (url.pathname === "/api/stats/cards") return json(MOCK_CARD_STATS_PROVISIONAL);
        if (url.pathname.startsWith("/api/stats/cards/")) {
          const id = decodeURIComponent(url.pathname.slice("/api/stats/cards/".length));
          const outputs = id === "core-095" ? GOLEM : id === "classicplus-073" ? CLASSIC_OUTPUTS : [];
          const rolled =
            id === "core-004"
              ? GARY
              : id === "core-095"
                ? CHAOS
                : id === "stinkyscape-154"
                  ? DOOM
                  : id === "classicplus-073"
                    ? CLASSIC
                    : id === "vainglorious-068"
                      ? CRITS
                      : id === "meditative-054"
                        ? RARE_COINS
                        : id === "classic-024"
                          ? CHANCES
                          : [];
          const body = { ...MOCK_DRILL_DOWN, face: "all", faces: FACES, variants: [], outputs };
          return json(older ? body : { ...body, rolled, rollsOutcomes: rolled.length > 0 || id === UNROLLED });
        }
        return json({});
      }),
    );
  }

  const rolledTables = (scope: HTMLElement): Promise<HTMLElement[]> =>
    within(scope).findAllByTestId(statsTestid.extendedRolled, undefined, SLOW);
  const rolledRows = (table: HTMLElement): HTMLElement[] => within(table).getAllByTestId(statsTestid.extendedRolledRow);
  const cells = (row: HTMLElement): (string | null)[] => [...row.querySelectorAll("th, td")].map((cell) => cell.textContent);
  const headers = (scope: HTMLElement): (string | null)[] => [...scope.querySelectorAll("thead th")].map((cell) => cell.textContent);

  it("R4707002 R5692000 a coin card's flips show on Outcomes alone under Coin flips, Expected beside Share", async () => {
    asDev();
    serve();
    // Gary names no token and made nothing: its flips earn the Outcomes segment, and it has no Outputs.
    at("/stats?card=core-004&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const [coins, ...more] = await rolledTables(panel);
    expect(more).toHaveLength(0);
    expect(within(panel).getByTestId(statsTestid.extendedOutcomesTab)).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).queryByTestId(statsTestid.extendedOutputsTab)).toBeNull();
    expect(window.location.search).toContain("extended=outcomes");
    expect(coins).toHaveAttribute("data-kind", "coin");
    expect(coins!.querySelector("caption")).toHaveTextContent("Coin flips");
    // No outputs table and no empty line beside the flips.
    expect(within(panel).queryByTestId(statsTestid.extendedOutputs)).toBeNull();
    expect(panel).not.toHaveTextContent("No outputs recorded yet.");
    // Expected comes right before Share.
    expect(headers(coins!)).toEqual(["Outcome", "Expected", "Share", "Games", "Tier", "Adjusted"]);
    const rows = rolledRows(coins!);
    expect(rows.map((one) => one.getAttribute("data-key"))).toEqual(["core-004:3/6", "core-004:2/6", "core-004:6/6"]);
    expect(cells(rows[0]!)).toEqual(["3 of 6 heads", "31.3%", "32.0%", "64", "A", "55.0%"]);
    expect(within(rows[0]!).getByTestId(statsTestid.extendedTier)).toHaveTextContent("A");
    expect(cells(rows[2]!).slice(0, 3)).toEqual(["6 of 6 heads", "1.6%", "2.0%"]);
    expect(rows[2]).toHaveTextContent("not enough games");
    // A row opens nothing.
    expect(rows[0]).not.toHaveAttribute("role");
    expect(rows[0]).not.toHaveAttribute("tabindex");
    expect(within(panel).queryByTestId(statsTestid.adjustedRange)).toBeNull();
    cleanup();

    // With the ranges shown, each row that reads a rate shows its range under it.
    at("/stats?card=core-004&extended=outcomes&ranges=1");
    render(<StatsRoute />);
    const ranged = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await rolledTables(ranged);
    expect(within(ranged).getAllByTestId(statsTestid.adjustedRange)).toHaveLength(2);
    cleanup();

    // An older server sends no rolled outcomes, and Gary has no Outcomes segment.
    clearReadCache();
    asDev();
    serve(true);
    at("/stats?card=core-004&extended=outcomes");
    render(<StatsRoute />);
    const older = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await within(older).findByTestId(statsTestid.drillDownFaceLine, undefined, SLOW);
    expect(within(older).queryByTestId(statsTestid.extendedOutcomesTab)).toBeNull();
    expect(within(older).queryByTestId(statsTestid.extendedOutputsTab)).toBeNull();
    expect(within(older).queryByTestId(statsTestid.extendedRolled)).toBeNull();
  });

  describe("R10100000 the roll table's outcomes read in the reader's language", () => {
    it.each([
      ["zh-CN", "6枚硬币中3枚正面"],
      ["es", "3 de 6 caras"],
      ["id", "3 dari 6 gambar"],
    ] as const)("in %s", async (locale, heads) => {
      const english = /\b(?:your|hand|deck|every|cost)\b/iu;
      asDev();
      serve();
      try {
        await act(async () => {
          await setLocale(locale);
        });
        at("/stats?card=core-004&extended=outcomes");
        render(<StatsRoute />);
        const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
        const [coins] = await rolledTables(panel);
        expect(cells(rolledRows(coins!)[0]!)[0], locale).toBe(heads);
        cleanup();
        at("/stats?card=core-095&extended=outcomes");
        render(<StatsRoute />);
        const effects = await rolledTables(await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW));
        for (const row of effects.flatMap(rolledRows)) expect(cells(row)[0], locale).not.toMatch(english);
        cleanup();
      } finally {
        resetLocaleForTests();
      }
    });
  });

  it("R5692000 Call to Chaos's outputs and its rolled effects sit on two segments, Outputs then Outcomes, and the address follows", async () => {
    serve();
    at("/stats?card=core-095&extended=outputs");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const outputs = await within(panel).findByTestId(statsTestid.extendedOutputs, undefined, SLOW);
    expect(within(outputs).getByTestId(statsTestid.extendedOutputRow)).toHaveTextContent("Chaos Golem");
    // Outputs holds the outputs table alone; its segments run Outputs, Outcomes, Radiant vs normal.
    expect(within(panel).queryByTestId(statsTestid.extendedRolled)).toBeNull();
    const outcomesTab = within(panel).getByTestId(statsTestid.extendedOutcomesTab);
    expect(within(panel).getByTestId(statsTestid.extendedOutputsTab).nextElementSibling).toBe(outcomesTab);
    expect(outcomesTab.nextElementSibling).toBe(within(panel).getByTestId(statsTestid.extendedFacesTab));
    expect(outcomesTab).toHaveTextContent("Outcomes");
    // Pressing Outcomes shows the rolled tables alone and writes it to the address.
    fireEvent.click(outcomesTab);
    const [effects, ...more] = await rolledTables(panel);
    expect(more).toHaveLength(0);
    expect(within(panel).queryByTestId(statsTestid.extendedOutputs)).toBeNull();
    expect(outcomesTab).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(window.location.search).toContain("extended=outcomes"));
    expect(effects).toHaveAttribute("data-kind", "effect");
    expect(effects!.querySelector("caption")).toHaveTextContent("Rolled effects");
    // The server's order, its words as they are.
    const rows = rolledRows(effects!);
    expect(rows.map((one) => one.getAttribute("data-key"))).toEqual(["core-095:4", "core-095:7", "core-095:1", "core-095:9"]);
    expect(rows.map((one) => one.querySelector("th")?.textContent ?? null)).toEqual([
      "Make your hand Radiant",
      "Summon a Chaos Golem",
      "Heal your hero 30",
      "Cast a random Call to Chaos",
    ]);
    expect(cells(rows[2]!)).toEqual(["Heal your hero 30", "10.0%", "12.0%", "48", "B", "50.0%"]);
    expect(rows[3]).toHaveTextContent("not enough games");
  });

  it("R4707002 R5692000 Dice of Doom's dice under Dice, and an Outputs link for a card that only rolled opens Outcomes", async () => {
    serve();
    // An old `extended=outputs` link: Dice of Doom made nothing, so its first section, Outcomes, opens.
    at("/stats?card=stinkyscape-154&extended=outputs");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const [dice, ...more] = await rolledTables(panel);
    expect(more).toHaveLength(0);
    expect(within(panel).getByTestId(statsTestid.extendedOutcomesTab)).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).queryByTestId(statsTestid.extendedOutputsTab)).toBeNull();
    expect(dice).toHaveAttribute("data-kind", "die");
    expect(dice!.querySelector("caption")).toHaveTextContent("Dice");
    expect(within(panel).queryByTestId(statsTestid.extendedOutputs)).toBeNull();
    const rows = rolledRows(dice!);
    expect(rows.map(cells)).toEqual([
      ["Lands on 67", "1.0%", "1.2%", "24", "S", "71.0%"],
      ["Misses 67", "99.0%", "98.8%", "1,976", "C", "48.0%"],
    ]);
  });

  const rowKeys = (table: HTMLElement): (string | null)[] => rolledRows(table).map((one) => one.getAttribute("data-key"));
  const rowNames = (table: HTMLElement): (string | null)[] => rolledRows(table).map((one) => one.querySelector("th")!.textContent);

  it("R5698000 R6215000 Relevant only lists a Call to Chaos's own entries as Golem, More Call to Chaos, Other Call to Chaos and Unique 1 to N, each with its words, hiding its chain's, and All shows every row as sent", async () => {
    serve();
    at("/stats?card=classicplus-073&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const [effects] = await rolledTables(panel);
    expect(within(panel).getByTestId(statsTestid.extendedRelevantOnly)).toHaveAttribute("aria-pressed", "true");
    expect(rowKeys(effects!)).toEqual([
      "classicplus-073:7",
      "classicplus-073:8",
      "classicplus-073:9",
      "classicplus-073:0",
      "classicplus-073:2",
    ]);
    expect(rowNames(effects!)).toEqual([
      "Golem — Summon a Classic Golem",
      "More Call to Chaos — Replace your deck with random Call to Chaos cards, which cost (0)",
      "Other Call to Chaos — Cast a random Call to Chaos",
      "Unique 1 — Add 5 random Fruits to your hand, which cost (0)",
      "Unique 3 — Destroy all enemy permanents",
    ]);
    // R6215000: a group's words are on the row, not only in a hover title a phone has none of.
    expect(rolledRows(effects!)[0]!.querySelector("th")).not.toHaveAttribute("title");
    expect(within(panel).getByTestId(statsTestid.extendedHiddenRows)).toHaveTextContent("2 outcomes from other editions hidden");

    fireEvent.click(within(panel).getByTestId(statsTestid.extendedShowAll));
    const [all] = await rolledTables(panel);
    expect(within(panel).getByTestId(statsTestid.extendedAllRows)).toHaveAttribute("aria-pressed", "true");
    expect(rowKeys(all!)).toEqual(CLASSIC[0]!.rows.map((row) => row.key));
    expect(rowNames(all!)).toEqual(CLASSIC[0]!.rows.map((row) => row.label));
    expect(within(panel).queryByTestId(statsTestid.extendedHiddenRows)).toBeNull();
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("show")).toBe("all"), SLOW);
  });

  it("R8850000 a card's crits show under Crits, and R8850003 a line says none has enough games", async () => {
    serve();
    at("/stats?card=vainglorious-068&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const [crits] = await rolledTables(panel);
    expect(crits).toHaveAttribute("data-kind", "crit");
    expect(crits!.querySelector("caption")).toHaveTextContent("Crits");
    expect(rowNames(crits!)).toEqual(["Crit", "No crit"]);
    expect(within(panel).getByTestId(statsTestid.extendedOutcomesFew)).toHaveTextContent("No outcome has enough games yet.");
  });

  it("R8856000 a card's own printed chance or range shows under Chances", async () => {
    serve();
    at("/stats?card=classic-024&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const [chances] = await rolledTables(panel);
    expect(chances).toHaveAttribute("data-kind", "chance");
    expect(chances!.querySelector("caption")).toHaveTextContent("Chances");
    expect(rowNames(chances!)).toEqual(["Draw 2", "Draw 1"]);
  });

  it("R8850001 the outcomes of a rare number of coins are hidden under Relevant only and counted", async () => {
    serve();
    at("/stats?card=meditative-054&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    const [coins] = await rolledTables(panel);
    expect(rowNames(coins!)).toEqual(["Heads"]);
    expect(within(panel).queryByTestId(statsTestid.extendedOutcomesFew)).toBeNull();
    expect(within(panel).getByTestId(statsTestid.extendedHiddenRows)).toHaveTextContent("1 outcome of a rare number of coins hidden");
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedShowAll));
    expect(rowNames((await rolledTables(panel))[0]!)).toEqual(["Heads", "0 of 2 heads"]);
  });

  it("R8850003 a card that rolls has Outcomes before any came up, with a line that says so and no switch", async () => {
    serve();
    at(`/stats?card=${UNROLLED}&extended=outcomes`);
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    expect(await within(panel).findByTestId(statsTestid.extendedOutcomesFew, undefined, SLOW)).toHaveTextContent("No outcomes recorded yet.");
    expect(within(panel).getByTestId(statsTestid.extendedOutcomesTab)).toHaveAttribute("aria-pressed", "true");
    expect(within(panel).queryByTestId(statsTestid.extendedRolled)).toBeNull();
    expect(within(panel).queryByTestId(statsTestid.extendedRelevantOnly)).toBeNull();
  });

  it("R5698000 one choice covers Outputs and Outcomes, and coins and dice show the same rows under both", async () => {
    serve();
    at("/stats?card=classicplus-073&extended=outcomes");
    render(<StatsRoute />);
    const panel = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
    await rolledTables(panel);
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedAllRows));
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedOutputsTab));
    expect(within(panel).getByTestId(statsTestid.extendedAllRows)).toHaveAttribute("aria-pressed", "true");
    expect(await within(panel).findAllByTestId(statsTestid.extendedOutputRow, undefined, SLOW)).toHaveLength(2);
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedRelevantOnly));
    expect(within(panel).getAllByTestId(statsTestid.extendedOutputRow)).toHaveLength(1);
    fireEvent.click(within(panel).getByTestId(statsTestid.extendedOutcomesTab));
    expect(within(panel).getByTestId(statsTestid.extendedRelevantOnly)).toHaveAttribute("aria-pressed", "true");
    expect(rolledRows((await rolledTables(panel))[0]!)).toHaveLength(5);
    cleanup();

    for (const card of ["core-004", "stinkyscape-154"]) {
      const shown: (string | null)[][] = [];
      for (const show of ["", "&show=all"]) {
        at(`/stats?card=${card}&extended=outcomes${show}`);
        render(<StatsRoute />);
        const scope = await screen.findByTestId(statsTestid.extendedPanel, undefined, SLOW);
        const [table] = await rolledTables(scope);
        shown.push(rowNames(table!));
        expect(within(scope).queryByTestId(statsTestid.extendedHiddenRows)).toBeNull();
        cleanup();
      }
      expect(shown[0]).toEqual(shown[1]);
    }
  });
});

describe("R5694000 R5694001 R5694002 the Traits filter and an X cost", () => {
  beforeEach(() => {
    asDev();
  });

  /** A card's row with the `traits` the server sends for it (R5694001); the client decides none. */
  function traited(id: string, name: string, rarity: string, traits: CardTrait[], cost = 3) {
    return { id, name, cost, rarity, set: "core", games: 30, winRate: 0.5, adjustedWinRate: 0.5, playRate: 0.3, hasEnoughGames: true, traits };
  }
  // Plague Chalice costs X, which the server sends as 0 (R5694000).
  const CHALICE = traited("classic-087", "Plague Chalice", "Epic", ["xCost", "oneOutcome"], 0);
  const ORCA = traited("stinkyscape-079", "Orca", "Legendary", ["embiggen", "multipleOutcomes"]);
  const PREP = traited("classic-035", "Prep", "Common", ["embiggen", "multipleOutcomes", "choices"]);
  const FLOOD = traited("core-017", "Flood", "Rare", ["chooseOne", "multipleOutcomes", "choices"]);
  const PLAIN = traited("core-001", "Spark Pup", "Common", ["oneOutcome"], 1);
  const CARDS = [CHALICE, ORCA, PREP, FLOOD, PLAIN];

  /** Answers the card statistics with `CARDS` and `created`, keeping only the rarity the read asks for, as the server does. */
  function serveCards(created: unknown[] = []): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const rarity = url.searchParams.get("rarity");
        const answer =
          url.pathname === "/api/stats/cards"
            ? { ...MOCK_CARD_STATS_PROVISIONAL, cards: CARDS.filter((card) => rarity === null || card.rarity === rarity), created }
            : {};
        return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
      }),
    );
  }

  /** The ids a table lists, sorted. */
  function listed(table: HTMLElement): string[] {
    return [...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id") ?? "").sort();
  }

  function traitButton(trait: CardTrait): HTMLElement {
    const button = screen.getAllByTestId(statsTestid.traitToggle).find((b) => b.getAttribute("data-trait") === trait);
    if (button === undefined) throw new Error(`no ${trait} button`);
    return button;
  }

  it("R5694000 an X-cost card's badge reads X in the table and the grid, and the cost filter's X is asked for and kept as cost=x", async () => {
    serveCards();
    at("/stats?cost=x");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.getByLabelText("Filter by cost")).toHaveValue("x");
    await waitFor(() => expect(requested("/api/stats/cards").some((url) => url.searchParams.get("cost") === "x")).toBe(true), SLOW);
    expect(table.querySelector('tr[data-card-id="classic-087"] .stats-card-thumb-badge')).toHaveTextContent(/^X$/);
    expect(table.querySelector('tr[data-card-id="core-001"] .stats-card-thumb-badge')).toHaveTextContent(/^1$/);

    fireEvent.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid, undefined, SLOW);
    await waitFor(() => expect(grid.querySelector('[data-card-id="classic-087"] .cost-gem')).toHaveTextContent(/^X$/), SLOW);

    fireEvent.change(screen.getByLabelText("Filter by cost"), { target: { value: "0" } });
    await waitFor(() => expect(requested("/api/stats/cards").some((url) => url.searchParams.get("cost") === "0")).toBe(true), SLOW);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("cost")).toBe("0"), SLOW);
  });

  it("R5694000 the Running table badges an X-cost card X", async () => {
    clearReadCache();
    asDev();
    /** A live play version as `GET /api/stats/versions` sends it. */
    const live = (card: string, name: string) => ({
      id: `${card}~v0.2.0`,
      card,
      name,
      first: "v0.2.0",
      last: "v0.2.0",
      live: true,
      patches: 1,
      firstShipped: 0,
      iteration: "v1",
      iterationSort: [1, 0, ""],
      games: 10,
      adjustedWinRate: 0.5,
      adjustedLow: 0.4,
      adjustedHigh: 0.6,
      tier: null,
      hasEnoughGames: false,
      winRate: null,
      playRate: null,
    });
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/versions") {
          return Promise.resolve(
            new Response(
              JSON.stringify({
                pilot: "merged",
                mode: "all",
                field: { center: 0, spread: 0.05, cards: 2, baseline: 0.5, drawnFloor: 20 },
                bandLow: 0.47,
                bandHigh: 0.53,
                minSample: 20,
                versions: [live("classic-087", "Plague Chalice"), live("core-001", "Spark Pup")],
              }),
              { status: 200 },
            ),
          );
        }
        if (url.pathname === "/api/stats/hall-of-fame") return Promise.resolve(new Response("{}", { status: 500 }));
        if (url.pathname.startsWith("/api/stats/cards/")) {
          return Promise.resolve(new Response(JSON.stringify(MOCK_DRILL_DOWN), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return Promise.resolve(new Response(JSON.stringify({}), { status: 200 }));
        return Promise.resolve(new Response(JSON.stringify({ ...MOCK_CARD_STATS_PROVISIONAL, cards: CARDS }), { status: 200 }));
      }),
    );
    at("/stats?tab=experimental");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.runningTable, undefined, SLOW);
    expect(table.querySelector('tr[data-card-id="classic-087"] .stats-card-thumb-badge')).toHaveTextContent(/^X$/);
    expect(table.querySelector('tr[data-card-id="core-001"] .stats-card-thumb-badge')).toHaveTextContent(/^1$/);
  });

  it("R5694002 with no trait on every card is listed; Embiggen and X cost list the cards with either, kept as traits=", async () => {
    serveCards();
    at("/stats");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await openAdvanced();
    await waitFor(() => expect(listed(table)).toEqual(CARDS.map((card) => card.id).sort()), SLOW);
    for (const button of screen.getAllByTestId(statsTestid.traitToggle)) expect(button).toHaveAttribute("aria-pressed", "false");
    expect(screen.getAllByTestId(statsTestid.traitToggle).map((b) => b.textContent)).toEqual([
      "X cost",
      "Embiggen",
      "Choose one",
      "Call to Chaos",
      "Dice and coins",
      "Multiple outcomes",
      "One outcome",
      "Choices",
      "Outputs",
      "Outcomes",
    ]);

    fireEvent.click(traitButton("embiggen"));
    expect(listed(table)).toEqual(["classic-035", "stinkyscape-079"]);
    fireEvent.click(traitButton("xCost"));
    expect(traitButton("xCost")).toHaveAttribute("aria-pressed", "true");
    expect(listed(table)).toEqual(["classic-035", "classic-087", "stinkyscape-079"]);
    // Kept in the row's order, whichever was turned on first.
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("traits")).toBe("xCost,embiggen"), SLOW);

    fireEvent.click(traitButton("embiggen"));
    fireEvent.click(traitButton("xCost"));
    expect(listed(table)).toEqual(CARDS.map((card) => card.id).sort());
    await waitFor(() => expect(new URLSearchParams(window.location.search).has("traits")).toBe(false), SLOW);
  });

  it("R5694002 the Traits filter ANDs with the other filters, an address sets it, and a name the page does not offer is left out", async () => {
    serveCards();
    at("/stats?traits=embiggen&rarity=Legendary");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(traitButton("embiggen")).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(listed(table)).toEqual(["stinkyscape-079"]), SLOW);
    cleanup();

    serveCards();
    at("/stats?traits=bogus,choices");
    render(<StatsRoute />);
    const again = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await waitFor(() => expect(listed(again)).toEqual(["classic-035", "core-017"]), SLOW);
    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "flood" } });
    expect(listed(again)).toEqual(["core-017"]);
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("traits")).toBe("choices"), SLOW);
  });

  it("R5694002 R8229000 the token rows read the same Traits", async () => {
    const rush = { ...traited("core-t-rush", "Rush Token", "Token", ["oneOutcome"], 1), window: { from: "0.2.0", liveGames: 0, source: "provisional", counted: [] } };
    const vending = { ...traited("felinorsvshumans-115", "Vending Machine", "Token", ["callToChaos", "multipleOutcomes"], 2), window: rush.window };
    serveCards([rush, vending]);
    at("/stats?traits=callToChaos&tokens=only");
    render(<StatsRoute />);
    await waitFor(() => expect(document.querySelector('tr[data-card-id="felinorsvshumans-115"]')).not.toBeNull(), SLOW);
    expect(document.querySelector('tr[data-card-id="core-t-rush"]')).toBeNull();
    expect(traitButton("callToChaos")).toHaveAttribute("aria-pressed", "true");
  });
});

describe("R7324000 R7324001 a player's page, a dev account's Advanced and AI competence", () => {
  /** The table's header words, sort arrows dropped. */
  const headersOf = (table: HTMLElement): string[] =>
    within(table)
      .getAllByRole("columnheader")
      .map((th) => (th.textContent ?? "").replace(/[↑↓]/g, "").trim());

  /** R7324001: a card's AI competence as its cell prints it. */
  function aiText(id: string): string {
    const competence = aiCompetence(id);
    return competence === null ? "—" : `${competence.percent}%`;
  }

  /** The Cards table's AI competence cells, top to bottom; a card with none as null. */
  const competences = (table: HTMLElement): (number | null)[] =>
    within(table)
      .getAllByTestId(statsTestid.aiCompetenceCell)
      .map((cell) => (cell.textContent === "—" ? null : Number.parseFloat(cell.textContent ?? "")));

  /** Whether `figures` runs in `dir` with every null after the numbers. */
  function inOrder(figures: (number | null)[], dir: "asc" | "desc"): boolean {
    const known = figures.filter((figure): figure is number => figure !== null);
    const nullsLast = figures.slice(known.length).every((figure) => figure === null);
    return nullsLast && known.every((figure, at) => at === 0 || (dir === "desc" ? known[at - 1]! >= figure : known[at - 1]! <= figure));
  }

  /** A card the catalog lacks, which has no AI competence. */
  const NONE = { ...MOCK_CARD_STATS_PROVISIONAL.cards[0]!, id: "no-such-card", name: "Nobody's Card", games: 40 };

  it("R7324000 R7324001 a player sees three tabs, the search, the filters, Sort and View, and the table's everyday columns, and none of the advanced controls", async () => {
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Cards", "Sets", "Players"]);
    expect(screen.getByTestId(statsTestid.searchInput)).toBeInTheDocument();
    for (const label of ["Filter by set", "Filter by rarity", "Filter by cost"]) expect(screen.getByLabelText(label)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.sortSelect)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.sortDir)).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "View" })).toBeInTheDocument();
    expect(headersOf(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted", "AI competence", "Play rate"]);
    expect(
      within(screen.getByTestId(statsTestid.sortSelect))
        .getAllByRole("option")
        .map((option) => option.getAttribute("value")),
    ).toEqual(["name", "games", "tier", "adjustedWinRate", "aiCompetence", "playRate"]);

    for (const gone of [
      statsTestid.tabExperimental,
      statsTestid.advancedToggle,
      statsTestid.advancedPanel,
      statsTestid.modeSelect,
      statsTestid.traitsRow,
      statsTestid.faceAll,
      statsTestid.rangesToggle,
      statsTestid.plainTextToggle,
      statsTestid.columnGames,
      statsTestid.columnPlayRate,
      statsTestid.gamesPanel,
      statsTestid.fetchLive,
    ]) {
      expect(screen.queryByTestId(gone), gone).toBeNull();
    }
    expect(screen.queryByLabelText("Filter by keyword")).toBeNull();
    expect(screen.queryByText("not enough games")).toBeNull();
  });

  it("R7324000 R7324001 a player's grid shows AI competence, and no Decisiveness or Win rate", async () => {
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const item = (await screen.findByTestId(statsTestid.cardsGrid)).querySelector<HTMLElement>('[data-card-id="core-001"]')!;
    expect([...item.querySelectorAll("dt")].map((dt) => dt.textContent)).toEqual(["Tier", "Adjusted", "AI competence", "Games"]);
  });

  it("R7324000 R7324001 R8229000 a player's old link to the Tokens tab opens the Cards table on the deck cards: no Tokens group, AI competence and no Decisiveness", async () => {
    // R3206000: a kept read would answer without the Created cards.
    clearReadCache();
    const rush = { id: "core-t-rush", name: "Rush Token", cost: 1, rarity: "Token", set: "Core", games: 55, hasEnoughGames: true, tier: "B", adjustedWinRate: 0.521 };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const answer = url.pathname === "/api/stats/cards" ? { ...MOCK_CARD_STATS_PROVISIONAL, created: [rush] } : {};
        return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
      }),
    );
    at("/stats?tab=tokens");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    expect(screen.queryByTestId(statsTestid.advancedToggle)).toBeNull();
    expect(table.querySelector('[data-card-id="core-t-rush"]')).toBeNull();
    expect(headersOf(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted", "AI competence", "Play rate"]);
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);
  });

  it("R7324000 a player's shared link holding a dev account's settings opens at their defaults, never stuck, and the address lets them go", async () => {
    at("/stats?tab=experimental&face=radiant&traits=embiggen&keyword=Taunt&mode=bo1&ranges=1&sort=decisiveness");
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    // The Cards tab, every card listed, by Adjusted, no range, every mode and no face asked for.
    expect(screen.getByTestId(statsTestid.tabCards)).toHaveAttribute("aria-selected", "true");
    expect([...table.querySelectorAll("tbody tr")].map((row) => row.getAttribute("data-card-id"))).toEqual(["core-001", "core-003", "core-002"]);
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("adjustedWinRate");
    expect(within(table).getByRole("columnheader", { name: /Adjusted/ })).toHaveAttribute("aria-sort", "descending");
    expect(screen.queryByTestId(statsTestid.adjustedRange)).toBeNull();
    const asked = requested("/api/stats/cards");
    expect(asked.length).toBeGreaterThan(0);
    await waitFor(() => {
      const last = requested("/api/stats/cards").at(-1)!;
      expect(last.searchParams.get("mode")).toBe("all");
      expect(last.searchParams.has("face")).toBe(false);
    }, SLOW);
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);
  });

  it("R7324000 a dev account gets the advanced controls in one Advanced, closed by default, and the Experimental tab", async () => {
    asDev();
    const user = userEvent.setup();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Cards", "Sets", "Players", "Experimental"]);
    expect(headersOf(table)).toEqual(["Card", "Name", "Games", "Tier", "Adjusted", "Decisiveness", "Win rate", "AI competence", "Play rate"]);
    const toggle = screen.getByTestId(statsTestid.advancedToggle);
    expect(toggle).toHaveTextContent("Advanced");
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByTestId(statsTestid.advancedPanel)).toBeNull();
    expect(screen.queryByLabelText("Filter by keyword")).toBeNull();
    expect(screen.queryByTestId(statsTestid.rangesToggle)).toBeNull();

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    const panel = screen.getByTestId(statsTestid.advancedPanel);
    expect(toggle).toHaveAttribute("aria-controls", panel.id);
    for (const name of ["Filters", "Traits", "Face", "Show", "Columns"]) expect(within(panel).getByRole("group", { name })).toBeInTheDocument();
    expect(within(panel).getByLabelText("Filter by keyword")).toBeInTheDocument();
    expect(within(panel).getByTestId(statsTestid.modeSelect)).toBeInTheDocument();
    for (const id of [statsTestid.rangesToggle, statsTestid.plainTextToggle, statsTestid.columnDecisiveness, statsTestid.columnWinRate, statsTestid.gamesPanel, statsTestid.fetchLive]) {
      expect(within(panel).getByTestId(id), id).toBeInTheDocument();
    }
    // Every trait is there to press, in a row that wraps.
    expect(within(panel).getAllByTestId(statsTestid.traitToggle).length).toBeGreaterThan(0);
    expect(within(panel).getByTestId(statsTestid.traitsRow).querySelector(".stats-chips")).not.toBeNull();

    // Decisiveness and Win rate each go with their switch.
    await user.click(screen.getByTestId(statsTestid.columnWinRate));
    expect(headersOf(screen.getByTestId(statsTestid.cardsTable))).not.toContain("Win rate");
    await user.click(toggle);
    expect(screen.queryByTestId(statsTestid.advancedPanel)).toBeNull();
  });

  it("R7324000 an address holding one of Advanced's settings opens it; closed, it counts what differs, and Reset all puts them back", async () => {
    asDev();
    at("/stats?face=radiant&ranges=1");
    const user = userEvent.setup();
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const toggle = screen.getByTestId(statsTestid.advancedToggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByTestId(statsTestid.faceRadiant)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(statsTestid.rangesToggle)).toHaveAttribute("aria-pressed", "true");

    await user.click(toggle);
    expect(screen.getByTestId(statsTestid.advancedCount)).toHaveTextContent("2");
    expect(toggle).toHaveAccessibleName("Advanced, 2 changed");

    await user.click(toggle);
    await user.click(screen.getByTestId(statsTestid.advancedReset));
    expect(screen.getByTestId(statsTestid.faceAll)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(statsTestid.rangesToggle)).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByTestId(statsTestid.advancedReset)).toBeNull();
    await waitFor(() => expect(window.location.search).toBe(""), SLOW);
    await user.click(toggle);
    expect(screen.queryByTestId(statsTestid.advancedCount)).toBeNull();
    expect(toggle).toHaveAccessibleName("Advanced");
  });

  it("R7324000 the account answers after the first paint: until then a dev account's address is kept, then the page honours it", async () => {
    signIn("late-dev-token");
    devTokens.add("late-dev-token");
    const held = holdFetch((url) => url.pathname === "/api/auth/me");
    at("/stats?face=radiant&mode=bo1");
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    // Not yet known: the address keeps its settings, and no dev control shows.
    expect(screen.queryByTestId(statsTestid.advancedToggle)).toBeNull();
    await waitFor(() => expect(held.length).toBe(1), SLOW);
    expect(new URLSearchParams(window.location.search).get("face")).toBe("radiant");
    expect(new URLSearchParams(window.location.search).get("mode")).toBe("bo1");

    await act(async () => {
      held[0]!.answer(meBody({ isDev: true }));
    });
    // A dev account: Advanced opens on what the address set, and the page reads it.
    expect(await screen.findByTestId(statsTestid.advancedPanel, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(statsTestid.faceRadiant)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(statsTestid.modeSelect)).toHaveValue("bo1");
    await waitFor(() => expect(requested("/api/stats/cards").at(-1)?.searchParams.get("face")).toBe("radiant"), SLOW);
  });

  it("R7324001 the Cards table's AI competence column reads the module, — for none, and sorts highest first, none last both ways", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        const answer = url.pathname === "/api/stats/cards" ? { ...MOCK_CARD_STATS_PROVISIONAL, cards: [...MOCK_CARD_STATS_PROVISIONAL.cards, NONE] } : {};
        return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
      }),
    );
    const user = userEvent.setup();
    render(<StatsRoute />);
    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    for (const row of table.querySelectorAll<HTMLElement>("tbody tr")) {
      const id = row.getAttribute("data-card-id")!;
      const cell = within(row).getByTestId(statsTestid.aiCompetenceCell);
      expect(cell).toHaveTextContent(aiText(id));
      expect(cell.getAttribute("title") ?? "").toMatch(/^AI competence/);
    }
    expect(within(table.querySelector<HTMLElement>('tr[data-card-id="no-such-card"]')!).getByTestId(statsTestid.aiCompetenceCell)).toHaveTextContent("—");
    expect(aiText("core-001")).toMatch(/^\d+%$/);

    const header = screen.getByTestId(statsTestid.aiCompetenceHeader);
    expect(header).toHaveAttribute("aria-sort", "none");
    await user.click(header);
    expect(header).toHaveAttribute("aria-sort", "descending");
    expect(screen.getByTestId(statsTestid.sortSelect)).toHaveValue("aiCompetence");
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sort")).toBe("aiCompetence"), SLOW);
    expect(competences(table).at(-1)).toBeNull();
    expect(inOrder(competences(table), "desc")).toBe(true);
    await user.click(header);
    expect(header).toHaveAttribute("aria-sort", "ascending");
    expect(competences(table).at(-1)).toBeNull();
    expect(inOrder(competences(table), "asc")).toBe(true);

    // The grid shows it too, and the Sort select sets the same sort.
    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    expect(within(grid.querySelector<HTMLElement>('[data-card-id="core-001"]')!).getByTestId(statsTestid.aiCompetenceCell)).toHaveTextContent(aiText("core-001"));
  });

  it("R7324001 the drill-down shows the card's AI competence from its first paint, while its figures load and once they fail", async () => {
    const held = holdFetch((url) => url.pathname === "/api/stats/cards/core-001");
    at("/stats?card=core-001");
    render(<StatsRoute />);
    const modal = await screen.findByTestId(statsTestid.drillDownModal, undefined, SLOW);
    await waitFor(() => expect(held.length).toBeGreaterThan(0), SLOW);
    const competence = within(modal).getByTestId(statsTestid.drillDownCompetence);
    expect(competence).toHaveTextContent(`AI competence ${aiText("core-001")}`);
    expect(within(modal).queryByText("Win rate by turn played")).toBeNull();

    await act(async () => {
      for (const request of held) request.answer({ error: { code: "internal", message: "no" } }, 500);
    });
    await waitFor(() => expect(within(modal).queryByTestId(statsTestid.drillDownCompetence)).toHaveTextContent(aiText("core-001")), SLOW);
  });
});

describe("R5974000 /stats' top on a phone", () => {
  /** The rule body that opens with `selector {`, comments dropped and whitespace flattened. */
  function ruleBody(css: string, selector: string): string {
    const flat = css.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\s+/g, " ");
    const at = flat.indexOf(`${selector} {`);
    return at < 0 ? "" : flat.slice(at, flat.indexOf("}", at));
  }
  const PHONE = "@media (max-width: 600px)";
  const FADE = "mask-image: linear-gradient(90deg, var(--pal-black) calc(100% - var(--space-9)), transparent);";

  it("R5974000 a patch tab never shrinks below its words, and the tab rows fade out where they scroll on", () => {
    const css = readFileSync(resolve(HERE, "stats.css"), "utf8");
    const phone = css.slice(css.lastIndexOf(PHONE));
    const desktop = css.slice(0, css.lastIndexOf(PHONE));
    const tab = ".tavern.app-shell.stats-page .stats-patch-bar .stats-patch-tabs button.segmented__item.stats-patch-tab";
    const strip = ".stats-page .stats-patch-bar .stats-patch-tabs.stats-segmented";
    const rows = `.stats-tabs, ${strip}`;
    const step = ".tavern.app-shell.stats-page .stats-patch-bar button.stats-patch-step";
    expect(ruleBody(phone, tab)).toContain("flex: 0 0 auto;");
    expect(ruleBody(phone, rows)).toContain("padding-inline-end: var(--space-9);");
    expect(ruleBody(phone, rows)).toContain(FADE);
    expect(ruleBody(phone, step)).toContain("min-width: var(--hit-min);");
    expect(desktop).not.toContain("mask-image");
    // The segmented well's own padding (R7324002) once outranked the strip's end padding, so its last tab stayed
    // under the fade (#7360): the strip's selector holds at least as many classes as the well's.
    const well = ".stats-page .stats-segmented.segmented";
    expect(ruleBody(desktop, well)).toContain("padding:");
    const classes = (selector: string): number => selector.split(".").length - 1;
    expect(classes(strip)).toBeGreaterThanOrEqual(classes(well));
  });

  it("R5974000 R7324000 with the games tile gone no rule slims a page-level tile, and the Sets tab's leaders stay columns", () => {
    const css = readFileSync(resolve(HERE, "stats.css"), "utf8");
    expect(ruleBody(css, ".stats-page > .stats-summary-tiles .stats-summary-tile")).toBe("");
    expect(ruleBody(css.slice(0, css.lastIndexOf(PHONE)), ".stats-summary-tile")).not.toContain("flex-direction: row");
  });

  it("R5974000 no chip takes a line of its own: the header rule that did is gone", () => {
    const css = readFileSync(resolve(HERE, "top-bar.css"), "utf8");
    expect(css).not.toContain("margin-inline-end: 100%");
    expect(css).toContain(".stats-page .screen-nav__extra:has(.stats-fetch-live)");
    expect(css).toContain(".stats-page .screen-nav {");
  });
});

describe("R711000 the stats page groups its counts", () => {
  it("R711000 Games in the Cards table and grid, and the players' Games, Destroyed and Defeated, are grouped", async () => {
    const cards = { ...MOCK_CARD_STATS_PROVISIONAL, cards: MOCK_CARD_STATS_PROVISIONAL.cards.map((c) => (c.id === "core-001" ? { ...c, games: 12_345 } : c)) };
    const [alpha] = MOCK_PLAYERS.players;
    const players = { ...MOCK_PLAYERS, players: [{ ...alpha!, games: 4_500, funStats: { ...alpha!.funStats, totalDestroyed: 1_234, totalDefeated: 5_678 } }] };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = String(input);
        const body = url.includes("/api/stats/players") ? players : url.includes("/api/stats/cards") ? cards : {};
        return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
      }),
    );
    const user = userEvent.setup();
    render(<StatsRoute />);

    const table = await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);
    const pupRow = within(table).getByText("Spark Pup").closest("tr")!;
    expect(within(pupRow).getByText(formatNumber(12_345))).toBeInTheDocument();
    expect(table).not.toHaveTextContent("12345");

    await user.click(screen.getByTestId(statsTestid.viewGrid));
    const grid = await screen.findByTestId(statsTestid.cardsGrid);
    expect(grid.querySelector('[data-card-id="core-001"]')).toHaveTextContent(formatNumber(12_345));

    await user.click(screen.getByTestId(statsTestid.tabPlayers));
    const playerTable = await screen.findByTestId(statsTestid.playersTable, undefined, SLOW);
    for (const count of [4_500, 1_234, 5_678]) {
      expect(within(playerTable).getByText(formatNumber(count))).toBeInTheDocument();
      expect(playerTable).not.toHaveTextContent(String(count));
    }
  });
});

describe("stats states 6533", () => {
  it("a failed Cards read's filters, chosen again while another filter's read waits, show the failure at once while their read goes again, then its table", async () => {
    asDev();
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await act(async () => {
      held[0]!.answer({}, 500);
    });
    expect(await screen.findByText("The card statistics didn't load.", undefined, SLOW)).toBeInTheDocument();

    await openAdvanced();
    fireEvent.change(screen.getByTestId(statsTestid.modeSelect), { target: { value: "bo1" } });
    await waitFor(() => expect(held).toHaveLength(2), SLOW);
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    expectSkeleton(screen.getByText("Loading card statistics…"), "table");
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();

    // Back to the failed read's filters before the other filter's read answers: its settled failure is the
    // request asked for again, so it shows at once, with no skeleton (and so no bar), while the read goes again.
    fireEvent.change(screen.getByTestId(statsTestid.modeSelect), { target: { value: "all" } });
    await waitFor(() => expect(held).toHaveLength(3), SLOW);
    expect(held[1]!.signal?.aborted).toBe(true);
    expect(held[2]!.url.search).toBe(held[0]!.url.search);
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    expect(screen.getByText("The card statistics didn't load.")).toBeInTheDocument();
    expect(screen.queryByText("Loading card statistics…")).not.toBeInTheDocument();

    await act(async () => {
      held[2]!.answer(MOCK_KEYWORD_CARDS);
    });
    expect(await screen.findByText("Midrange Menace", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("The card statistics didn't load.")).not.toBeInTheDocument();
  });
});

describe("R7364000 the statistics' empty and failed states", () => {
  it("R7364000 a failed card read says the statistics didn't load and why, with Try again, never the client's own words", async () => {
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await act(async () => {
      held[0]!.answer({}, 404);
    });
    const failed = expectLoadFailed(await screen.findByTestId(statsTestid.cardsFailed, undefined, SLOW), "The card statistics didn't load.");
    expect(failed).toHaveAttribute("role", "status");
    expect(within(failed).getByTestId(loadFailedTestid.detail)).toHaveTextContent(/^Error 404$/);
    expect(within(failed).getByRole("button", { name: "Try again" })).toBeEnabled();
  });

  it("R7364000 a filter that hides every card offers Clear filters, which shows them again", async () => {
    render(<StatsRoute />);
    await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW);

    fireEvent.change(screen.getByTestId(statsTestid.searchInput), { target: { value: "zzz" } });
    expectEmptyState(await screen.findByText("No cards match the selected filters.", undefined, SLOW));
    fireEvent.click(screen.getByTestId(statsTestid.clearFilters));
    expect(screen.getByTestId(statsTestid.searchInput)).toHaveValue("");
    expect(await screen.findByTestId(statsTestid.cardsTable, undefined, SLOW)).toBeInTheDocument();
  });

  it("R7364000 a player search that finds no one offers Clear search; with no search, nobody has games yet", async () => {
    const held = holdFetch((url) => url.pathname === "/api/stats/players");
    render(<StatsRoute />);
    fireEvent.click(await screen.findByTestId(statsTestid.tabPlayers, undefined, SLOW));

    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await act(async () => {
      held[0]!.answer({ ...MOCK_PLAYERS, players: [] });
    });
    expectEmptyState(await screen.findByText("No player has games yet.", undefined, SLOW));
    expect(screen.queryByTestId(statsTestid.clearPlayerSearch)).toBeNull();

    const search = screen.getByPlaceholderText("Search player by username…");
    fireEvent.change(search, { target: { value: "zz" } });
    await waitFor(() => expect(held).toHaveLength(2), SLOW);
    await act(async () => {
      held[1]!.answer({ ...MOCK_PLAYERS, players: [] });
    });
    expectEmptyState(await screen.findByText("No player matches that username.", undefined, SLOW));
    fireEvent.click(screen.getByTestId(statsTestid.clearPlayerSearch));
    expect(search).toHaveValue("");
  });

  it("R7364000 with no filter set, an empty patch says it has no games yet and offers no Clear filters", async () => {
    const held = holdFetch((url) => url.pathname === "/api/stats/cards");
    render(<StatsRoute />);

    await waitFor(() => expect(held).toHaveLength(1), SLOW);
    await act(async () => {
      held[0]!.answer({ ...MOCK_CARD_STATS_PROVISIONAL, cards: [] });
    });
    expectEmptyState(await screen.findByText("No card has games on this patch yet.", undefined, SLOW));
    expect(screen.queryByTestId(statsTestid.clearFilters)).toBeNull();
  });
});

describe("R711000 grouped amounts", () => {
  afterEach(resetLocaleForTests);

  it("R711000 the players pager page reads grouped", async () => {
    expect(playersPageLabel(3)).toBe("Page 3");
    await setLocale("zh-CN");
    expect(playersPageLabel(1024)).toBe(`第${formatNumber(1024)}页`);
    expect(playersPageLabel(1024)).not.toContain("1024");
  });
});
