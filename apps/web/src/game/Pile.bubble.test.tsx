// #7414: a pile no tap can open still answers a tap with its words. The opponent's deck is
// never browsable (CLAUDE.md rule 7), and a pile whose cards have no face is no button
// (Pile.lazy.test.tsx): both keep their hover title's name, count and Fatigue line in a tap
// bubble (BadgeBubble, #6988) that lists no card. A pile that holds cards keeps its sheet.

import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { INSPECT_LIST_CARD, INSPECT_LIST_SHEET, closeInspect } from "../cards/index.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { renderBoard } from "../test/board.tsx";
import { fullBoardView } from "../test/fixtures.ts";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";

beforeEach(() => {
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  closeInspect();
  vi.unstubAllGlobals();
  __resetSettingsForTests();
});

describe("#7414 a pile no tap can open answers with a bubble", () => {
  it("#7414 tapping the opponent's deck shows its name and count in a bubble and lists no card", () => {
    // Bubble placement reads the viewport, so the tap lands at a phone width.
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 800);
    renderBoard(fullBoardView());
    const pile = screen.getByTestId("library-opponent");
    expect(pile).not.toHaveAttribute("data-browsable");
    expect(pile).not.toHaveAttribute("role");
    expect(pile).not.toHaveAttribute("tabindex");
    expect(pile).toHaveAttribute("data-tap-note", "true");

    fireEvent.click(pile);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Deck: 9 cards");
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.queryByTestId(INSPECT_LIST_CARD)).toBeNull();

    // A tap elsewhere dismisses it, as in badgeBubble.test.tsx.
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("#7414 tapping an empty deck that dealt fatigue shows its Fatigue line", () => {
    const view = fullBoardView();
    renderBoard({ ...view, you: { ...view.you, libraryCount: 0, fatigueCount: 7 } });
    const pile = screen.getByTestId("library-you");
    expect(pile).not.toHaveAttribute("data-browsable");
    expect(pile).toHaveAttribute("title", "Deck, Fatigue 7");

    fireEvent.click(pile);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(bubble).toHaveTextContent("Deck: 0 cards");
    expect(bubble).toHaveTextContent("Fatigue 7");
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    expect(screen.queryByTestId(INSPECT_LIST_CARD)).toBeNull();
  });

  it("#7414 an empty graveyard opens the bubble and a graveyard with a card still opens its sheet under its title", () => {
    const view = fullBoardView();
    renderBoard({ ...view, you: { ...view.you, graveyard: [] } });
    const empty = screen.getByTestId("graveyard-you");
    expect(empty).not.toHaveAttribute("data-browsable");
    expect(empty).not.toHaveAttribute("aria-label");

    fireEvent.click(empty);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Your graveyard: 0 cards");
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();

    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    const full = screen.getByTestId("graveyard-opponent");
    expect(full).toHaveAttribute("data-browsable", "true");
    fireEvent.click(full);
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toHaveAttribute("aria-label", "Opponent's graveyard");
  });

  it("#7414 the hover title is unchanged on both branches", () => {
    writeSettings({ hoverPreviews: false });
    const view = fullBoardView();
    renderBoard({ ...view, you: { ...view.you, graveyard: [] } });
    // A browsable pile's title is its name, and a pile no tap can open keeps the same words.
    expect(screen.getByTestId("graveyard-opponent")).toHaveAttribute("title", "Graveyard");
    expect(screen.getByTestId("graveyard-you")).toHaveAttribute("title", "Graveyard");
    expect(screen.getByTestId("library-opponent")).toHaveAttribute("title", "Deck");
    cleanup();

    renderBoard({ ...view, you: { ...view.you, libraryCount: 0, fatigueCount: 7 } });
    expect(screen.getByTestId("library-you")).toHaveAttribute("title", "Deck, Fatigue 7");
  });
});
