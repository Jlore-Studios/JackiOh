// Battlegrounds' statistics (#9263), opened at their old address, which `/stats` answers (R10561000), with a stubbed server: the tabs, sorting, filters, a patch's switch, few games and none,
// signed out, and the Yours tab.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { formatNumber, resetLocaleForTests } from "../i18n/i18n.ts";
import type { BgHistoryGame, BgMyStatsView, BgStatsRow, BgStatsView } from "../net/battlegrounds.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { expectEmptyState } from "../test/empty.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { BEST_HEROES_SHOWN } from "./config.ts";
import { bgContent } from "./content.ts";
import { bgTestid } from "./testids.ts";

const { App } = await import("../main.tsx");
await import("./Statistics.tsx");

const HERE = dirname(fileURLToPath(import.meta.url));
const STATS = "/api/battlegrounds/stats";
const MINE = "/api/battlegrounds/me/stats";
const SLOW = { timeout: 5000 };
const MIN = 20;

const { heroes, units, augments } = bgContent();
const [HERO = "", OTHER = "", RARE = ""] = Object.keys(heroes);
const UNIT = Object.keys(units).find((id) => units[id]?.tier === 1 && (units[id].tribes?.length ?? 0) > 0) ?? "";
const HIGH = Object.keys(units).find((id) => units[id]?.tier === 6) ?? "";
const AUGMENT = Object.keys(augments)[0] ?? "";

const row = (kind: BgStatsRow["kind"], id: string, over: Partial<BgStatsRow> = {}): BgStatsRow => ({
  kind,
  id,
  games: 1_234,
  averagePlace: 4.256,
  top4Rate: 0.545,
  firstRate: 0.121,
  offers: 200,
  picks: 100,
  pickRate: 0.256,
  ...over,
});

const ROWS: BgStatsRow[] = [
  row("hero", HERO),
  row("hero", OTHER, { averagePlace: 3.5, games: 90, pickRate: null, offers: 0 }),
  row("hero", RARE, { games: 7, averagePlace: null, top4Rate: null, firstRate: null, pickRate: null }),
  row("unit", UNIT),
  row("unit", HIGH),
  row("augment", AUGMENT),
  row("tribe", "Beast", { offers: 0, picks: 0, pickRate: null }),
];

const view = (over: Partial<BgStatsView> = {}): BgStatsView => ({ patch: "v0.10.1", patches: ["v0.10.1", "v0.10.0"], minGames: MIN, rows: ROWS, ...over });

const FOUGHT = { radiant: false, attack: 5, health: 1, keywords: [] };

const game = (n: number, over: Partial<BgHistoryGame> = {}): BgHistoryGame => ({
  gameId: `g-${String(n)}`,
  endedAt: Date.UTC(2026, 11, 1, 12, n),
  patch: "v0.10.1",
  place: 3,
  hero: HERO,
  finish: { units: [{ id: UNIT, ...FOUGHT }], backrow: [], augments: [AUGMENT] },
  ratingBefore: 1_000,
  ratingAfter: 1_012,
  ...over,
});

const FIGURES = { games: 21, averagePlace: 3.75, top4Rate: 0.62, firstRate: 0.14 };

const mine = (over: Partial<BgMyStatsView> = {}): BgMyStatsView => ({
  total: FIGURES,
  heroes: Object.keys(heroes).slice(0, BEST_HEROES_SHOWN + 1).map((hero) => ({ hero, ...FIGURES, games: 2 })),
  history: [game(1), game(2, { ratingAfter: 990, place: 7 })],
  nextAfter: null,
  ...over,
});

const NONE = mine({ total: { games: 0, averagePlace: null, top4Rate: null, firstRate: null }, heroes: [], history: [] });

function serve(answer: (call: Call) => Reply | undefined): StubServer {
  return stubServer((call) => {
    const special = answer(call);
    if (special !== undefined) return special;
    if (call.path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true }) };
    if (call.path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
    if (call.path === STATS) return { status: 200, body: view({ patch: call.query.get("patch") ?? "v0.10.1" }) };
    if (call.path === MINE) return { status: 200, body: mine() };
    return undefined;
  });
}

