// #5136: a pile builds its list's faces only when the list is drawn. A long game's graveyards and exile
// piles hold dozens of cards, every face is a call into the face model, and the board renders many
// times a move (each animation step): building every pile's list on each render made long games slower
// with every card that died.
// #8626: opening a pile builds faces only for the rows shown: the hover preview faces at most its
// capped rows and the sheet faces only its mounted window rows, through the board's lazy pile source.

import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { closeInspect, INSPECT_LIST_CARD, INSPECT_LIST_COUNT, INSPECT_LIST_HOVER } from "../cards/index.ts";
import { HOVER_DELAY_MS, LIST_PREVIEW_MAX } from "../cards/inspect/index.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { renderBoard } from "../test/board.tsx";
import { card, fullBoardView } from "../test/fixtures.ts";
import { POOL_FIRST_CARDS, mountedAt } from "./deckbuilder/poolWindow.ts";
import type { PoolWindow } from "./deckbuilder/poolWindow.ts";
import { listedFace } from "./faces.ts";

vi.mock("./faces.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./faces.ts")>();
  return { ...actual, listedFace: vi.fn(actual.listedFace) };
});

// #8626: the sheet's window the pile face-count test opens under: the first rows, well under a
// 40-card pile, so the sheet proves it faces only mounted rows.
const WINDOW = vi.hoisted<PoolWindow>(() => ({ columns: 4, rowHeight: 200, firstRow: 0, lastRow: 2 }));

vi.mock("./deckbuilder/usePoolWindow.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./deckbuilder/usePoolWindow.ts")>();
  return { ...actual, usePoolWindow: vi.fn(() => WINDOW) };
});

const spy = vi.mocked(listedFace);

/** How many faces were built for the cards of `ids`. */
function facesBuiltFor(ids: ReadonlySet<string>): number {
  return spy.mock.calls.filter(([, , shown]) => ids.has(shown.instanceId)).length;
}

const PILE = 40;

beforeEach(() => {
  vi.useFakeTimers();
  __resetSettingsForTests();
  spy.mockClear();
});

afterEach(() => {
  cleanup();
  closeInspect();
  vi.useRealTimers();
  __resetSettingsForTests();
});

describe("#5136 a pile's list is built only when it is drawn", () => {
  it("a board with long graveyards and an exile pile builds no face for their cards until one is opened", () => {
    const view = fullBoardView();
    const graveyard = Array.from({ length: PILE }, () => card({ defId: "core-003" }));
    const theirs = Array.from({ length: PILE }, () => card({ defId: "core-005" }));
    const exile = Array.from({ length: PILE }, () => card({ defId: "core-009" }));
    const ids = new Set([...graveyard, ...theirs, ...exile].map((shown) => shown.instanceId));
    renderBoard({ ...view, you: { ...view.you, graveyard, exile }, opponent: { ...view.opponent, graveyard: theirs } });

    // Still browsable, and named with the whole count, without a face built.
    const pile = screen.getByTestId("graveyard-you");
    expect(pile).toHaveAttribute("data-browsable", "true");
    expect(pile).toHaveAttribute("aria-label", `Your graveyard: ${String(PILE)} cards. Show them`);
    expect(screen.getByTestId("exile-you")).toHaveAttribute("data-browsable", "true");
    expect(screen.getByTestId("graveyard-opponent")).toHaveAttribute("data-browsable", "true");
    expect(facesBuiltFor(ids)).toBe(0);

    // Opening one pile's preview builds at most the preview-max faces, and no other pile's.
    fireEvent.pointerEnter(pile, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    const yours = new Set(graveyard.map((shown) => shown.instanceId));
    expect(facesBuiltFor(yours)).toBeGreaterThan(0);
    expect(facesBuiltFor(yours)).toBeLessThanOrEqual(LIST_PREVIEW_MAX);
    expect(facesBuiltFor(new Set([...theirs, ...exile].map((shown) => shown.instanceId)))).toBe(0);
  });

  it("a pile whose cards have no face (the sentinel) is no button, as it was when its list was built to tell", () => {
    const view = fullBoardView();
    renderBoard({ ...view, you: { ...view.you, exile: [card({ defId: "hidden" }), card({ defId: "" })] } });
    expect(screen.getByTestId("exile-you")).not.toHaveAttribute("data-browsable");
  });
});

describe("#8626 opening a pile faces only the rows it shows", () => {
  it("a 40-card pile preview builds at most LIST_PREVIEW_MAX faces while its count still reads 40", () => {
    const view = fullBoardView();
    const graveyard = Array.from({ length: PILE }, () => card({ defId: "core-003" }));
    renderBoard({ ...view, you: { ...view.you, graveyard } });

    const pile = screen.getByTestId("graveyard-you");
    fireEvent.pointerEnter(pile, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    const yours = new Set(graveyard.map((shown) => shown.instanceId));
    expect(facesBuiltFor(yours)).toBeGreaterThan(0);
    expect(facesBuiltFor(yours)).toBeLessThanOrEqual(LIST_PREVIEW_MAX);
    const preview = screen.getByTestId(INSPECT_LIST_HOVER);
    expect(within(preview).getAllByTestId(INSPECT_LIST_CARD)).toHaveLength(LIST_PREVIEW_MAX);
    expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveAttribute("data-count", String(PILE));
    expect(within(preview).getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent(`${String(PILE)} cards`);
  });

  it("a 40-card pile sheet builds only mounted-row faces while its header still counts 40", () => {
    const view = fullBoardView();
    const graveyard = Array.from({ length: PILE }, () => card({ defId: "core-003" }));
    renderBoard({ ...view, you: { ...view.you, graveyard } });

    fireEvent.click(screen.getByTestId("graveyard-you"));
    const yours = new Set(graveyard.map((shown) => shown.instanceId));
    const mounted = mountedAt(WINDOW, PILE, -1, POOL_FIRST_CARDS);
    expect(facesBuiltFor(yours)).toBeGreaterThan(0);
    expect(facesBuiltFor(yours)).toBeLessThanOrEqual(mounted.length);
    expect(mounted.length).toBeLessThan(PILE);
    expect(screen.getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent(`${String(PILE)} cards`);
    expect(screen.getAllByTestId(INSPECT_LIST_CARD)).toHaveLength(mounted.length);
  });
});
