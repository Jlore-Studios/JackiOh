// The switch between games on `/stats` and the Almanac, through the whole app (R10561000 to R10561002).

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { bgContent } from "../battlegrounds/content.ts";
import { tribeWord } from "../battlegrounds/face.ts";
import { bgTestid } from "../battlegrounds/testids.ts";
import { INSPECT_CLOSE, INSPECT_DETAIL, closeInspect } from "../cards/index.ts";
import { dungeonStatsTestid } from "../dungeon/stats/testids.ts";
import { currentCatalog } from "../game/currentCatalog.ts";
import { DB_RESULT_COUNT } from "../game/deckbuilder/testids.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { noteJlardsOpen } from "../net/jlardsOpen.ts";
import { clearReadCache } from "../net/readCache.ts";
import { screenful } from "../test/poolLayout.ts";
import { at, meBody, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { gameTabsTestid } from "./GameTabs.tsx";
import { almanacTestid } from "./almanac.tsx";

// No picture is checked here, and a grid of every card takes seconds to draw.
vi.mock("../cards/art/CardArt.tsx", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../cards/art/CardArt.tsx")>()),
  CardArt: () => null,
}));
vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => {
  const { mockedPoolWindow } = await import("../test/poolLayout.ts");
  return mockedPoolWindow(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>());
});

const { App } = await import("../main.tsx");

const SLOW = { timeout: 10_000 };
const TEST = { timeout: 30_000 };

beforeAll(() => Promise.all([import("../battlegrounds/Statistics.tsx"), import("../battlegrounds/AlmanacCards.tsx"), import("../dungeon/DungeonStatsPage.tsx")]));

type Modes = { battlegrounds: boolean; jlards: boolean };

const openOr404 = (open: boolean): Reply => (open ? { status: 200, body: { open } } : refusal(404, "not_found", "No such route."));

/** `fails` answers every question about a mode with a 500, until it is emptied. */
function serve({ battlegrounds, jlards }: Modes, fails: Set<string> = new Set()): StubServer {
  return stubServer(({ path }) => {
    if (fails.has(path)) return { status: 500, body: { error: { code: "internal", message: "Try again later." } } };
    if (path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: battlegrounds, jlardsOpen: jlards }) };
    if (path === "/api/battlegrounds/constants") return openOr404(battlegrounds);
    if (path === "/api/jlards/constants") return openOr404(jlards);
    if (path === "/api/battlegrounds/stats") return { status: 200, body: { patch: "v0.10.1", patches: ["v0.10.1"], minGames: 20, rows: [] } };
    return undefined;
  });
}

const OPEN: Modes = { battlegrounds: true, jlards: true };
const CLOSED: Modes = { battlegrounds: false, jlards: false };

const found = (testId: string): Promise<HTMLElement> => screen.findByTestId(testId, undefined, SLOW);
const address = (): string => window.location.pathname + window.location.search;
const tabs = (): (string | null)[] => within(screen.getByTestId(gameTabsTestid.root)).getAllByRole("button").map((tab) => tab.textContent);
const press = (game: Parameters<typeof gameTabsTestid.game>[0]): void => {
  fireEvent.click(screen.getByTestId(gameTabsTestid.game(game)));
};

function reset(): void {
  window.localStorage.clear();
  window.sessionStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  noteBattlegroundsOpen(null);
  noteJlardsOpen(null);
}

beforeEach(() => {
  screenful();
  reset();
});
afterEach(() => {
  closeInspect();
  cleanup();
  vi.unstubAllGlobals();
  reset();
  at("/");
});

