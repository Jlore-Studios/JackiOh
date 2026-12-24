// R3838000: the Almanac's "Show card text" button prints every face's words, no full art, kept on the device and never
// in the Full-art cards setting (the Statistics page's is stats.test.tsx's). R3838001: on the Almanac a mouse resting on
// any card with words opens the hover preview with its whole text beside it. The layout is pretend
// (test/poolLayout.ts), so a test draws a screenful, not all ~1,500 cards (#8960): it searches for the card it
// needs, and only the check of every face draws them all. Card art is stubbed (#6162): no check reads it.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { faceText, printsText } from "../cards/CardFace.tsx";
import { isFullArtCard, wearsFullArt } from "../cards/fullArt.ts";
import { INSPECT_HOVER, closeInspect } from "../cards/index.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { INSPECT_EXTENDED } from "../cards/inspect/testids.ts";
import { faceModel } from "../cards/model.ts";
import { readCardSettings } from "../cards/settings.ts";
import { DEFAULT_FILTER, DEFAULT_SORT, almanacPool } from "../game/deckbuilder/filters.ts";
import { CARD_POOL, DB_SEARCH, poolCardId } from "../game/deckbuilder/testids.ts";
import { screenful, wholeGrid } from "../test/poolLayout.ts";
import { at } from "../test/stubServer.ts";
import AlmanacRoute from "./almanac.tsx";
import { currentCatalog } from "../game/currentCatalog.ts";
import { CARD_TEXT_KEY, cardTextTestid } from "./cardText.tsx";

vi.mock("../cards/art/CardArt.tsx", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../cards/art/CardArt.tsx")>()),
  CardArt: () => null,
}));

vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => {
  const { mockedPoolWindow } = await import("../test/poolLayout.ts");
  return mockedPoolWindow(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>());
});

/** The whole grid (about 1,500 faces) renders slowly under jsdom. */
const SLOW_GRID = { timeout: 30_000 } as const;

const SHOWN = almanacPool(currentCatalog(), DEFAULT_FILTER, DEFAULT_SORT);

function faceOf(id: string) {
  const def = currentCatalog().cards[id];
  if (def === undefined) throw new Error(`the catalog has no ${id}`);
  return faceModel({ defId: id, def, radiant: false });
}

/** A full-art card with words, which its face does not print. */
const FULL_ART_ID = SHOWN.find((id) => isFullArtCard(id) && printsText(faceOf(id)));
/** A card with no full art whose face prints its whole text: before R3838001 a mouse on it opened nothing. */
const PLAIN_ID = SHOWN.find((id) => !wearsFullArt(id) && printsText(faceOf(id)) && !faceText(faceOf(id), undefined, false).less);

function fullArtFaces(): number {
  return screen.getByTestId(CARD_POOL).querySelectorAll('.cf[data-full-art="true"]').length;
}

function search(id: string): void {
  fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: currentCatalog().cards[id]!.name } });
}

function mouse(): PointerEventInit {
  return { pointerType: "mouse", clientX: 40, clientY: 40, pointerId: 1, isPrimary: true, button: 0 };
}

beforeEach(() => {
  screenful();
  window.localStorage.clear();
  at("/almanac");
  // An account read that never answers: a screen that asked the server would sit on it.
  vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
});

afterEach(() => {
  act(() => closeInspect());
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("R3838000 the Almanac's Show card text button", SLOW_GRID, () => {
  // The button is pressed on a grid the search has narrowed.
  it("R3838000 pressing it prints a full-art face with its words and keeps the choice, and pressing it again undoes both", () => {
    expect(FULL_ART_ID).toBeDefined();
    render(<AlmanacRoute />);
    const toggle = screen.getByTestId(cardTextTestid.toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(toggle).toHaveTextContent("Show card text");
    expect(toggle.closest("header")).not.toBeNull();
    expect(fullArtFaces()).toBeGreaterThan(0);

    search(FULL_ART_ID!);
    const face = (): Element | null => screen.getByTestId(poolCardId(FULL_ART_ID!)).querySelector(".cf");
    expect(face()).toHaveAttribute("data-full-art", "true");

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(face()).not.toHaveAttribute("data-full-art");
    expect(fullArtFaces()).toBe(0);
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("1");
    expect(readCardSettings().fullArt).toBe(true);

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(face()).toHaveAttribute("data-full-art", "true");
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("0");
  });

  it("R3838000 a visit after it was left pressed opens pressed, every face in the grid with its words", () => {
    window.localStorage.setItem(CARD_TEXT_KEY, "1");
    wholeGrid();
    render(<AlmanacRoute />);
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(CARD_POOL).querySelectorAll(".cf")).toHaveLength(SHOWN.length);
    expect(fullArtFaces()).toBe(0);
    expect(readCardSettings().fullArt).toBe(true);
  });
});

describe("R3838001 the Almanac's hover text box", SLOW_GRID, () => {
  it("R3838001 a mouse resting on a grid card with words opens the preview with its whole text, full art or not", () => {
    expect(FULL_ART_ID).toBeDefined();
    expect(PLAIN_ID).toBeDefined();
    vi.useFakeTimers();
    render(<AlmanacRoute />);
    for (const id of [FULL_ART_ID!, PLAIN_ID!]) {
      search(id);
      const card = screen.getByTestId(poolCardId(id));
      fireEvent.pointerEnter(card, mouse());
      act(() => {
        vi.advanceTimersByTime(HOVER_DELAY_MS);
      });
      const preview = screen.getByTestId(INSPECT_HOVER);
      expect(within(preview).getByTestId(INSPECT_EXTENDED), id).toBeInTheDocument();
      fireEvent.pointerLeave(card, mouse());
      act(() => closeInspect());
    }
  });
});
