// Looking through a graveyard or an exile pile (Board.tsx `Pile`, cards/inspect/CardList.tsx). Both
// are public on both seats (§10.8: full `CardView` lists), so both seats' piles can be browsed. The
// viewer's own library can be browsed too, from the list without order its view carries (R310,
// R313); the opponent's library is a count and nothing else, outside a puzzle (R9689003).

import { CATALOG } from "@jackioh/cards";
import type { LibraryView, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  INSPECT_CLOSE,
  INSPECT_LIST_BACK,
  INSPECT_LIST_CARD,
  INSPECT_LIST_COUNT,
  INSPECT_LIST_DETAIL,
  INSPECT_LIST_HOVER,
  INSPECT_LIST_MORE,
  INSPECT_LIST_SHEET,
  closeInspect,
} from "../cards/index.ts";
import { GLOSSARY } from "../test/faceData.ts";
import { must } from "../test/stubServer.ts";
import { HOVER_DELAY_MS, LIST_PREVIEW_MAX, LONG_PRESS_MS } from "../cards/inspect/index.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { renderBoard } from "../test/board.tsx";
import { card, fullBoardView } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

function hover(element: HTMLElement): void {
  fireEvent.pointerEnter(element, { pointerType: "mouse" });
  act(() => {
    vi.advanceTimersByTime(HOVER_DELAY_MS);
  });
}

function names(root: HTMLElement): (string | null)[] {
  return within(root)
    .getAllByTestId(INSPECT_LIST_CARD)
    .map((element) => element.getAttribute("data-def-name"));
}

