// `/almanac` (R630): the public Card Almanac, reached signed out, lazy, with its tab title and
// canonical link, linked from the footer, served by public/_redirects (net/deploy-routes.test.ts reads
// `paths`) and in the sitemap: every card through the deck builder's browse pane, read-only, asking
// no server anything but the R654 public aggregates. Filter and sort semantics are filters.test.ts's.
// The tests through `App` are almanac.virtual.test.tsx's. The layout is pretend (test/poolLayout.ts), so a test
// draws a screenful, as a browser does, not all ~1,500 cards (#8960): one that reads a whole list narrows it
// first and then calls `wholeGrid()`, and those that read every card share one drawn grid. Each card's art is
// stubbed (#6162): no test here reads it, and painting ~1,000 ran R660 past its timeout.

import type { CardDef, Tag } from "@jackioh/shared";
import { SHIPPED_SETS, fillParams, setShips } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { GLITCH_DEF_ID } from "@jackioh/engine/config";

import { PUBLIC_PAGES, sitemapXml } from "../../static-pages.ts";
import { CARD_CLASSES, classOf } from "../cards/cardClass.ts";
import { CHINESE } from "../cards/chinese.ts";
import { resetCosmeticsForTests, writeCardPick } from "../cards/cosmetics.ts";
import { INSPECT_CLOSE, INSPECT_DETAIL, closeInspect } from "../cards/index.ts";
import { flavourNow, loadFlavour } from "../cards/flavour.ts";
import { INSPECT_FLAVOUR, INSPECT_STATS } from "../cards/inspect/testids.ts";
import { ALMANAC_CHIP_TAGS, DEFAULT_FILTER, DEFAULT_SORT, almanacPool, costBucket } from "../game/deckbuilder/filters.ts";
import { ASSAULT_SET, almanacCardPath, hasCardPage, referencesOf } from "../game/deckbuilder/shelf.ts";
import { poolCardLabel } from "../game/deckbuilder/PoolGrid.tsx";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { unrated } from "../test/catalog.ts";
import {
  CARD_POOL,
  DB_DETAIL_ADD,
  DB_EMPTY,
  DB_FILTER_CLEAR,
  DB_FILTER_OWNED,
  DB_FILTERS,
  DB_RESULT_COUNT,
  DB_SEARCH,
  DB_SORT,
  DB_SORT_DIR,
  DB_WINRATE_NOTICE,
  DB_WINRATE_RETRY,
  filterClassId,
  filterCostId,
  filterRarityId,
  filterSetId,
  filterTagId,
  filterTypeId,
  poolCardId,
  poolRateId,
} from "../game/deckbuilder/testids.ts";
import { navigate, SITE_ORIGIN, paths } from "../net/navigate.ts";
import { NEW_RIBBON_SET } from "../patches/ribbon.ts";
import { collectionOwning } from "../collection/fixtures.ts";
import { pressBack } from "../test/history.ts";
import { screenful, wholeGrid } from "../test/poolLayout.ts";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { gameTabsTestid } from "./GameTabs.tsx";
import AlmanacRoute, { almanacMeta, almanacTestid } from "./almanac.tsx";
import { currentCatalog } from "../game/currentCatalog.ts";
import { useAlmanacOwnCopies } from "./almanacOwnership.ts";
import { shownIds as mountedIds } from "../test/ui.ts";

vi.mock("../cards/art/CardArt.tsx", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../cards/art/CardArt.tsx")>()),
  CardArt: () => null,
}));

vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => {
  const { mockedPoolWindow } = await import("../test/poolLayout.ts");
  return mockedPoolWindow(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>());
});

const { canonicalUrlFor, documentTitleFor } = await import("../main.tsx");
await loadFlavour();

/** A lazily-imported route chunk, and a pool of every card, can outrun the 1 s default. */
const SLOW = { timeout: 10_000 } as const;

/** R674, R1420, R10561001: every card the almanac opens with: the catalog's from the sets that ship, Glitch excepted. */
const CARDS: readonly CardDef[] = Object.values(currentCatalog().cards).filter(
  (def) => def.id !== GLITCH_DEF_ID && setShips(def.set),
);
/** R10561001: the Infinite Assault's cards, on a tab of their own. */
const ASSAULT: readonly CardDef[] = Object.values(currentCatalog().cards).filter((def) => def.set === ASSAULT_SET);
const TOKENS: readonly CardDef[] = CARDS.filter((def) => def.token);

function cardOf(id: string): CardDef {
  const def = currentCatalog().cards[id];
  if (def === undefined) throw new Error(`the catalog has no ${id}`);
  return def;
}

/** The list the filters kept, failing where the grid mounted only part of it, so no check passes on a screenful. */
function shownIds(): string[] {
  const ids = mountedIds();
  const kept = screen.getByTestId(DB_RESULT_COUNT).getAttribute("data-count");
  expect(String(ids.length), "only part of the list is mounted: call wholeGrid()").toBe(kept);
  return ids;
}

/** The one canonical link's address. */
const canonical = (): string | null => document.head.querySelector('link[rel="canonical"]')?.getAttribute("href") ?? null;

function search(text: string): void {
  fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: text } });
}

/** The card's cell, searched for by its name: the first screenful holds only the cheapest cards. */
function findCell(id: string): HTMLElement {
  search(cardOf(id).name);
  return screen.getByTestId(poolCardId(id));
}