describe("R10561000 every game's statistics are on /stats", TEST, () => {
  // First in the file: only while the page's code is still loading are the tabs drawn with the page.
  it("R10561000 a press the moment the page first opens isn't undone by the card game's address", async () => {
    serve(OPEN);
    signIn();
    noteBattlegroundsOpen(true);
    at("/stats");
    // As soon as the tab is on the page, before React runs what it left for later.
    const quick = new MutationObserver(() => {
      const tab = screen.queryByTestId(gameTabsTestid.game("battlegrounds"));
      if (tab === null) return;
      quick.disconnect();
      tab.click();
    });
    quick.observe(document.body, { childList: true, subtree: true });
    render(<App />);
    await found(bgTestid.statsTab("heroes"));
    expect(address()).toBe("/stats?game=battlegrounds");
  });

  it.each([true, false])("R10561000 each game has a tab, its own page and its address, signed in: %s", async (signedIn) => {
    serve(OPEN);
    if (signedIn) signIn();
    at("/stats");
    render(<App />);
    await found(gameTabsTestid.game("battlegrounds"));
    expect(tabs()).toEqual(["Card game", "Battlegrounds", "Dungeon run"]);
    expect(screen.getByTestId(gameTabsTestid.game("cards"))).toHaveAttribute("aria-pressed", "true");

    press("battlegrounds");
    await found(bgTestid.statsTab("heroes"));
    expect(address()).toBe("/stats?game=battlegrounds");
    expect(screen.queryByTestId(bgTestid.statsTab("yours")) !== null).toBe(signedIn);
    press("dungeon");
    await found(dungeonStatsTestid.root);
    expect(address()).toBe("/stats?game=dungeon");
    press("cards");
    await waitFor(() => {
      expect(screen.queryByTestId(dungeonStatsTestid.root)).toBeNull();
    });
    expect(address()).toBe("/stats");
    expect(document.title).toBe("Statistics · JackiOh");
  });

  it("R10561000 a press in the moment a game's statistics open isn't undone by the address they write", async () => {
    serve(OPEN);
    at("/stats");
    render(<App />);
    await found(gameTabsTestid.game("battlegrounds"));
    // As soon as it is on the page, before React runs what it left for later.
    const quick = new MutationObserver(() => {
      if (screen.queryByTestId(bgTestid.stats) === null) return;
      quick.disconnect();
      press("dungeon");
    });
    quick.observe(document.body, { childList: true, subtree: true });
    screen.getByTestId(gameTabsTestid.game("battlegrounds")).click();
    await found(dungeonStatsTestid.root);
    expect(address()).toBe("/stats?game=dungeon");
  });

  it("R10561000 the old addresses open the same view, with what they named", async () => {
    serve(OPEN);
    at("/battlegrounds/stats?tab=units&tier=2&sort=games&dir=desc");
    render(<App />);
    expect(await found(bgTestid.statsTab("units"))).toHaveAttribute("aria-selected", "true");
    expect(address()).toBe("/stats?game=battlegrounds&tab=units&tier=2&sort=games&dir=desc");
    cleanup();

    at("/dungeon/stats");
    render(<App />);
    await found(dungeonStatsTestid.root);
    expect(address()).toBe("/stats?game=dungeon");
  });

  it.each([true, false])("R10561000 a closed Battlegrounds has no tab, and its address shows the card game's, signed in: %s", async (signedIn) => {
    serve(CLOSED);
    if (signedIn) signIn();
    at("/stats?game=battlegrounds");
    render(<App />);
    expect(await found(gameTabsTestid.game("cards"))).toHaveAttribute("aria-pressed", "true");
    expect(tabs()).toEqual(["Card game", "Dungeon run"]);
    expect(screen.queryByTestId(bgTestid.statsTab("heroes"))).toBeNull();
  });
});

describe("R10561001 the Almanac has a tab for each game", TEST, () => {
  const count = (): string | null => screen.getByTestId(DB_RESULT_COUNT).getAttribute("data-count");
  const JLARDS = Object.values(currentCatalog().cards).filter((def) => def.set === "Jlore Jlards");

  it.each([true, false])("R10561001 each game with cards of its own has one, kept in the address, signed in: %s", async (signedIn) => {
    serve(OPEN);
    if (signedIn) signIn();
    at("/almanac");
    render(<App />);
    await found(gameTabsTestid.game("battlegrounds"));
    await found(gameTabsTestid.game("jlards"));
    expect(tabs()).toEqual(["Card game", "Battlegrounds", "Jlore Jlards", "Infinite Assault"]);
    press("jlards");
    expect(address()).toBe("/almanac?game=jlards");
    expect(count()).toBe(String(JLARDS.length));
    press("battlegrounds");
    await found(bgTestid.almanac);
    expect(address()).toBe("/almanac?game=battlegrounds");
    press("cards");
    expect(address()).toBe("/almanac");
  });

  it("R10561001 a closed mode has no tab, and an address that names it shows the card game", async () => {
    serve(CLOSED);
    for (const game of ["battlegrounds", "jlards"]) {
      noteBattlegroundsOpen(null);
      noteJlardsOpen(null);
      at(`/almanac?game=${game}`);
      render(<App />);
      await found(DB_RESULT_COUNT);
      expect(tabs(), game).toEqual(["Card game", "Infinite Assault"]);
      expect(screen.getByTestId(gameTabsTestid.game("cards")), game).toHaveAttribute("aria-pressed", "true");
      expect(count(), game).not.toBe(String(JLARDS.length));
      cleanup();
    }
  });

  it("R10561001 a question that fails says so on the tab that waits on it, and Try again asks once more", async () => {
    const fails = new Set(["/api/battlegrounds/constants"]);
    serve(OPEN, fails);
    at("/almanac?game=battlegrounds");
    render(<App />);
    await found(almanacTestid.failed);
    fails.clear();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await found(bgTestid.almanac);
  });

  it("R10561001 a card's link opens its detail over its own game's tab", async () => {
    serve(OPEN);
    const card = JLARDS[0]?.id ?? "";
    at(`/almanac?card=${card}`);
    render(<App />);
    expect(await found(INSPECT_DETAIL)).toHaveAttribute("data-card", card);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    await waitFor(() => {
      expect(address()).toBe("/almanac?game=jlards");
    });
  });
});