beforeEach(() => {
  vi.useFakeTimers();
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  closeInspect();
  vi.useRealTimers();
  __resetSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

describe("a pile that holds cards can be looked through", () => {
  it("graveyards and exile piles that hold cards are buttons; a library the view does not list and an empty pile are not", () => {
    renderBoard(fullBoardView());
    for (const id of ["graveyard-you", "exile-you", "graveyard-opponent"]) {
      const pile = screen.getByTestId(id);
      expect(pile, id).toHaveAttribute("data-browsable", "true");
      expect(pile, id).toHaveAttribute("role", "button");
      expect(pile, id).toHaveAttribute("tabindex", "0");
      expect(pile, id).toHaveAttribute("aria-haspopup", "dialog");
    }
    expect(screen.getByTestId("graveyard-you")).toHaveAttribute("aria-label", "Your graveyard: 2 cards. Show them");
    for (const id of ["library-you", "library-opponent", "exile-opponent"]) {
      const pile = screen.getByTestId(id);
      expect(pile, id).not.toHaveAttribute("data-browsable");
      expect(pile, id).not.toHaveAttribute("role");
      expect(pile, id).not.toHaveAttribute("tabindex");
    }
    // The counts the e2e specs read are where they were.
    expect(screen.getByTestId("graveyard-count-you")).toHaveTextContent("2");
  });

  it("a resting mouse shows the count and the faces, newest first, click-through; leaving hides it", () => {
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-you");
    fireEvent.pointerEnter(pile, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS - 1);
    });
    expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    const preview = screen.getByTestId(INSPECT_LIST_HOVER);
    expect(preview.style.pointerEvents).toBe("none");
    expect(preview).toHaveAttribute("aria-hidden", "true");
    expect(preview).toHaveTextContent("Your graveyard");
    expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveAttribute("data-count", "2");
    // The engine appends each card that lands in a pile, so the last is the newest.
    expect(names(preview)).toEqual([nameOf("core-005"), nameOf("core-003")]);
    fireEvent.pointerLeave(pile, { pointerType: "mouse" });
    expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
  });

  it(`the preview shows at most LIST_PREVIEW_MAX faces and says how many more there are`, () => {
    const view = fullBoardView();
    const graveyard = Array.from({ length: LIST_PREVIEW_MAX + 3 }, (_unused, at) =>
      card({ defId: `core-0${String(10 + at)}` }),
    );
    renderBoard({ ...view, you: { ...view.you, graveyard } });
    hover(screen.getByTestId("graveyard-you"));
    const preview = screen.getByTestId(INSPECT_LIST_HOVER);
    expect(within(preview).getAllByTestId(INSPECT_LIST_CARD)).toHaveLength(LIST_PREVIEW_MAX);
    expect(within(preview).getByTestId(INSPECT_LIST_MORE)).toHaveTextContent("3 more · tap to see them all");
    expect(names(preview)[0]).toBe(nameOf(`core-0${String(10 + LIST_PREVIEW_MAX + 2)}`));
  });

  it("R5815000 a window resize closes a pile's hover preview, and a click still opens the dialog", () => {
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-you");
    fireEvent.pointerEnter(pile, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    expect(screen.getByTestId(INSPECT_LIST_HOVER)).toBeInTheDocument();
    fireEvent(window, new Event("resize"));
    expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
    fireEvent.click(pile);
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toHaveAttribute("role", "dialog");
  });

  it("a click opens every card newest first in a dialog; a face opens large, and Back and Escape step out", () => {
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-you");
    pile.focus();
    fireEvent.click(pile);
    const sheet = screen.getByTestId(INSPECT_LIST_SHEET);
    expect(sheet).toHaveAttribute("role", "dialog");
    expect(sheet).toHaveAttribute("aria-modal", "true");
    expect(sheet).toHaveAttribute("aria-label", "Your graveyard");
    expect(within(sheet).getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent("2 cards");
    expect(names(sheet)).toEqual([nameOf("core-005"), nameOf("core-003")]);
    expect(screen.getByTestId(INSPECT_CLOSE)).toHaveFocus();

    const [newest] = within(sheet).getAllByTestId(INSPECT_LIST_CARD);
    if (newest === undefined) throw new Error("a face");
    fireEvent.click(newest);
    const detail = screen.getByTestId(INSPECT_LIST_DETAIL);
    expect(detail).toHaveTextContent(nameOf("core-005"));
    expect(screen.getByTestId(INSPECT_LIST_BACK)).toHaveFocus();

    fireEvent.click(screen.getByTestId(INSPECT_LIST_BACK));
    expect(screen.queryByTestId(INSPECT_LIST_DETAIL)).toBeNull();
    expect(within(screen.getByTestId(INSPECT_LIST_SHEET)).getAllByTestId(INSPECT_LIST_CARD)[0]).toHaveFocus();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(pile).toHaveFocus();
  });

  it("Enter or Space on the focused pile opens the dialog", () => {
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("exile-you");
    fireEvent.keyDown(pile, { key: "Enter" });
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toHaveTextContent(nameOf("core-007"));
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    fireEvent.keyDown(pile, { key: " " });
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toHaveAttribute("aria-label", "Your exile");
  });

  it("R2617000 a touch held on a pile shows its list preview while the finger is down, and the tap it ends with opens no dialog", () => {
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-opponent");
    fireEvent.pointerDown(pile, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(names(screen.getByTestId(INSPECT_LIST_HOVER))).toEqual([nameOf("core-009")]);
    fireEvent.pointerUp(pile, { pointerType: "touch", pointerId: 1 });
    expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
    fireEvent.click(pile);
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
  });

  it("R2617000 with hover previews off a touch hold opens the dialog once, and the tap it ends with opens no second one", () => {
    writeSettings({ hoverPreviews: false });
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-opponent");
    fireEvent.pointerDown(pile, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toHaveAttribute("aria-label", "Enemy graveyard");
    fireEvent.pointerUp(pile, { pointerType: "touch", pointerId: 1 });
    fireEvent.click(pile);
    expect(screen.getAllByTestId(INSPECT_LIST_SHEET)).toHaveLength(1);
    expect(names(screen.getByTestId(INSPECT_LIST_SHEET))).toEqual([nameOf("core-009")]);
  });

  it("with hover previews off there is no preview and the pile's label is its tooltip again; a click still opens it", () => {
    writeSettings({ hoverPreviews: false });
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-you");
    expect(pile).toHaveAttribute("title", "Graveyard");
    hover(pile);
    expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
    fireEvent.click(pile);
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toBeInTheDocument();
  });
});

describe("R313 your own library, without its order", () => {
  /** What the engine sends for the viewer's own library (R310): in its order, a count per face. */
  const LIBRARY: LibraryView = {
    cards: [
      { defId: "core-010", radiant: false, count: 1 },
      { defId: "core-090-1", radiant: true, count: 2 },
      { defId: "core-002", radiant: false, count: 1 },
    ],
    unknown: 3,
  };
  const TOTAL = 7;

  function withLibrary(library: LibraryView = LIBRARY): PlayerView {
    const view = fullBoardView();
    const count = library.cards.reduce((sum, entry) => sum + entry.count, 0) + library.unknown;
    return { ...view, you: { ...view.you, libraryCount: count, ownLibrary: library } };
  }

  it("R313 your library pile is a button when the view lists it, and the opponent's never is", () => {
    const view = withLibrary();
    // Even a view that wrongly carried a list for the opponent's library would open nothing.
    renderBoard({ ...view, opponent: { ...view.opponent, ownLibrary: LIBRARY } });
    const mine = screen.getByTestId("library-you");
    expect(mine).toHaveAttribute("data-browsable", "true");
    expect(mine).toHaveAttribute("role", "button");
    expect(mine).toHaveAttribute("tabindex", "0");
    expect(mine).toHaveAttribute("aria-label", `Your deck: ${String(TOTAL)} cards, order hidden. Show them`);
    const theirs = screen.getByTestId("library-opponent");
    expect(theirs).not.toHaveAttribute("data-browsable");
    expect(theirs).not.toHaveAttribute("role");
    expect(screen.getByTestId("library-count-you")).toHaveTextContent(String(TOTAL));
  });

  it("R313 a resting mouse shows the size and 'Order hidden', one face per entry with its count, and backs for unknown cards", () => {
    renderBoard(withLibrary());
    hover(screen.getByTestId("library-you"));
    const preview = screen.getByTestId(INSPECT_LIST_HOVER);
    expect(preview).toHaveTextContent("Your deck");
    expect(preview).toHaveTextContent("Order hidden");
    expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveAttribute("data-count", String(TOTAL));
    expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent(`${String(TOTAL)} cards`);
    expect(names(preview)).toEqual([nameOf("core-010"), nameOf("core-090-1"), nameOf("core-002"), ""]);
    const tiles = within(preview).getAllByTestId(INSPECT_LIST_CARD);
    expect(tiles.map((tile) => tile.getAttribute("data-count"))).toEqual(["1", "2", "1", "3"]);
    expect(tiles[1]).toHaveTextContent("×2");
    expect(tiles[0]).not.toHaveTextContent("×");
    const back = tiles[3];
    if (back === undefined) throw new Error("the back");
    expect(back).toHaveAttribute("data-unknown", "true");
    expect(back).toHaveTextContent("×3");
    // A back names nothing: its only text is its count.
    expect(back.textContent).toBe("×3");
  });

  it("R313 a click opens the list in a dialog; a face opens large, and a back opens nothing", () => {
    renderBoard(withLibrary());
    const pile = screen.getByTestId("library-you");
    pile.focus();
    fireEvent.click(pile);
    const sheet = screen.getByTestId(INSPECT_LIST_SHEET);
    expect(sheet).toHaveAttribute("aria-label", "Your deck");
    expect(within(sheet).getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent(`${String(TOTAL)} cards`);
    expect(sheet).toHaveTextContent("Order hidden");
    expect(sheet).not.toHaveTextContent("Newest first");

    const virus = within(sheet).getByRole("button", { name: `2 × ${nameOf("core-090-1")}: show it large` });
    const back = within(sheet).getByRole("img", { name: "3 × Unknown card" });
    expect(back.tagName).not.toBe("BUTTON");
    fireEvent.click(back);
    expect(screen.queryByTestId(INSPECT_LIST_DETAIL)).toBeNull();

    fireEvent.click(virus);
    expect(screen.getByTestId(INSPECT_LIST_DETAIL)).toHaveTextContent(nameOf("core-090-1"));
    fireEvent.click(screen.getByTestId(INSPECT_LIST_BACK));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(pile).toHaveFocus();
  });

  it("R313 R2617000 Enter on the focused library pile opens the dialog, and a touch hold shows its preview", () => {
    renderBoard(withLibrary());
    const pile = screen.getByTestId("library-you");
    fireEvent.keyDown(pile, { key: "Enter" });
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toHaveAttribute("aria-label", "Your deck");
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    fireEvent.pointerDown(pile, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.getByTestId(INSPECT_LIST_HOVER)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    fireEvent.pointerUp(pile, { pointerType: "touch", pointerId: 1 });
    expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
  });

  it("R313 an empty library opens nothing, and nor does a library the view does not list", () => {
    renderBoard(withLibrary({ cards: [], unknown: 0 }));
    expect(screen.getByTestId("library-you")).not.toHaveAttribute("data-browsable");
    cleanup();
    renderBoard(fullBoardView());
    expect(screen.getByTestId("library-you")).not.toHaveAttribute("data-browsable");
  });
});

describe("R9689003 a puzzle's two decks, in draw order", () => {
  it("R9689003 each side's deck opens as its cards, the next draw first, and says so", () => {
    const view = fullBoardView();
    const mine = [card({ defId: "core-010" }), card({ defId: "core-002" }), card({ defId: "core-010" })];
    const theirs = [card({ defId: "core-005" })];
    renderBoard({
      ...view,
      you: { ...view.you, libraryCount: mine.length, library: mine },
      opponent: { ...view.opponent, libraryCount: theirs.length, library: theirs },
    });
    fireEvent.click(screen.getByTestId("library-you"));
    const sheet = screen.getByTestId(INSPECT_LIST_SHEET);
    expect(sheet).toHaveAttribute("aria-label", "Your deck");
    expect(sheet).toHaveTextContent("Next draw first");
    expect(sheet).not.toHaveTextContent("Order hidden");
    // Each card by itself: two of one card are two draws.
    expect(names(sheet)).toEqual([nameOf("core-010"), nameOf("core-002"), nameOf("core-010")]);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    hover(screen.getByTestId("library-opponent"));
    const preview = screen.getByTestId(INSPECT_LIST_HOVER);
    expect(preview).toHaveTextContent("Enemy deck");
    expect(names(preview)).toEqual([nameOf("core-005")]);
  });
});

describe("R2098000 a pile dialog's opened face shows its terms' rules", () => {
  it("R2098000 a face opened in a pile's dialog makes its terms tab stops that show their rule, and Escape closes the rule first", () => {
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("graveyard-you");
    pile.focus();
    fireEvent.click(pile);
    const cards = within(screen.getByTestId(INSPECT_LIST_SHEET)).getAllByTestId(INSPECT_LIST_CARD);
    fireEvent.click(must(cards[1], "the pile's second card (core-003)"));
    const detail = screen.getByTestId(INSPECT_LIST_DETAIL);
    const term = must(
      detail.querySelector<HTMLElement>('.cf-term[data-term="Taunt"]'),
      "the opened face's Taunt term",
    );
    expect(term).toHaveAttribute("tabindex", "0");
    act(() => term.focus());
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip).toHaveTextContent(GLOSSARY.Taunt.rule);
    expect(term).toHaveAttribute("aria-describedby", tooltip.id);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toBeInTheDocument();
  });
});

describe("#6937 the pile lists' digits", () => {
  it("#6937 the pile label, count words, entry badge and more-line write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const view = fullBoardView();
      const graveyard = Array.from({ length: LIST_PREVIEW_MAX + 3 }, (_unused, at) =>
        card({ defId: `core-0${String(10 + at)}` }),
      );
      const library: LibraryView = {
        cards: [{ defId: "core-090-1", radiant: true, count: 2 }],
        unknown: 3,
      };
      renderBoard({ ...view, you: { ...view.you, graveyard, libraryCount: 5, ownLibrary: library } });
      const pile = screen.getByTestId("graveyard-you");
      expect(pile.closest("[aria-label]")?.getAttribute("aria-label")).toContain(
        `${arabicDigits(LIST_PREVIEW_MAX + 3)} cards`,
      );
      hover(pile);
      const preview = screen.getByTestId(INSPECT_LIST_HOVER);
      expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent(`${arabicDigits(LIST_PREVIEW_MAX + 3)} cards`);
      expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveAttribute("data-count", String(LIST_PREVIEW_MAX + 3));
      expect(within(preview).getByTestId(INSPECT_LIST_MORE)).toHaveTextContent(`${arabicDigits(3)} more · tap to see them all`);
      fireEvent.pointerLeave(pile, { pointerType: "mouse" });
      cleanup();
      closeInspect();

      renderBoard({ ...view, you: { ...view.you, libraryCount: 5, ownLibrary: library } });
      hover(screen.getByTestId("library-you"));
      const deck = screen.getByTestId(INSPECT_LIST_HOVER);
      const tiles = within(deck).getAllByTestId(INSPECT_LIST_CARD);
      expect(tiles[0]).toHaveAttribute("data-count", "2");
      expect(tiles[0]).toHaveTextContent(`×${arabicDigits(2)}`);
      expect(tiles[1]).toHaveTextContent(`×${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });
});