/** The Core Commons, few enough to fit a screenful, hold the cards several tests read at once. */
function keepCoreCommons(): void {
  fireEvent.click(screen.getByTestId(filterSetId("Core")));
  fireEvent.click(screen.getByTestId(filterRarityId("Common")));
}

function setUpPage(): void {
  window.localStorage.clear();
  at("/");
  // An account read that never answers: a screen that asked the server would sit on it.
  vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
}

function tearDownPage(): void {
  closeInspect();
  cleanup();
  vi.unstubAllGlobals();
  resetLocaleForTests();
  document.head.querySelector('link[rel="canonical"]')?.remove();
}

/** Every test but the shared grid's starts on a fresh page, a screenful of it. */
function onAFreshPage(): void {
  beforeEach(() => {
    screenful();
    setUpPage();
  });
  afterEach(tearDownPage);
}

/** A whole grid takes seconds to draw under jsdom. */
const SLOW_GRID = { timeout: 30_000 } as const;

/** R1956000's cards: the viewer holds picks for both, and the collection only the first. */
const OWNED = "core-002";
const UNOWNED = "core-004";

function writePicks(): void {
  resetCosmeticsForTests();
  for (const id of [OWNED, UNOWNED]) {
    writeCardPick(id, "border", "border-bone");
    writeCardPick(id, "finish", "finish-linen");
  }
}

describe("R630 the /almanac route", SLOW_GRID, () => {
  onAFreshPage();

  it("R630 has a tab title, a canonical link, a heading and Back", () => {
    expect(paths.almanac).toBe("/almanac");
    expect(documentTitleFor(paths.almanac)).toBe("Almanac · JackiOh");
    expect(canonicalUrlFor(paths.almanac)).toBe(`${SITE_ORIGIN}/almanac`);
    render(<AlmanacRoute />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Almanac");
    // R7363000: the shell draws the page's one `main`; the screen's own body is a region the title names.
    expect(screen.getByRole("region", { name: "Almanac" })).toBeInTheDocument();
    expect(screen.queryByRole("main")).toBeNull();
    expect(screen.getByTestId("nav-back")).toBeInTheDocument();
  });

  it("R630 is in the sitemap", () => {
    const sitemap = sitemapXml(PUBLIC_PAGES);
    expect(sitemap).toContain(`<loc>${SITE_ORIGIN}/almanac</loc>`);
  });
});

// These change nothing on the page, so they read one grid of every card, drawn by the first that asks.
describe("R630 the almanac's whole grid", SLOW_GRID, () => {
  let drawn = false;
  const drawOnce = (): void => {
    if (drawn) return;
    wholeGrid();
    render(<AlmanacRoute />);
    drawn = true;
  };

  beforeAll(() => {
    setUpPage();
    // Stored before the draw, so the signed-out defaults below say something (R1956000).
    writePicks();
  });

  afterAll(() => {
    tearDownPage();
    resetCosmeticsForTests();
  });

  it("R630 shows every catalog card, tokens included, cost ascending with no filter", () => {
    drawOnce();
    const ids = shownIds();
    expect(ids).toEqual([...almanacPool(currentCatalog(), DEFAULT_FILTER, DEFAULT_SORT)]);
    expect([...ids].sort()).toEqual(CARDS.map((def) => def.id).sort());
    expect(TOKENS.length).toBeGreaterThan(0);
    for (const token of TOKENS) expect(ids, token.id).toContain(token.id);
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(CARDS.length));
    expect(screen.queryByTestId(DB_EMPTY)).toBeNull();
  });

  it("R674 never shows Glitch, though the catalog holds it", () => {
    expect(currentCatalog().cards[GLITCH_DEF_ID]).toBeDefined();
    drawOnce();
    expect(shownIds()).not.toContain(GLITCH_DEF_ID);
    expect(almanacPool(currentCatalog(), DEFAULT_FILTER, DEFAULT_SORT)).not.toContain(GLITCH_DEF_ID);
  });

  it("R630 is read-only: no owned control, no +, no drag, no deck or ownership marks", () => {
    drawOnce();
    expect(screen.queryByTestId(DB_FILTER_OWNED)).toBeNull();
    expect(screen.queryByText("Owned only")).toBeNull();
    const pool = screen.getByTestId(CARD_POOL);
    expect(pool.querySelector(".db-add, [data-testid^='db-add-']")).toBeNull();
    const cards = [...pool.querySelectorAll<HTMLElement>(".db-card")];
    expect(cards).toHaveLength(CARDS.length);
    for (const card of cards) {
      const id = card.dataset.card ?? "";
      expect(card.getAttribute("draggable"), id).toBeNull();
      for (const attribute of ["data-legal", "data-in-deck", "data-unavailable", "data-held-by", "data-refused", "data-owned", "aria-disabled"]) {
        expect(card.hasAttribute(attribute), `${id} ${attribute}`).toBe(false);
      }
      const label = card.getAttribute("aria-label") ?? "";
      expect(label, id).toBe(poolCardLabel(cardOf(id), null, null, cardOf(id).set === NEW_RIBBON_SET));
      expect(label, id).toMatch(/\. Show details$/u);
      expect(label, id).not.toMatch(/deck|collection|unavailable/iu);
    }
  });

  it("R1177001 the grid names a token that prints a rarity by both, Token and the printed rarity, and every token as Token", () => {
    drawOnce();
    // One walk of the grid, not one per token: a query per token walks every cell again, and the pool holds
    // every catalog token (214 since the Felinors vs Humans set shipped), which outran the test's timeout.
    const cells = new Map(Array.from(document.querySelectorAll("[data-testid]"), (cell) => [cell.getAttribute("data-testid"), cell]));
    for (const token of TOKENS) {
      const cell = cells.get(poolCardId(token.id));
      if (cell === undefined) throw new Error(`${token.id}: no cell in the grid`);
      const label = cell.getAttribute("aria-label") ?? "";
      const rarity = token.printedRarity === undefined ? "Token" : `Token, printed ${token.printedRarity}`;
      expect(label, token.id).toContain(`, ${rarity}`);
      if (token.printedRarity === undefined) expect(label, token.id).not.toContain("printed");
    }
    const top = cardOf("classicplus-019-1");
    expect(poolCardLabel(top)).toBe(`${top.name}, Unit, (2) Cost, Token, printed Legendary. Show details`);
    expect(poolCardLabel(cardOf("core-t-rush"))).toBe("Rush Token, Unit, (1) Cost, Token, printed Common. Show details");
    // A token that printed none (R9997000 leaves no shipped one) is named Token alone.
    expect(poolCardLabel(unrated("core-t-rush"))).toBe("Rush Token, Unit, (1) Cost, Token. Show details");
  });

  it("R1956000 signed out, the Almanac reads nothing and draws every card with the defaults", () => {
    drawOnce();
    expect(vi.mocked(fetch)).not.toHaveBeenCalled();
    const pool = screen.getByTestId(CARD_POOL);
    expect(pool.querySelectorAll(".cf").length).toBe(CARDS.length);
    expect(pool.querySelectorAll(".cf[data-frame], .cf[data-finish], .cf[data-cosmetic-foil]")).toHaveLength(0);
  });
});