function open(search = "", { account = true, answer = (): Reply | undefined => undefined }: { account?: boolean; answer?: (call: Call) => Reply | undefined } = {}): StubServer {
  const server = serve(answer);
  if (account) signIn();
  at(paths.battlegroundsStats + search);
  render(<App />);
  return server;
}

const found = (testId: string): Promise<HTMLElement> => screen.findByTestId(testId, undefined, SLOW);
const address = (): string => window.location.pathname + window.location.search;
const names = (): (string | undefined)[] =>
  within(screen.getByTestId(bgTestid.statsTable)).getAllByRole("rowheader").map((head) => head.querySelector("button")?.textContent ?? undefined);
const cells = (id: string): (string | null)[] => within(screen.getByTestId(bgTestid.statsRow(id))).getAllByRole("cell").map((cell) => cell.textContent);
const tab = (name: string): void => {
  fireEvent.click(screen.getByTestId(bgTestid.statsTab(name)));
};

function reset(): void {
  window.localStorage.clear();
  window.sessionStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  noteBattlegroundsOpen(null);
}

beforeEach(reset);
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  reset();
  at("/");
});

describe("the statistics", () => {
  it("shows each hero's average place, rates and games, the best average first", async () => {
    open();
    await found(bgTestid.statsTable);
    expect(within(screen.getByTestId(bgTestid.statsTable)).getAllByRole("columnheader").map((head) => head.querySelector("button")?.firstChild?.textContent)).toEqual([
      "Name",
      "Average place",
      "Top 4 rate",
      "1st place rate",
      "Pick rate",
      "Games",
    ]);
    expect(names()).toEqual([heroes[OTHER]?.name, heroes[HERO]?.name, heroes[RARE]?.name]);
    expect(cells(HERO)).toEqual(["4.26", "55%", "12%", "26%", "1,234"]);
    expect(cells(OTHER)).toEqual(["3.50", "55%", "12%", "—", "90"]);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Statistics");
    expect(document.title).toBe("Statistics · JackiOh");
  });

  it("R9263001 a row with too few games says so and gives its games alone", async () => {
    open("", { answer: ({ path }) => (path === STATS ? { status: 200, body: view({ rows: [row("hero", HERO, { games: MIN - 1 })] }) } : undefined) });
    await found(bgTestid.statsTable);
    expect(cells(HERO)).toEqual(["Not enough games yet", formatNumber(MIN - 1)]);
  });

  it("says where the numbers come from, and when they change", async () => {
    open();
    expect(await found(bgTestid.statsNote)).toHaveTextContent(
      "From players' ranked games on this patch. We update the numbers from time to time, not after every game. Something new shows here once enough games have it.",
    );
  });

  it("sorts by a column's button, best first, then the other way, and says which to a screen reader", async () => {
    open();
    await found(bgTestid.statsTable);
    const button = screen.getByTestId(bgTestid.statsSort("games"));
    expect(button.tagName).toBe("BUTTON");
    expect(screen.getByRole("columnheader", { name: "Average place" })).toHaveAttribute("aria-sort", "ascending");
    fireEvent.click(button);
    expect(screen.getByRole("columnheader", { name: "Games" })).toHaveAttribute("aria-sort", "descending");
    expect(screen.getByRole("columnheader", { name: "Average place" })).not.toHaveAttribute("aria-sort");
    expect(names()).toEqual([heroes[HERO]?.name, heroes[OTHER]?.name, heroes[RARE]?.name]);
    fireEvent.click(button);
    expect(screen.getByRole("columnheader", { name: "Games" })).toHaveAttribute("aria-sort", "ascending");
    expect(names()).toEqual([heroes[RARE]?.name, heroes[OTHER]?.name, heroes[HERO]?.name]);
    expect(address()).toBe("/stats?game=battlegrounds&sort=games&dir=asc");
  });

  it("R9263002 one read answers every tab, filter and sort of a patch, and another patch is one more", async () => {
    const server = open();
    await found(bgTestid.statsTable);
    for (const name of ["units", "backrow", "spells", "augments", "tribes", "heroes"]) tab(name);
    fireEvent.click(screen.getByTestId(bgTestid.statsSort("firstRate")));
    expect(server.to("GET", STATS).map((call) => call.query.toString())).toEqual([""]);
    fireEvent.change(screen.getByTestId(bgTestid.statsPatch), { target: { value: "v0.10.0" } });
    await waitFor(() => expect(server.to("GET", STATS).map((call) => call.query.toString())).toEqual(["", "patch=v0.10.0"]));
    await found(bgTestid.statsTable);
    expect(screen.getByTestId(bgTestid.statsPatch)).toHaveValue("v0.10.0");
    expect(server.to("GET", MINE)).toEqual([]);
  });

  it("filters the Units by tier and tribe, and clears what matches nothing", async () => {
    open("?tab=units");
    await found(bgTestid.statsTable);
    expect(names()).toHaveLength(2);
    fireEvent.change(screen.getByRole("combobox", { name: "Filter by tier" }), { target: { value: "6" } });
    expect(names()).toHaveLength(1);
    expect(screen.queryByTestId(bgTestid.statsRow(UNIT))).toBeNull();
    fireEvent.change(screen.getByRole("combobox", { name: "Filter by tribe" }), { target: { value: units[UNIT]?.tribes?.[0] } });
    if (units[HIGH]?.tribes?.includes(units[UNIT]?.tribes?.[0] ?? "Beast") !== true) {
      expect(screen.getByTestId(bgTestid.statsEmpty)).toHaveTextContent("Nothing matches the filters.");
      fireEvent.click(screen.getByTestId(bgTestid.statsClear));
    }
    expect(names()).toHaveLength(2);
    expect(address()).toBe("/stats?game=battlegrounds&tab=units");
  });

  it("a card and an augment open what they do", async () => {
    open("?tab=augments");
    await found(bgTestid.statsTable);
    fireEvent.click(screen.getByRole("button", { name: augments[AUGMENT]?.name }));
    const { text, scale } = augments[AUGMENT] ?? { text: "no text" };
    // Nobody holds it here, so its number is from the least to the most.
    const n = scale === undefined ? "" : `${String(scale.n[0])}–${String(scale.n.at(-1))}`;
    expect(screen.getByTestId(bgTestid.statsAbout)).toHaveTextContent(text.replaceAll("{n}", n));
    fireEvent.click(within(screen.getByTestId(bgTestid.statsAbout)).getByRole("button"));
    tab("units");
    fireEvent.click(within(screen.getByTestId(bgTestid.statsRow(UNIT))).getByRole("button"));
    expect(await screen.findByRole("dialog", undefined, SLOW)).toBeTruthy();
  });

  it("augment rows and the About dialog wear the augment's icon", async () => {
    open("?tab=augments");
    await found(bgTestid.statsTable);
    const row = screen.getByTestId(bgTestid.statsRow(AUGMENT));
    expect(within(row).getByTestId(bgTestid.augmentIcon(AUGMENT)).getAttribute("aria-label")).toContain(augments[AUGMENT]?.name ?? "");
    fireEvent.click(screen.getByRole("button", { name: augments[AUGMENT]?.name }));
    expect(within(screen.getByTestId(bgTestid.statsAbout)).getByTestId(bgTestid.augmentIcon(AUGMENT))).toBeInTheDocument();
  });

  it("#10879 the About sheet takes the Battlegrounds dialog width, and the page loads its sheet", async () => {
    open();
    await found(bgTestid.statsTable);
    // The picks sheet makes the body a grid, which leaves an icon at its left edge unless a rule centers it.
    const centering = parseSheet(readFileSync(join(HERE, "icons.css"), "utf8"))
      .rules.filter((rule) => rule.media === null && rule.decls.get("justify-self") === "center")
      .flatMap((rule) => rule.selectors);
    for (const [name, title] of [
      ["heroes", heroes[HERO]?.name ?? ""],
      ["augments", augments[AUGMENT]?.name ?? ""],
    ] as const) {
      tab(name);
      fireEvent.click(screen.getByRole("button", { name: title }));
      const about = screen.getByTestId(bgTestid.statsAbout);
      expect(about).toHaveClass("bg-dialog");
      expect(within(about).getByRole("heading", { level: 2 })).toHaveTextContent(title);
      const icon = within(about).getByRole("img");
      expect(centering.some((selector) => icon.matches(selector))).toBe(true);
      fireEvent.click(within(about).getByRole("button", { name: "Close" }));
      expect(screen.queryByTestId(bgTestid.statsAbout)).toBeNull();
    }
    // jsdom stubs CSS imports, so the class alone would pass with its sheet missing: a player who opens `/stats`
    // has loaded no other screen that brings it.
    const page = readFileSync(join(HERE, "Statistics.tsx"), "utf8");
    expect(page).toMatch(/^import "\.\/picks\.css";$/mu);
  });

  it("a hero's About says its Armor", async () => {
    open();
    await found(bgTestid.statsTable);
    fireEvent.click(screen.getByRole("button", { name: heroes[HERO]?.name }));
    expect(screen.getByTestId(bgTestid.statsAbout)).toHaveTextContent(`${formatNumber(heroes[HERO]?.armor ?? -1)} Armor`);
  });

  it("a tribe has no pick rate, and no tab names a gather lane", async () => {
    open("?tab=tribes");
    await found(bgTestid.statsTable);
    expect(screen.queryByTestId(bgTestid.statsSort("pickRate"))).toBeNull();
    expect(cells("Beast")).toHaveLength(4);
    expect(document.body.textContent).not.toMatch(/gather/i);
  });

  it("R9263001 an id this build does not know is a plain row", async () => {
    open("", { answer: ({ path }) => (path === STATS ? { status: 200, body: view({ rows: [row("hero", "bg-hero-tomorrow")] }) } : undefined) });
    const plain = await found(bgTestid.statsRow("bg-hero-tomorrow"));
    expect(within(plain).getByRole("rowheader")).toHaveTextContent("bg-hero-tomorrow");
    expect(within(plain).queryByRole("button")).toBeNull();
  });

  it("no games yet reads so on every tab, with no table", async () => {
    open("", { answer: ({ path }) => (path === STATS ? { status: 200, body: view({ rows: [], patches: ["v0.10.1"] }) } : undefined) });
    await found(bgTestid.statsEmpty);
    for (const name of ["units", "backrow", "spells", "augments", "tribes"]) {
      tab(name);
      expect(screen.getByTestId(bgTestid.statsEmpty)).toHaveTextContent("Nothing here has enough games on this patch yet.");
      expect(screen.queryByTestId(bgTestid.statsTable)).toBeNull();
    }
  });

  it("an old link's patch opens the newest", async () => {
    const server = open("?patch=v0.1.0", { answer: ({ path, query }) => (path === STATS && query.get("patch") === "v0.1.0" ? refusal(400, "bad_request", "no such patch") : undefined) });
    await found(bgTestid.statsTable);
    expect(address()).toBe("/stats?game=battlegrounds");
    expect(server.to("GET", STATS)).toHaveLength(2);
  });

  it("a read that fails says so and tries again", async () => {
    let down = true;
    open("", { answer: ({ path }) => (down && path === STATS ? { status: 503 } : undefined) });
    await found(bgTestid.statsFailed);
    down = false;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await found(bgTestid.statsTable);
  });

  it("signed out, every tab is open but the player's own", async () => {
    const server = open("?tab=yours", { account: false });
    await found(bgTestid.statsTable);
    expect(screen.queryByTestId(bgTestid.statsTab("yours"))).toBeNull();
    expect(screen.getByTestId(bgTestid.statsTab("heroes"))).toHaveAttribute("aria-selected", "true");
    expect(server.to("GET", MINE)).toEqual([]);
  });
});

