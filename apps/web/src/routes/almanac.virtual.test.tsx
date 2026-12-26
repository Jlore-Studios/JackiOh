// #2334: the Almanac's grid is virtual, so its first paint is the rows near the view and not the
// 700 cards of the pool: the pool is still the filters', counted whole, and a scroll mounts the cards
// it brings near. The layout is pretend (test/poolLayout.ts), as in almanac.test.tsx; the tests that open
// the route through `App` and wait for it are here (R630).

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEFAULT_FILTER, DEFAULT_SORT, almanacPool } from "../game/deckbuilder/filters.ts";
import { poolWindow } from "../game/deckbuilder/poolWindow.ts";
import { CARD_POOL, DB_RESULT_COUNT, DB_SEARCH, poolCardId } from "../game/deckbuilder/testids.ts";
import { shellTestid } from "../auth/testids.ts";
import { INSPECT_CLOSE, INSPECT_DETAIL, closeInspect } from "../cards/index.ts";
import { SITE_ORIGIN, navigate, paths } from "../net/navigate.ts";
import { layout, screenful } from "../test/poolLayout.ts";
import { at } from "../test/stubServer.ts";
import AlmanacRoute, { almanacTestid } from "./almanac.tsx";
import { currentCatalog } from "../game/currentCatalog.ts";
import LandingRoute from "./landing.tsx";
import LoginRoute from "./login.tsx";
import { siteFooterTestid } from "./SiteFooter.tsx";

vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => {
  const { mockedPoolWindow } = await import("../test/poolLayout.ts");
  return mockedPoolWindow(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>());
});

const { App } = await import("../main.tsx");

/** A lazily-imported route chunk, and a pool of every card, can outrun the 1 s default. */
const SLOW = { timeout: 10_000 } as const;

const POOL = almanacPool(currentCatalog(), DEFAULT_FILTER, DEFAULT_SORT);

/** Grids of 700 cards take a while to open under jsdom. */
const SLOW_GRID = { timeout: 30_000 } as const;

beforeEach(() => {
  window.localStorage.clear();
  at("/");
  vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
  screenful();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** The ids the grid has mounted, in its order. */
function mounted(): string[] {
  return [...screen.getByTestId(CARD_POOL).querySelectorAll<HTMLElement>(".db-card")].map((card) => card.dataset.card ?? "");
}

describe("#2334 the Almanac's grid mounts only the rows near the view", SLOW_GRID, () => {
  it("#2334 draws the rows in view and a result count of the whole pool", () => {
    render(<AlmanacRoute />);
    if (layout.shape === null) throw new Error("a screenful has a layout");
    const rows = poolWindow(POOL.length, layout.shape, layout.band);

    expect(POOL.length).toBeGreaterThan(300);
    expect(mounted()).toEqual(POOL.slice(0, (rows.lastRow + 1) * layout.shape.columns));
    expect(mounted().length).toBeLessThan(POOL.length / 4);
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(POOL.length));
  });

  it("#2334 mounts the cards a scroll brings near, and a search draws only the cards it keeps", async () => {
    render(<AlmanacRoute />);
    const far = POOL[POOL.length - 1] ?? "";
    expect(screen.queryByTestId(poolCardId(far))).toBeNull();

    act(() => {
      layout.band = { top: 100_000, bottom: 100_520 };
      fireEvent.scroll(screen.getByTestId(CARD_POOL));
    });
    expect(screen.getByTestId(poolCardId(far))).toBeInTheDocument();
    expect(mounted()).not.toContain(POOL[0]);

    await userEvent.type(screen.getByTestId(DB_SEARCH), "speciesist");
    const kept = almanacPool(currentCatalog(), { ...DEFAULT_FILTER, search: "speciesist" }, DEFAULT_SORT);
    expect(kept.length).toBeGreaterThan(0);
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(kept.length));
    expect(mounted()).toEqual(kept);
  });
});