describe("R630 the almanac's browse pane", SLOW_GRID, () => {
  onAFreshPage();

  it("R3223000 R7363000 the screen has one visible h1, the PageTitle, which names its region inside the shell's main", () => {
    render(<AlmanacRoute />);
    const title = expectOnePageTitle("Almanac");
    expect(screen.getByRole("region", { name: "Almanac" })).toHaveAttribute("aria-labelledby", title.id);
  });

  it("R630 renders the deck builder's own filter bar, pool and look", () => {
    render(<AlmanacRoute />);
    const root = screen.getByTestId(almanacTestid.screen);
    expect(root).toHaveClass("app-shell", "app-shell--wide", "tavern", "deckbuilder", "almanac");
    expect(within(root).getByTestId("page-title")).toHaveTextContent("Almanac");
    const browse = root.querySelector("section.db-browse");
    expect(browse).not.toBeNull();
    expect(within(browse as HTMLElement).getByTestId(DB_FILTERS)).toBeInTheDocument();
    expect(within(browse as HTMLElement).getByTestId(CARD_POOL).closest(".db-pool-frame")).not.toBeNull();
    expect(root.querySelector(".db-layout, .db-sidebar")).toBeNull();
  });

  // A long-press goes through the same `useInspectTrigger` as the right-click, held by browse.test.tsx.
  it("R630 a click or a right-click opens the card's detail, with its rarity and no add action", () => {
    render(<AlmanacRoute />);
    const unit = CARDS.find((def) => !def.token && def.set === "Core");
    if (unit === undefined) throw new Error("the catalog has no Core card");
    fireEvent.click(findCell(unit.id));
    const detail = screen.getByTestId(INSPECT_DETAIL);
    expect(detail).toHaveAttribute("data-card", unit.id);
    expect(within(detail).getByText(unit.rarity, { selector: ".db-detail-meta" })).toBeInTheDocument();
    expect(screen.queryByTestId(DB_DETAIL_ADD)).toBeNull();
    expect(within(detail).getAllByRole("button", { name: "Close" })).toHaveLength(1);
    fireEvent.click(within(detail).getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();

    fireEvent.contextMenu(screen.getByTestId(poolCardId(unit.id)));
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", unit.id);
  });

  it("opens the detail a card's address names, a token's too, and the URL follows the detail opened and closed", () => {
    at(paths.almanacCard("core-t-rush"));
    render(<AlmanacRoute />);
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", "core-t-rush");
    fireEvent.click(within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    expect(`${window.location.pathname}${window.location.search}`).toBe(paths.almanac);

    fireEvent.click(findCell("core-001"));
    expect(`${window.location.pathname}${window.location.search}`).toBe(paths.almanacCard("core-001"));
  });

  it("R9231000 /almanac/core-001 opens the card's detail with its text, title and canonical, and closing it returns to /almanac", () => {
    const def = cardOf("core-001");
    at(paths.almanacCard(def.id));
    render(<AlmanacRoute />);
    const detail = screen.getByTestId(INSPECT_DETAIL);
    expect(detail).toHaveAttribute("data-card", def.id);
    expect(detail.textContent).toContain(fillParams(def, "base"));
    expect(document.title).toBe(`${def.name} · JackiOh card`);
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac/core-001`);
    fireEvent.click(within(detail).getByTestId(INSPECT_CLOSE));
    expect(window.location.pathname).toBe(paths.almanac);
    expect(window.location.search).toBe("");
    expect(document.title).toBe("Almanac · JackiOh");
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac`);
  });

  it("R9231000 ?card=core-001 moves to the new address in place", () => {
    // What opening a card adds to the history (the open detail's Back layer, R2127000), from its own address.
    at(paths.almanacCard("core-001"));
    const before = window.history.length;
    render(<AlmanacRoute />);
    const opened = window.history.length - before;
    closeInspect();
    cleanup();

    at(`${paths.almanac}?card=core-001`);
    const entries = window.history.length;
    render(<AlmanacRoute />);
    expect(window.location.pathname).toBe("/almanac/core-001");
    expect(window.location.search).toBe("");
    // The move itself adds nothing: it replaced, so Back never returns to the old address.
    expect(window.history.length - entries).toBe(opened);
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", "core-001");
    expect(document.title).toBe(`${cardOf("core-001").name} · JackiOh card`);
  });

  it("R9231000 an Infinite Assault card opens by ?card=, with no page of its own", () => {
    const assault = ASSAULT[0];
    if (assault === undefined) throw new Error("the catalog has no Infinite Assault card");
    at(`${paths.almanac}?card=${assault.id}`);
    render(<AlmanacRoute />);
    expect(window.location.pathname).toBe(paths.almanac);
    expect(window.location.search).toBe(`?card=${assault.id}`);
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", assault.id);

    // Its path spelling is no page either: it moves to `?card=`.
    cleanup();
    at(paths.almanacCard(assault.id));
    render(<AlmanacRoute />);
    expect(`${window.location.pathname}${window.location.search}`).toBe(`${paths.almanac}?card=${assault.id}`);
  });

  it("R9231000 the detail links the cards it names", () => {
    const def = CARDS.find((card) => referencesOf(currentCatalog().cards, card).some(hasCardPage));
    if (def === undefined) throw new Error("no card of the shelf names another with a page");
    const named = referencesOf(currentCatalog().cards, def);
    at(paths.almanacCard(def.id));
    render(<AlmanacRoute />);
    const detail = screen.getByTestId(INSPECT_DETAIL);
    const links = [...detail.querySelectorAll(".almanac-refs a")];
    expect(links.map((link) => link.getAttribute("href"))).toEqual(named.map(almanacCardPath));
    expect(links.map((link) => link.textContent)).toEqual(named.map((card) => card.name));

    const first = named.find(hasCardPage);
    if (first === undefined) throw new Error("no named card has a page");
    fireEvent.click(within(detail).getByRole("link", { name: first.name }));
    expect(window.location.pathname).toBe(paths.almanacCard(first.id));
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", first.id);
    expect(document.title).toBe(`${first.name} · JackiOh card`);
  });

  /** A card of the shelf whose text names one with a page, and that one. */
  function referring(): { def: CardDef; other: CardDef } {
    for (const def of CARDS) {
      const other = referencesOf(currentCatalog().cards, def).find(hasCardPage);
      if (other !== undefined) return { def, other };
    }
    throw new Error("no card of the shelf names another with a page");
  }

  const detailBody = (): HTMLElement => {
    const body = screen.getByTestId(INSPECT_DETAIL).querySelector<HTMLElement>(".inspect-detail-body");
    if (body === null) throw new Error("the detail has no body");
    return body;
  };

  const refLink = (name: string): HTMLElement => within(screen.getByTestId(INSPECT_DETAIL)).getByRole("link", { name });

  /** From `/` onto the Almanac, with a page behind it, then into a card from the grid. */
  function openFromGrid(): { def: CardDef; other: CardDef } {
    const cards = referring();
    act(() => {
      navigate(paths.almanac);
    });
    render(<AlmanacRoute />);
    fireEvent.click(findCell(cards.def.id));
    expect(window.location.pathname).toBe(paths.almanacCard(cards.def.id));
    return cards;
  }

  it("R9231000 a reference link opens its card at the top and, once closed, Back leaves the Almanac", async () => {
    const { other } = openFromGrid();
    const body = detailBody();
    body.scrollTop = 500;
    expect(body.scrollTop).toBe(500);

    fireEvent.click(refLink(other.name));
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", other.id);
    expect(detailBody(), "the same element, not a new detail").toBe(body);
    expect(body.scrollTop).toBe(0);

    fireEvent.click(within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(INSPECT_CLOSE));
    expect(window.location.pathname).toBe(paths.almanac);
    await act(pressBack);
    expect(window.location.pathname).toBe(paths.landing);
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
  });

  it("R9231000 with a reference's card open, Back closes it and stays on the Almanac", async () => {
    const { other } = openFromGrid();
    fireEvent.click(refLink(other.name));
    expect(window.location.pathname).toBe(paths.almanacCard(other.id));
    await act(pressBack);
    expect(window.location.pathname).toBe(paths.almanac);
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
  });

  it("R9231000 a reference link adds no history entry where the browser has CloseWatcher, and a ctrl or meta click is the browser's", () => {
    // Without `CloseWatcher` the open detail's own Back entry would hide a push.
    vi.stubGlobal(
      "CloseWatcher",
      class {
        onclose: (() => void) | null = null;
        destroy(): void {}
      },
    );
    const { def, other } = openFromGrid();
    const entries = window.history.length;

    for (const held of [{ ctrlKey: true }, { metaKey: true }]) {
      expect(fireEvent.click(refLink(other.name), held), "not default-prevented").toBe(true);
      expect(window.location.pathname).toBe(paths.almanacCard(def.id));
      expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", def.id);
    }

    expect(fireEvent.click(refLink(other.name)), "default-prevented").toBe(false);
    expect(window.location.pathname).toBe(paths.almanacCard(other.id));
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", other.id);
    expect(window.history.length).toBe(entries);
  });

  it("opens no detail for a ?card= link that names no card", () => {
    at(`${paths.almanac}?card=no-such-card`);
    render(<AlmanacRoute />);
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
  });

  // One test per card, each opened by its ?card= link.
  const flavourOfLinked = (id: string) => {
    at(paths.almanacCard(id));
    render(<AlmanacRoute />);
    const flavour = within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(INSPECT_FLAVOUR);
    expect(flavour).toHaveTextContent(flavourNow()?.[id]?.flavour ?? "missing");
  };

  it("R660 a card's detail shows its flavour line from the sidecar", () => {
    flavourOfLinked("core-001");
  });

  it("R660 a token's detail shows its flavour line from the sidecar", () => {
    flavourOfLinked("core-t-sheep");
  });

  it("R630 a token's detail says it is a token and never goes in a deck", () => {
    render(<AlmanacRoute />);
    const printed = TOKENS.find((def) => def.printedRarity !== undefined);
    if (printed === undefined) throw new Error("the catalog's tokens changed shape");
    // R9997000: every shipped token prints a rarity, so a token with none is built here.
    expect(almanacMeta(unrated(printed.id))).toBe("Token · not deckable");
    expect(almanacMeta(printed)).toBe(`${String(printed.printedRarity)} · Token · not deckable`);
    expect(almanacMeta(cardOf("core-001"))).toBe(cardOf("core-001").rarity);

    fireEvent.click(findCell(printed.id));
    const detail = screen.getByTestId(INSPECT_DETAIL);
    expect(detail.querySelector(".db-detail-meta")).toHaveTextContent(`${String(printed.printedRarity)} · Token · not deckable`);
    expect(screen.queryByTestId(DB_DETAIL_ADD)).toBeNull();
  });

  it("R1857001 the Starship's detail says Legendary · not deckable", () => {
    const starship = cardOf("stinkyscape-t-dormant-starship");
    expect(starship.token).toBe(false);
    expect(almanacMeta(starship)).toBe("Legendary · not deckable");
    at(paths.almanacCard(starship.id));
    render(<AlmanacRoute />);
    const detail = screen.getByTestId(INSPECT_DETAIL);
    expect(detail).toHaveAttribute("data-card", starship.id);
    expect(detail.querySelector(".db-detail-meta")).toHaveTextContent("Legendary · not deckable");
  });

  it("R1857001 the Starship's detail line reads in Chinese", async () => {
    const starship = cardOf("stinkyscape-t-dormant-starship");
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(almanacMeta(starship)).toBe(`${t("Legendary")} · ${t("not deckable")}`);
    expect(almanacMeta(starship)).not.toBe("Legendary · not deckable");
  });

  it("R630 Glitch keeps its Token line, with no second not deckable, and an ordinary card its bare rarity", () => {
    const glitch = cardOf(GLITCH_DEF_ID);
    const printed = glitch.printedRarity === undefined ? "" : `${glitch.printedRarity} · `;
    expect(almanacMeta(glitch)).toBe(`${printed}Token · not deckable`);
    const ordinary = CARDS.find((def) => !def.token && !def.tags.includes("Token") && def.rarity === "Legendary" && def.set === "Core");
    if (ordinary === undefined) throw new Error("the catalog has no ordinary Legendary Core card");
    expect(almanacMeta(ordinary)).toBe("Legendary");
  });

  // A filter test narrows the list on a screenful and then mounts all of what is left: the other order draws every card.
  it("R630 the search narrows the pool, and a search nothing matches shows the empty state", () => {
    render(<AlmanacRoute />);
    const named = cardOf("core-001");
    search(named.name);
    expect(shownIds()).toContain(named.id);
    expect(shownIds().length).toBeLessThan(CARDS.length);
    search("zzz-no-card-says-this");
    expect(shownIds()).toEqual([]);
    expect(screen.getByTestId(DB_EMPTY)).toBeInTheDocument();
  });

  it("R630 a cost chip keeps the cards of that cost", () => {
    render(<AlmanacRoute />);
    fireEvent.click(screen.getByTestId(filterCostId("6+")));
    wholeGrid();
    expect(shownIds().length).toBeGreaterThan(0);
    for (const id of shownIds()) expect(costBucket(cardOf(id).cost), id).toBe("6+");
  });

  it("R630 a type chip keeps the cards of that type", () => {
    render(<AlmanacRoute />);
    fireEvent.click(screen.getByTestId(filterTypeId("Trap")));
    wholeGrid();
    expect(shownIds().length).toBeGreaterThan(0);
    for (const id of shownIds()) expect(cardOf(id).type, id).toBe("Trap");
  });

  it("R630 every almanac tag has a chip, and the Token chip keeps exactly the tokens", () => {
    render(<AlmanacRoute />);
    // Within the filter bar: a query of the whole screen per tag walks every card of the grid again.
    const filters = within(screen.getByTestId(DB_FILTERS));
    for (const tag of ALMANAC_CHIP_TAGS.cards) expect(filters.getByTestId(filterTagId(tag)), tag).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(filterTagId("Token" satisfies Tag)));
    wholeGrid();
    expect([...shownIds()].sort()).toEqual(TOKENS.map((def) => def.id).sort());
  });

  it("R1380 R1381 the set chips are the sets that ship, and the tag chips the tags their cards carry", () => {
    render(<AlmanacRoute />);
    const chips = (group: string): string[] =>
      within(within(screen.getByTestId(DB_FILTERS)).getByRole("group", { name: group }))
        .getAllByRole("button")
        .map((chip) => chip.textContent ?? "");
    // A set the catalog holds before it ships has no chip; Meditative's arrives with its patch.
    expect(chips("Set")).toEqual([...SHIPPED_SETS]);
    expect(chips("Set")).not.toContain("Boss");
    expect(chips("Set").includes("Meditative")).toBe(setShips("Meditative"));
    expect(chips("Tag")).toEqual([...ALMANAC_CHIP_TAGS.cards]);
    // Wincon has a chip only if a card on the shelf carries it.
    expect(chips("Tag").includes("Wincon")).toBe(CARDS.some((def) => def.tags.includes("Wincon")));
  });

  it("R630 a rarity chip keeps the cards of that rarity, and Clear filters shows every card again", () => {
    render(<AlmanacRoute />);
    fireEvent.click(screen.getByTestId(filterRarityId("Mythic")));
    wholeGrid();
    expect(shownIds().length).toBeGreaterThan(0);
    for (const id of shownIds()) expect(cardOf(id).rarity, id).toBe("Mythic");
    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    expect(shownIds()).toHaveLength(CARDS.length);
  });

  // Narrowed to the Epics first, so no click remounts the whole grid: excluding Book from all of it and
  // then clearing mounted ~700 cards three times, 38 s under the harness's parallel load against
  // SLOW_GRID's 30 (#5535). Clear's turning an excluded chip off is browse.test.tsx's, on its small pool;
  // Clear bringing the whole grid back is the rarity test's above.
  it("R5528000 excluding the Book tag drops every Book card from the grid and the count", () => {
    render(<AlmanacRoute />);
    fireEvent.click(screen.getByTestId(filterRarityId("Epic")));
    wholeGrid();
    const epics = shownIds();
    expect(epics.some((id) => cardOf(id).tags.includes("Book"))).toBe(true);
    const book = screen.getByTestId(filterTagId("Book"));
    fireEvent.click(book);
    fireEvent.click(book);
    expect(book).toHaveAttribute("aria-pressed", "mixed");
    expect(shownIds().length).toBeGreaterThan(0);
    expect(shownIds()).toEqual(epics.filter((id) => !cardOf(id).tags.includes("Book")));
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(shownIds().length));
  });

  it("R630 the sort key and its direction order the pool", () => {
    render(<AlmanacRoute />);
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "name" } });
    wholeGrid();
    expect(shownIds()).toEqual([...almanacPool(currentCatalog(), DEFAULT_FILTER, { key: "name", dir: "asc" })]);
    fireEvent.click(screen.getByTestId(DB_SORT_DIR));
    expect(screen.getByTestId(DB_SORT_DIR)).toHaveAttribute("data-dir", "desc");
    expect(shownIds()).toEqual([...almanacPool(currentCatalog(), DEFAULT_FILTER, { key: "name", dir: "desc" })]);
  });

  it("R711000 under zh-CN the search finds a card by its Chinese name, live across a switch and back", async () => {
    render(<AlmanacRoute />);
    search(CHINESE["core-002"]?.name ?? "");
    expect(shownIds()).toEqual([]);
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(shownIds()).toContain("core-002");
    await act(async () => {
      await setLocale("en");
    });
    expect(shownIds()).toEqual([]);
  });
});

