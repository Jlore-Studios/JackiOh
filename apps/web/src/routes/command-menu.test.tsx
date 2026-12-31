// R2118000: Ctrl+K (Cmd+K) opens a command menu on every menu screen, never over a board: the
// common actions, every menu page and the shelf's cards by name, each a `navigate` move, the focus
// moving in, staying inside and going back on close. R2126000: Enter and the foot's keys shown.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, CardDefs, SetName } from "@jackioh/shared";
import { setShips } from "@jackioh/shared";

import { INSPECT_CLOSE, INSPECT_DETAIL, closeInspect } from "../cards/index.ts";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import Game from "../game/Game.tsx";
import { almanacShelf, type CardTab } from "../game/deckbuilder/shelf.ts";
import { noteJlardsOpen } from "../net/jlardsOpen.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { guardLeaving, paths } from "../net/navigate.ts";
import { KBD_TESTID } from "../shortcuts/Kbd.tsx";
import { baseView } from "../test/fixtures.ts";
import { pressBack } from "../test/history.ts";
import { at } from "../test/stubServer.ts";
import CommandMenu, { commandEntryTestid, commandMenuTestid } from "./CommandMenu.tsx";
import { commandCards, commandEntries, commandMenuOn } from "./commandEntries.ts";

const { App } = await import("../main.tsx");
// Load the Almanac's lazy chunk here, so a test waits on its render and not on transforming the chunk.
await import("./almanac.tsx");

/** #4180: the engine's arrival, as the menu's `useEngineReady()` gate reads it. */
const engine = vi.hoisted(() => ({ ready: true }));
vi.mock("../wasm/useEngineReady.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../wasm/useEngineReady.ts")>();
  return { ...actual, useEngineReady: () => engine.ready };
});

// The picture is not what this file tests: drawing every card's takes most of the grid's time in jsdom.
vi.mock("../cards/art/CardArt.tsx", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../cards/art/CardArt.tsx")>()),
  CardArt: () => null,
}));

/** A lazy route chunk, and a pool of every card, can outrun the 1 s default. */
const SLOW = { timeout: 10_000 } as const;

/** A card's result opens the Almanac's whole grid (710 cards since #1884), past the 5 s default. */
const SLOW_GRID = { timeout: 30_000 } as const;

beforeEach(() => {
  at("/");
  // An account read that never answers: a screen that asked the server would sit on it.
  vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
});

afterEach(() => {
  cleanup();
  closeInspect();
  vi.unstubAllGlobals();
  resetLocaleForTests();
  engine.ready = true;
  at("/");
});

function openMenu(): HTMLElement {
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  return screen.getByTestId(commandMenuTestid.input);
}

function typeQuery(input: HTMLElement, value: string): void {
  fireEvent.change(input, { target: { value } });
}