describe("R10561002 the Almanac's Battlegrounds tab", TEST, () => {
  const { units, spells, backrow, heroes, augments } = bgContent();

  const openAt = async (query = ""): Promise<void> => {
    serve(OPEN);
    at(`/almanac?game=battlegrounds${query}`);
    render(<App />);
    await found(bgTestid.almanac);
  };
  const shown = (): string[] => screen.queryAllByTestId(/^bg-almanac-(?!kind-|search$|empty$)/u).map((entry) => (entry.dataset["testid"] ?? "").replace("bg-almanac-", ""));

  it.each([
    ["units", units],
    ["spells", spells],
    ["backrow", backrow],
    ["heroes", heroes],
    ["augments", augments],
  ] as const)("R10561002 shows everything the mode has of its %s", async (kind, content) => {
    await openAt(kind === "units" ? "" : `&tab=${kind}`);
    expect(screen.getByTestId(bgTestid.almanacKind(kind))).toHaveAttribute("aria-pressed", "true");
    expect(shown().sort()).toEqual(Object.keys(content).sort());
  });

  it("R10561002 a card says its tier, stats, tribe and words, a hero its Armor and power, and an augment its tier and words", async () => {
    await openAt();
    const unit = Object.values(units).find((each) => each.token !== true && (each.tribes?.length ?? 0) > 0);
    if (unit === undefined) throw new Error("no Unit has a tribe");
    const label = screen.getByTestId(bgTestid.almanacEntry(unit.id)).getAttribute("aria-label") ?? "";
    for (const part of [unit.name, String(unit.attack), String(unit.health), ...(unit.tribes ?? []).map(tribeWord)]) expect(label).toContain(part);

    fireEvent.click(screen.getByTestId(bgTestid.almanacKind("heroes")));
    expect(address()).toBe("/almanac?game=battlegrounds&tab=heroes");
    for (const hero of Object.values(heroes)) {
      const entry = screen.getByTestId(bgTestid.almanacEntry(hero.id));
      for (const part of [hero.name, `${String(hero.armor)} Armor`, hero.power.name, hero.power.text]) expect(entry, hero.id).toHaveTextContent(part);
    }
    fireEvent.click(screen.getByTestId(bgTestid.almanacKind("augments")));
    for (const augment of Object.values(augments)) expect(screen.getByTestId(bgTestid.almanacEntry(augment.id)), augment.id).toHaveTextContent(augment.name);
  });

  it("R10561002 goes by tier, then by name, a Token last", async () => {
    await openAt();
    const order = shown().map((id) => units[id]);
    const place = order.map((unit) => (unit?.token === true ? 100 : 0) + (unit?.tier ?? 0));
    expect(place).toEqual(place.toSorted((a, b) => a - b));
  });

  it("R10561002 the search and the tier menu narrow it, and Clear filters brings everything back", async () => {
    await openAt();
    const unit = Object.values(units).find((each) => each.tier === 3 && each.token !== true);
    if (unit === undefined) throw new Error("no Unit is Tier 3");
    fireEvent.change(screen.getByTestId(bgTestid.statsTier), { target: { value: "3" } });
    expect(shown().sort()).toEqual(Object.values(units).filter((each) => each.tier === 3).map((each) => each.id).sort());
    fireEvent.change(screen.getByTestId(bgTestid.almanacSearch), { target: { value: unit.name.toUpperCase() } });
    expect(shown()).toContain(unit.id);
    fireEvent.change(screen.getByTestId(bgTestid.almanacSearch), { target: { value: "no such card" } });
    expect(screen.getByTestId(bgTestid.almanacEmpty)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(shown()).toHaveLength(Object.keys(units).length);
  });
});