describe("R10561001 the Infinite Assault's tab", SLOW_GRID, () => {
  onAFreshPage();

  const tab = (game: "cards" | "infinite-assault"): HTMLElement => screen.getByTestId(gameTabsTestid.game(game));
  const count = (): string | null => screen.getByTestId(DB_RESULT_COUNT).getAttribute("data-count");

  it("R10561001 the page opens on the card game's cards, and the tab, kept in the address, shows the set's own", () => {
    at(paths.almanac);
    render(<AlmanacRoute />);
    const name = ASSAULT.find((def) => !def.token)?.name ?? "";
    expect(tab("cards")).toHaveAttribute("aria-pressed", "true");
    expect(count()).toBe(String(CARDS.length));
    // Its search text narrows the list to a few cards, which a screenful holds.
    search(name);
    expect(shownIds().filter((id) => cardOf(id).set === ASSAULT_SET)).toEqual([]);

    fireEvent.click(tab("infinite-assault"));
    expect(tab("infinite-assault")).toHaveAttribute("aria-pressed", "true");
    expect(window.location.pathname + window.location.search).toBe("/almanac?game=infinite-assault");
    expect(shownIds().length).toBeGreaterThan(0);
    expect(shownIds().every((id) => cardOf(id).set === ASSAULT_SET)).toBe(true);
    // One set needs no chip to choose it by.
    expect(screen.queryByTestId(filterSetId(ASSAULT_SET))).toBeNull();
    search("");
    expect(count()).toBe(String(ASSAULT.length));
  });

  it("R10561001 a chip the other tab does not offer hides nothing there, and is still on when the player comes back", () => {
    at(paths.almanac);
    render(<AlmanacRoute />);
    fireEvent.click(screen.getByTestId(filterSetId("Core")));
    const core = count();
    fireEvent.click(tab("infinite-assault"));
    expect(count()).toBe(String(ASSAULT.length));
    expect(screen.queryByTestId(DB_EMPTY)).toBeNull();
    fireEvent.click(tab("cards"));
    expect(count()).toBe(core);
  });

  it("R10929000 the Almanac filters by class, and a mode's tab offers none", () => {
    at(paths.almanac);
    render(<AlmanacRoute />);
    fireEvent.click(screen.getByTestId(filterClassId("Occultist")));
    const occultists = CARDS.filter((def) => classOf(def.id) === "Occultist").length;
    expect(occultists).toBeGreaterThan(0);
    expect(count()).toBe(String(occultists));
    fireEvent.click(tab("infinite-assault"));
    for (const cardClass of CARD_CLASSES) expect(screen.queryByTestId(filterClassId(cardClass)), cardClass).toBeNull();
    expect(count()).toBe(String(ASSAULT.length));
    fireEvent.click(tab("cards"));
    expect(count()).toBe(String(occultists));
  });

  it("R10561001 a link to one of its cards opens the detail over its tab, and closing it leaves the tab", async () => {
    const card = ASSAULT[0]?.id ?? "";
    at(paths.almanacCard(card));
    render(<AlmanacRoute />);
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", card);
    expect(tab("infinite-assault")).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    await waitFor(() => {
      expect(window.location.pathname + window.location.search).toBe("/almanac?game=infinite-assault");
    });
  });
});