describe("R630 the /almanac route, opened through the app", SLOW_GRID, () => {
  it("R630 is served at /almanac signed out, with no redirect and no call to the server", async () => {
    at(paths.almanac);
    render(<App />);
    expect(await screen.findByTestId(almanacTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.pathname).toBe(paths.almanac);
    expect(document.title).toBe("Almanac · JackiOh");
    expect(vi.mocked(fetch)).not.toHaveBeenCalled();
  });

  it("R630 the site footer links it beside Patch notes on the landing page and the sign-in screen, and opens it in place", async () => {
    render(<LandingRoute />);
    const footer = screen.getByTestId(siteFooterTestid.root);
    const link = within(footer).getByTestId(siteFooterTestid.almanac);
    expect(link).toHaveAttribute("href", paths.almanac);
    expect(link).toHaveTextContent("Almanac");
    expect(link.previousElementSibling).toBe(within(footer).getByTestId(siteFooterTestid.patchNotes));
    cleanup();

    render(<LoginRoute />);
    expect(within(screen.getByTestId(siteFooterTestid.root)).getByTestId(siteFooterTestid.almanac)).toBeInTheDocument();
    cleanup();

    at(paths.landing);
    render(<App />);
    await userEvent.click(screen.getByTestId(siteFooterTestid.almanac));
    expect(window.location.pathname).toBe(paths.almanac);
    expect(await screen.findByTestId(almanacTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });
});

/** The one canonical link's address. */
const canonical = (): string | null => document.head.querySelector('link[rel="canonical"]')?.getAttribute("href") ?? null;

/** The card's cell, searched for by its name: the first screenful holds only the cheapest cards. */
async function findCell(name: string, id: string): Promise<HTMLElement> {
  const box = await screen.findByTestId(DB_SEARCH, undefined, SLOW);
  fireEvent.change(box, { target: { value: name } });
  return screen.getByTestId(poolCardId(id));
}

describe("R9231000 a card's own address, through the app", SLOW_GRID, () => {
  const def = currentCatalog().cards["core-001"];
  if (def === undefined) throw new Error("the catalog has no core-001");

  afterEach(() => {
    closeInspect();
    document.head.querySelector('link[rel="canonical"]')?.remove();
  });

  it("R9231000 opening and closing a card keeps the filter, and the title and canonical follow", async () => {
    at(paths.almanac);
    render(<App />);
    fireEvent.click(await findCell(def.name, def.id));
    expect(window.location.pathname).toBe(paths.almanacCard(def.id));
    expect(await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW)).toHaveAttribute("data-card", def.id);
    await waitFor(() => {
      expect(document.title).toBe(`${def.name} · JackiOh card`);
    });
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac/core-001`);
    const box = screen.getByTestId<HTMLInputElement>(DB_SEARCH);

    fireEvent.click(within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(INSPECT_CLOSE));
    expect(window.location.pathname).toBe(paths.almanac);
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    // The same pane, not a new one: the search and its box stayed.
    expect(screen.getByTestId(DB_SEARCH)).toBe(box);
    expect(box.value).toBe(def.name);
    await waitFor(() => {
      expect(document.title).toBe("Almanac · JackiOh");
    });
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac`);
  });

  it("R9231000 a card's address loaded cold opens its detail, titled with its name", async () => {
    at(paths.almanacCard(def.id));
    render(<App />);
    expect(await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW)).toHaveAttribute("data-card", def.id);
    await waitFor(() => {
      expect(document.title).toBe(`${def.name} · JackiOh card`);
    });
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac/core-001`);
  });

  it("R9231000 an unknown card's address draws the 404 page with no canonical", async () => {
    // Cold, then in place: the Almanac's screen is loaded by the second.
    at(paths.almanacCard("no-such-card"));
    render(<App />);
    expect(await screen.findByTestId(shellTestid.notFound, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => {
      expect(document.title).toBe("Page not found · JackiOh");
    });
    expect(canonical()).toBeNull();

    act(() => {
      navigate(paths.almanac);
    });
    expect(await screen.findByTestId(almanacTestid.screen, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => {
      expect(document.title).toBe("Almanac · JackiOh");
    });
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac`);

    act(() => {
      navigate(paths.almanacCard("no-such-card"));
    });
    expect(await screen.findByTestId(shellTestid.notFound, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => {
      expect(document.title).toBe("Page not found · JackiOh");
    });
    expect(canonical()).toBeNull();
  });
});