describe("R2118000 the command menu", () => {
  it("R2118000 Ctrl+K and Meta+K open it on a menu screen, from a text field too, and a plain K never does", () => {
    render(<App />);
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
    fireEvent.keyDown(window, { key: "k" });
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();

    const input = openMenu();
    expect(screen.getByTestId(commandMenuTestid.dialog)).toBeInTheDocument();
    expect(input).toHaveFocus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(screen.getByTestId(commandMenuTestid.input)).toBeInTheDocument();
    cleanup();

    render(
      <>
        <App />
        <input data-testid="command-menu-field" />
      </>,
    );
    const field = screen.getByTestId("command-menu-field");
    field.focus();
    fireEvent.keyDown(field, { key: "k" });
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
    fireEvent.keyDown(field, { key: "k", ctrlKey: true });
    expect(screen.getByTestId(commandMenuTestid.input)).toBeInTheDocument();
  });

  it("R2118000 is not mounted on a board route", () => {
    for (const path of [paths.match("m1"), paths.series("s1"), paths.watch("m1"), paths.duos("m1"), paths.dailyGame("m1"), paths.hotseat, paths.duosDev, paths.puzzleDev, paths.battlegroundsDev]) {
      expect(commandMenuOn(path), path).toBe(false);
      render(<CommandMenu path={path} />);
      fireEvent.keyDown(window, { key: "k", ctrlKey: true });
      expect(screen.queryByTestId(commandMenuTestid.dialog), path).toBeNull();
      cleanup();
    }
    for (const path of ["/", "/practice", "/replays", "/almanac", "/daily", "/nowhere"]) {
      expect(commandMenuOn(path), path).toBe(true);
    }
  });

  it("R2118000 opens nothing while a board is up on a menu path", () => {
    const board = (
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Game view={baseView()} legal={[]} onAction={() => undefined} />
      </CatalogContext.Provider>
    );
    const { rerender } = render(
      <>
        <CommandMenu path="/practice" />
        {board}
      </>,
    );
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();

    rerender(<CommandMenu path="/practice" />);
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.getByTestId(commandMenuTestid.input)).toBeInTheDocument();
  });

  it("R2118000 opens nothing over another modal dialog", () => {
    render(
      <>
        <CommandMenu path="/" />
        <div role="dialog" aria-modal="true" />
      </>,
    );
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
  });

  it("R2118000 lists the actions and pages, filtered by their words in the reader's language", async () => {
    render(<CommandMenu path="/" />);
    const input = openMenu();
    const listed = (): (string | null)[] => screen.getAllByRole("option").map((node) => node.getAttribute("data-testid"));
    expect(listed()).toEqual(
      [
        "action-new-deck",
        "action-practice",
        // R8375000: the lesson path has its own page, so the menu lists it beside Practice.
        "action-tutorial",
        "action-play",
        // B13: the command menu links the Dungeon run.
        "action-dungeon",
        // IA7: and the Infinite Assault, since its release.
        "action-assault",
        // #8367: and the Puzzles.
        "action-puzzles",
        "page-home",
        "page-decks",
        "page-collection",
        "page-shop",
        "page-purchases",
        "page-almanac",
        "page-patch-notes",
        "page-stats",
        "page-leaderboard",
        "page-replays",
        "page-together",
        "page-daily",
        "page-account",
        "page-privacy",
        "page-terms",
        "page-copyright",
      ].map((id) => commandEntryTestid(id)),
    );

    typeQuery(input, "pat no");
    expect(screen.getByTestId(commandEntryTestid("page-patch-notes"))).toBeInTheDocument();
    expect(screen.queryByTestId(commandEntryTestid("page-decks"))).toBeNull();

    typeQuery(input, "DECK");
    expect(screen.getByTestId(commandEntryTestid("action-new-deck"))).toBeInTheDocument();
    expect(screen.getByTestId(commandEntryTestid("page-decks"))).toBeInTheDocument();
    expect(screen.queryByTestId(commandEntryTestid("page-shop"))).toBeNull();

    typeQuery(input, "zzzzqqq");
    expect(screen.getByTestId(commandMenuTestid.empty)).toBeInTheDocument();
    const stayed = window.location.pathname + window.location.search;
    fireEvent.keyDown(input, { key: "Enter" });
    expect(window.location.pathname + window.location.search).toBe(stayed);
    expect(screen.getByTestId(commandMenuTestid.empty)).toBeInTheDocument();

    await act(async () => {
      await setLocale("zh-CN");
    });
    typeQuery(input, "卡组");
    expect(screen.getByTestId(commandEntryTestid("page-decks"))).toBeInTheDocument();
    typeQuery(input, "decks");
    expect(screen.queryByTestId(commandEntryTestid("page-decks"))).toBeNull();
  });

  it("R2118000 without the engine the menu lists actions and pages but no cards; with it, a card query lists cards", () => {
    engine.ready = false;
    render(<CommandMenu path="/" />);
    const input = openMenu();
    // Actions and pages list with no query; no card does, whatever the query.
    expect(screen.getByTestId(commandEntryTestid("action-new-deck"))).toBeInTheDocument();
    expect(screen.getByTestId(commandEntryTestid("page-decks"))).toBeInTheDocument();
    expect(screen.queryByTestId(commandEntryTestid("card-core-008"))).toBeNull();
    typeQuery(input, "vanilla");
    expect(screen.getByTestId(commandMenuTestid.empty)).toBeInTheDocument();
    cleanup();

    engine.ready = true;
    render(<CommandMenu path="/" />);
    const again = openMenu();
    typeQuery(again, "vanilla");
    expect(screen.getByTestId(commandEntryTestid("card-core-008"))).toBeInTheDocument();
  });

  it("R2118000 arrow keys move the selection, wrapping, and Enter runs it through navigate()", () => {
    render(<CommandMenu path="/" />);
    const input = openMenu();
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(screen.getByTestId(commandEntryTestid("action-tutorial"))).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(screen.getByTestId(commandEntryTestid("page-copyright"))).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(window.location.pathname).toBe("/copyright");
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
  });

  it("R2118000 the Tutorial action opens the lesson path, found by its name in either language", async () => {
    render(<CommandMenu path="/" />);
    const input = openMenu();
    typeQuery(input, "tutorial");
    expect(screen.getByTestId(commandEntryTestid("action-tutorial"))).toHaveAttribute("aria-selected", "true");
    await act(async () => {
      await setLocale("zh-CN");
    });
    typeQuery(input, "教程");
    expect(screen.getByTestId(commandEntryTestid("action-tutorial"))).toBeInTheDocument();
    typeQuery(input, "tutorial");
    expect(screen.queryByTestId(commandEntryTestid("action-tutorial"))).toBeNull();
    typeQuery(input, "教程");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(window.location.pathname).toBe("/tutorial");
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
  });

  it("R2118000 the leave guard still holds a move it makes", () => {
    at("/collection");
    render(<App />);
    const held: (() => void)[] = [];
    const release = guardLeaving((leave) => {
      held.push(leave);
    });
    try {
      const input = openMenu();
      typeQuery(input, "Decks");
      fireEvent.keyDown(input, { key: "Enter" });
      expect(window.location.pathname).toBe("/collection");
      expect(held).toHaveLength(1);
      act(() => {
        held[0]?.();
      });
      expect(window.location.pathname).toBe("/decks");
    } finally {
      release();
    }
  });

  it("R2118000 R10561001 the card search lists only the shelf, never an unshipped card", () => {
    const listed = (...tabs: CardTab[]): string[] => tabs.flatMap((tab) => almanacShelf(CATALOG, tab).map((id) => `card-${id}`));
    expect(commandCards(CATALOG).map((entry) => entry.id)).toEqual(listed("cards", "infinite-assault"));
    // R10561001: Jlore Jlards' cards are listed while the server says the mode is open.
    noteJlardsOpen(true);
    expect(commandCards(CATALOG).map((entry) => entry.id)).toEqual(listed("cards", "infinite-assault", "jlards"));
    noteJlardsOpen(false);
    expect(commandCards(CATALOG).map((entry) => entry.id)).toEqual(listed("cards", "infinite-assault"));
    noteJlardsOpen(null);
    const base = CATALOG["core-001"];
    if (base === undefined) throw new Error("the catalog has no core-001");
    // A set that has not shipped: Meditative+ until its patch, and from then on Boss, which is
    // reserved (§5) and ships no card.
    const unshipped: SetName = setShips("Meditative+") ? "Boss" : "Meditative+";
    expect(setShips(unshipped)).toBe(false);
    const building: CardDef = { ...base, id: "command-menu-unshipped", set: unshipped, name: "Card whose set never ships" };
    expect(CATALOG[building.id]).toBeUndefined();
    expect(Object.values(CATALOG).filter((other) => other.name === building.name)).toHaveLength(0);
    const withUnshipped: CardDefs = { ...CATALOG, [building.id]: building };
    expect(commandCards(withUnshipped).map((entry) => entry.id)).toEqual(commandCards(CATALOG).map((entry) => entry.id));
    // The menu's search over that catalog lists no entry for it, and the same card in a set that
    // ships is listed, so the query reaches it and only its set keeps it out.
    const searched = (cards: CardDefs) => commandEntries(building.name, cards).map((entry) => entry.id);
    expect(searched(withUnshipped)).not.toContain(`card-${building.id}`);
    expect(searched({ ...CATALOG, [building.id]: { ...building, set: "Core" } })).toContain(`card-${building.id}`);
  });

  it("R9231000 card links use the card's own address: a page for a card that has one, else ?card=", () => {
    const entries = commandCards(CATALOG);
    const linkOf = (id: string): string | undefined => entries.find((entry) => entry.id === `card-${id}`)?.path;
    expect(linkOf("core-001")).toBe("/almanac/core-001");
    const assault = Object.values(CATALOG).find((def) => def.set === "Infinite Assault");
    if (assault === undefined) throw new Error("the catalog has no Infinite Assault card");
    expect(linkOf(assault.id)).toBe(`/almanac?card=${assault.id}`);
  });

  it("R2118000 a card's result opens its inspect detail", SLOW_GRID, async () => {
    at("/");
    render(<App />);
    const core = CATALOG["core-001"];
    if (core === undefined) throw new Error("the catalog has no core-001");
    const input = openMenu();
    typeQuery(input, core.name);
    fireEvent.click(screen.getByTestId(commandEntryTestid("card-core-001")));
    expect(window.location.pathname + window.location.search).toBe(paths.almanacCard("core-001"));
    const detail = await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW);
    expect(detail).toHaveAttribute("data-card", "core-001");

    // While the detail is open it is a modal, so Ctrl+K opens nothing.
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByTestId(commandMenuTestid.input)).toBeNull();
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    await waitFor(() => {
      expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    }, SLOW);
    expect(window.location.pathname + window.location.search).toBe(paths.almanac);

    const rush = CATALOG["core-t-rush"];
    if (rush === undefined) throw new Error("the catalog has no core-t-rush");
    const again = openMenu();
    typeQuery(again, rush.name);
    fireEvent.click(screen.getByTestId(commandEntryTestid("card-core-t-rush")));
    const token = await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW);
    expect(token).toHaveAttribute("data-card", "core-t-rush");
  });

  it("R2118000 Escape and a click outside close it and give the focus back", () => {
    render(
      <>
        <button type="button" data-testid="command-menu-opener">
          opener
        </button>
        <CommandMenu path="/" />
      </>,
    );
    const opener = screen.getByTestId("command-menu-opener");
    opener.focus();
    openMenu();
    expect(screen.getByTestId(commandMenuTestid.input)).toHaveFocus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
    expect(opener).toHaveFocus();

    opener.focus();
    openMenu();
    fireEvent.click(screen.getByTestId(commandMenuTestid.scrim));
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
    expect(opener).toHaveFocus();
  });

  it("R2127000 Back closes the command menu, the focus goes back and the address stays", async () => {
    at("/decks");
    window.history.pushState(null, "", "/play");
    render(
      <>
        <button type="button" data-testid="command-menu-opener">
          opener
        </button>
        <CommandMenu path="/play" />
      </>,
    );
    const opener = screen.getByTestId("command-menu-opener");
    opener.focus();
    openMenu();
    expect(screen.getByTestId(commandMenuTestid.input)).toHaveFocus();

    await pressBack();
    expect(screen.queryByTestId(commandMenuTestid.dialog)).toBeNull();
    expect(opener).toHaveFocus();
    expect(window.location.pathname).toBe("/play");
  });

  it("R2118000 Tab and Shift+Tab stay inside it", () => {
    render(<CommandMenu path="/" />);
    const input = openMenu();
    expect(input).toHaveFocus();
    // R3221000: a Dialog named by its title, whose ✕ is the Close beside the field.
    expect(screen.getByRole("dialog", { name: "Command menu" })).toBe(screen.getByTestId(commandMenuTestid.dialog));
    expect(screen.getByTestId(commandMenuTestid.close)).toHaveAccessibleName("Close");
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Tab" });
    expect(screen.getByTestId(commandMenuTestid.close)).toHaveFocus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Tab" });
    expect(screen.getByTestId(commandMenuTestid.input)).toHaveFocus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Tab", shiftKey: true });
    expect(screen.getByTestId(commandMenuTestid.close)).toHaveFocus();
  });
});

describe("R2126000 the command menu's keys", () => {
  it("R2126000 the selected entry shows Enter, and the menu's foot names its keys", () => {
    render(<CommandMenu path="/" />);
    const input = openMenu();
    const first = screen.getByTestId(commandEntryTestid("action-new-deck"));
    const second = screen.getByTestId(commandEntryTestid("action-practice"));
    expect(within(first).getByTestId(KBD_TESTID).textContent).toBe("Enter");
    expect(within(second).queryByTestId(KBD_TESTID)).toBeNull();

    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(within(first).queryByTestId(KBD_TESTID)).toBeNull();
    expect(within(second).getByTestId(KBD_TESTID).textContent).toBe("Enter");

    const keys = within(screen.getByTestId(commandMenuTestid.keys))
      .getAllByTestId(KBD_TESTID)
      .map((key) => key.textContent);
    expect(keys).toEqual(["↑", "↓", "Enter", "Esc"]);
  });
});