describe("R654 the almanac's card statistics block", SLOW_GRID, () => {
  onAFreshPage();

  it("R654 R661 the almanac's detail view renders the compact statistics block, names no source, and links the full statistics page, in place on a plain click and left to the browser on a ctrl or meta click", async () => {
    const unit = CARDS.find((def) => !def.token && def.set === "Core");
    if (unit === undefined) throw new Error("the catalog has no Core card");
    vi.mocked(fetch).mockImplementation((input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes("/api/stats/cards")) {
        return Promise.resolve(
          new Response(
            JSON.stringify({
              patch: "0.2.0",
              previousPatch: null,
              gate: { cleared: false, liveGames: 412, minLiveGames: 1000 },
              source: "provisional",
              sourceLabel: "AI games + live games (provisional)",
              minSample: 20,
              totalGames: 1200,
              cards: [
                {
                  id: unit.id,
                  name: unit.name,
                  cost: unit.cost,
                  rarity: unit.rarity,
                  set: unit.set,
                  games: 50,
                  winRate: 0.6,
                  playRate: 0.5,
                  hasEnoughGames: true,
                },
              ],
              summary: {
                totalGames: 1200,
                liveGames: 412,
                activePatch: "0.2.0",
                source: "provisional",
                bestCard: null,
                worstCard: null,
              },
            }),
            { status: 200 },
          ),
        );
      }
      return Promise.resolve(new Response("{}", { status: 200 }));
    });
    render(<AlmanacRoute />);
    fireEvent.click(findCell(unit.id));
    const stats = await screen.findByTestId(INSPECT_STATS, undefined, SLOW);
    // The skeleton already wears the block's test id: wait for the figures to land.
    await waitFor(() => expect(screen.getByTestId(INSPECT_STATS)).toHaveTextContent("60%"), SLOW);
    expect(stats).toHaveTextContent("60%");
    // R661: the response still names its source, but the block never shows it.
    expect(stats.textContent).not.toContain("AI games + live games (provisional)");
    expect(stats.querySelector(".inspect-stats-badge")).toBeNull();
    const link = within(screen.getByTestId(INSPECT_DETAIL)).getByRole("link", { name: /view full statistics/i });
    const fullStats = `/stats?tab=cards&card=${encodeURIComponent(unit.id)}`;
    expect(link).toHaveAttribute("href", fullStats);
    expect(paths.statsCard(unit.id)).toBe(fullStats);
    // #2562: a ctrl or meta click is the browser's; a plain one moves in place, with no page load.
    const here = `${window.location.pathname}${window.location.search}`;
    expect(here).not.toBe(fullStats);
    expect(fireEvent.click(link, { button: 0, ctrlKey: true })).toBe(true);
    expect(fireEvent.click(link, { button: 0, metaKey: true })).toBe(true);
    expect(`${window.location.pathname}${window.location.search}`).toBe(here);
    expect(fireEvent.click(link, { button: 0 })).toBe(false);
    expect(`${window.location.pathname}${window.location.search}`).toBe(fullStats);
  });
});