describe("the Yours tab", () => {
  it("shows the player's figures, best heroes and last games, and reads no patch's totals", async () => {
    const server = open("?tab=yours");
    expect([...(await found(bgTestid.yoursTotal)).children].map((each) => each.textContent)).toEqual(["Average place3.75", "Top 4 rate62%", "1st place rate14%", "Games21"]);
    const best = within(screen.getByTestId(bgTestid.yoursHeroes)).getAllByRole("listitem");
    expect(best).toHaveLength(BEST_HEROES_SHOWN);
    expect(best[0]).toHaveTextContent(`${heroes[HERO]?.name ?? "?"}Average place 3.75 · 2 games`);
    const first = screen.getByTestId(bgTestid.yoursGame("g-1"));
    expect(first).toHaveTextContent("Place 3");
    expect(first).toHaveTextContent("Rating 1,012 +12");
    expect(first).toHaveTextContent(augments[AUGMENT]?.name ?? "no name");
    expect(within(first).getByTestId(bgTestid.augmentIcon(AUGMENT)).getAttribute("aria-label")).toContain(augments[AUGMENT]?.name ?? "");
    expect(within(within(first).getByRole("list", { name: "Your Units" })).getAllByRole("img")).toHaveLength(1);
    expect(screen.getByTestId(bgTestid.yoursGame("g-2"))).toHaveTextContent("Rating 990 −10");
    expect(screen.queryByTestId(bgTestid.yoursMore)).toBeNull();
    expect(server.to("GET", STATS)).toEqual([]);
  });

  it("older games are added under the last, and the keyboard goes to the first of them", async () => {
    let down = true;
    const server = open("?tab=yours", {
      answer: ({ path, query }) => {
        if (path !== MINE) return undefined;
        if (!query.has("after")) return { status: 200, body: mine({ nextAfter: "c-1" }) };
        return down ? { status: 503 } : { status: 200, body: mine({ history: [game(3)] }) };
      },
    });
    fireEvent.click(await found(bgTestid.yoursMore));
    await screen.findByText("Your older games didn't load.", undefined, SLOW);
    down = false;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    const added = await found(bgTestid.yoursGame("g-3"));
    await waitFor(() => expect(document.activeElement).toBe(added));
    expect(screen.getByTestId(bgTestid.yoursGames).children).toHaveLength(3);
    expect(screen.queryByTestId(bgTestid.yoursMore)).toBeNull();
    expect(server.to("GET", MINE).map((call) => call.query.get("after"))).toEqual([null, "c-1", "c-1"]);
  });

  it("a game of a hero, cards and augments this build does not know, or of none, is still drawn", async () => {
    const finish = { units: [{ id: "bg-unit-tomorrow", ...FOUGHT }], backrow: [], augments: ["bg-augment-tomorrow"] };
    const history = [game(1, { hero: "bg-hero-tomorrow", finish }), game(2, { hero: null, ratingBefore: null, ratingAfter: null, finish: { units: [], backrow: [], augments: [] } })];
    open("?tab=yours", { answer: ({ path }) => (path === MINE ? { status: 200, body: mine({ history }) } : undefined) });
    expect(await found(bgTestid.yoursGame("g-1"))).toHaveTextContent("bg-hero-tomorrow");
    const second = screen.getByTestId(bgTestid.yoursGame("g-2"));
    expect(second).toHaveTextContent("No hero");
    expect(second).toHaveTextContent("No warband");
    expect(second).not.toHaveTextContent("Rating");
  });

  it("R2108000 a last game with no warband draws the shared empty state", async () => {
    const history = [game(1), game(2, { finish: { units: [], backrow: [], augments: [] } })];
    open("?tab=yours", { answer: ({ path }) => (path === MINE ? { status: 200, body: mine({ history }) } : undefined) });
    const words = await found(bgTestid.yoursGameNone("g-2"));
    expect(words.textContent).toBe("No warband");
    expect(expectEmptyState(words).querySelector("a, button")).toBeNull();
    expect(screen.queryByTestId(bgTestid.yoursGameNone("g-1"))).toBeNull();
  });

  it("no games yet reads so, with the way to a match", async () => {
    open("?tab=yours", { answer: ({ path }) => (path === MINE ? { status: 200, body: NONE } : undefined) });
    expect(await found(bgTestid.statsEmpty)).toHaveTextContent("You haven't finished a ranked game yet.");
    expect(screen.getByRole("link", { name: "Find a match" })).toHaveAttribute("href", paths.battlegrounds);
  });
});