describe("the Almanac's Win % badges (R6124000)", SLOW_GRID, () => {
  onAFreshPage();

  const [RATED, THIN] = CARDS.filter((def) => !def.token && def.set === "Core").map((def) => def.id);
  if (RATED === undefined || THIN === undefined) throw new Error("the catalog has two Core cards");

  const badges = (): NodeListOf<Element> => document.querySelectorAll(".db-rate");
  const sortByWinRate = (): void => {
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "winRate" } });
  };
  /** Answers the stats read with `read`; the loading probe, and anything else, with an error. */
  const stubCards = (read: () => Promise<Response>): void => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) =>
        String(input).includes("/api/stats/cards") ? read() : Promise.reject(new TypeError("Failed to fetch")),
      ),
    );
  };
  const ratesResponse = (): Promise<Response> =>
    Promise.resolve(
      new Response(
        JSON.stringify({
          cards: [
            { id: RATED, winRate: 0.6, hasEnoughGames: true },
            { id: THIN, winRate: 0.9, hasEnoughGames: false },
          ],
        }),
        { status: 200 },
      ),
    );

  it("R6124000 the Almanac's Win rate sort with the rates in prints each card's rate, or not enough games", async () => {
    stubCards(ratesResponse);
    render(<AlmanacRoute />);
    keepCoreCommons();
    sortByWinRate();
    await waitFor(() => {
      expect(screen.getByTestId(poolRateId(RATED))).toHaveTextContent("60%");
    }, SLOW);
    const thin = screen.getByTestId(poolRateId(THIN));
    expect(thin).toHaveTextContent("not enough games");
    expect(thin.textContent).not.toMatch(/\d%/);
    const unknown = shownIds().find((id) => id !== RATED && id !== THIN);
    if (unknown === undefined) throw new Error("the Almanac shows more than two cards");
    expect(screen.getByTestId(poolRateId(unknown))).toHaveTextContent("not enough games");
    // One badge per mounted card, and the wrapper above says the mounted cards are the whole list.
    expect(badges()).toHaveLength(shownIds().length);
    expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
  });

  it("R6124000 the Almanac's Win rate sort while the rates load prints no badge, under the loading notice", () => {
    stubCards(() => new Promise<Response>(() => {}));
    render(<AlmanacRoute />);
    sortByWinRate();
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "loading");
    expect(badges()).toHaveLength(0);
  });

  it("R6124000 the Almanac's Win rate sort after a failed read prints no badge, with the notice and Retry", async () => {
    stubCards(() => Promise.reject(new TypeError("Failed to fetch")));
    render(<AlmanacRoute />);
    sortByWinRate();
    await screen.findByTestId(DB_WINRATE_RETRY, undefined, SLOW);
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "failed");
    expect(badges()).toHaveLength(0);
  });

  it("R6124000 the Almanac's leaving the Win rate sort takes the badges off", async () => {
    stubCards(ratesResponse);
    render(<AlmanacRoute />);
    sortByWinRate();
    await waitFor(() => {
      expect(badges().length).toBeGreaterThan(0);
    }, SLOW);
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "name" } });
    expect(badges()).toHaveLength(0);
  });
});

describe("R1956000 the viewer's own cards in the Almanac", SLOW_GRID, () => {
  onAFreshPage();

  /** The frame a pool card's face wears, null for the default. */
  const frameOf = (id: string): string | null =>
    screen.getByTestId(poolCardId(id)).querySelector(".cf")?.getAttribute("data-frame") ?? null;

  beforeEach(writePicks);

  afterEach(() => {
    resetCosmeticsForTests();
  });

  it("R1956000 signed in, a card the collection holds wears the viewer's picks and every other card the defaults", async () => {
    signIn();
    const server = stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
      if (call.path === "/api/collection") return { status: 200, body: collectionOwning([OWNED]) };
      return undefined;
    });
    render(<AlmanacRoute />);
    keepCoreCommons();
    expect(shownIds()).toEqual(expect.arrayContaining([OWNED, UNOWNED]));
    await waitFor(() => expect(frameOf(OWNED)).toBe("border-bone"), SLOW);
    expect(screen.getByTestId(poolCardId(OWNED)).querySelector(".cf")?.getAttribute("data-finish")).toBe("finish-linen");
    expect(frameOf(UNOWNED)).toBeNull();
    expect(screen.getByTestId(CARD_POOL).querySelectorAll(".cf[data-finish]")).toHaveLength(1);
    // The account and its collection, with the token; a build where ownership does not decide reads no ledger.
    expect(server.to("GET", "/api/collection")).toHaveLength(1);
    expect(server.to("GET", "/api/collection")[0]?.headers["authorization"]).toBe("Bearer e2e-token");
    expect(server.to("GET", "/api/cosmetics")).toHaveLength(0);
  });

  it("R1956000 useAlmanacOwnCopies reads the collection and, while gated, the ledger for a token, and nothing for none", async () => {
    const ledger = new Map([[OWNED, new Set(["foil-glitter"])]]);
    const readCollection = vi.fn(() => Promise.resolve(collectionOwning([OWNED, UNOWNED])));
    const readOwned = vi.fn(() => Promise.resolve(ledger));
    const reads = { gated: true, readCollection, readOwned };
    const signedOut: { token: string | null } = { token: null };
    const { result, rerender } = renderHook(({ token }: { token: string | null }) => useAlmanacOwnCopies(token, reads), {
      initialProps: signedOut,
    });
    expect(result.current).toBeNull();
    expect(readCollection).not.toHaveBeenCalled();
    expect(readOwned).not.toHaveBeenCalled();

    rerender({ token: "token-a" });
    await waitFor(() => expect(result.current).not.toBeNull());
    expect(result.current?.cards).toEqual(new Set([OWNED, UNOWNED]));
    expect(result.current?.owned).toBe(ledger);
    expect(readCollection).toHaveBeenCalledWith("token-a");
    expect(readOwned).toHaveBeenCalledWith("token-a");

    // Signed out again: no card is the viewer's.
    rerender({ token: null });
    expect(result.current).toBeNull();

    // Before ownership decides, every cosmetic counts as owned and no ledger is read.
    const ungatedOwned = vi.fn(() => Promise.resolve(ledger));
    const ungated = { gated: false, readCollection, readOwned: ungatedOwned };
    const open = renderHook(() => useAlmanacOwnCopies("token-b", ungated));
    await waitFor(() => expect(open.result.current).not.toBeNull());
    expect(open.result.current?.owned).toBe("every");
    expect(ungatedOwned).not.toHaveBeenCalled();

    // A read that fails leaves every card drawn as before.
    const failing = { gated: true, readCollection: () => Promise.reject(new Error("down")), readOwned };
    const failed = renderHook(() => useAlmanacOwnCopies("token-c", failing));
    await act(async () => {
      await Promise.resolve();
    });
    expect(failed.result.current).toBeNull();
  });
});

describe("R2118000 the command menu's card detail", SLOW_GRID, () => {
  onAFreshPage();

  it("R2118000 a ?card= move made while the page is open opens that card's detail", () => {
    at(paths.almanac);
    render(<AlmanacRoute />);
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    act(() => {
      navigate(paths.almanacCard("core-001"));
    });
    expect(screen.getByTestId(INSPECT_DETAIL)).toHaveAttribute("data-card", "core-001");
  });
});
