// #10510: a duel's first paint downloads no Jlards shop/queue module. A duel draws none of their
// slots, and a Jlards game paints each slot's sized fallback until its chunk arrives, then the
// entry itself, moving no other row. The shop's button is the board's own from the first paint (#10802).

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, PlayerView } from "@jackioh/shared";

import { PremoveContext, type PremoveBoard } from "../jlards/usePremoves.ts";
import { shopSheetChunk } from "../jlards/jlardsChunks.ts";
import { MarksRetry, PurseSlot, ToggleSlot } from "../jlards/slots.tsx";
import { jlardsTestid } from "../jlards/testids.ts";
import { withCatalog } from "../test/board.tsx";
import { fullBoardView, jlardsView } from "../test/fixtures.ts";
import Board from "./Board.tsx";
import { testid } from "./contract.ts";

const dockedState = vi.hoisted(() => ({ docked: false }));
vi.mock("../jlards/useShopDocked.ts", () => ({ useShopDocked: () => dockedState.docked }));

afterEach(() => {
  cleanup();
  dockedState.docked = false;
});

/** A Jlards view, so every Jlards slot below is drawn. */
function jlardsBoardView(): PlayerView {
  return fullBoardView({ jlards: jlardsView() });
}

/** The queue board of a Jlards game on the other player's turn: queuing, with End turn marked. */
function queuingBoard(): PremoveBoard {
  return {
    queue: { moves: [], ran: 0, last: null, sent: null, since: 0, stop: null },
    queuing: true,
    marks: new Map([[testid.endTurn, [{ n: 1, label: "End turn" }]]]),
    short: () => false,
    onTakeBack: () => undefined,
    onClear: () => undefined,
  };
}

/** What sizes a slot: its words, and each box in it by tag, class and kind. The track's fill and marks lie out of flow. */
function sizeOf(slot: HTMLElement): { words: string | null; boxes: string[] } {
  const boxes = [...slot.querySelectorAll("*")].filter((box) => box.closest("svg") === null || box.tagName === "svg");
  return {
    words: slot.textContent,
    boxes: boxes.filter((box) => !box.matches(".jl-valor-fill, .jl-valor-mark")).map((box) => `${box.tagName} ${box.getAttribute("class") ?? ""} ${box.getAttribute("data-kind") ?? ""}`),
  };
}

function jlardsBoard(view: PlayerView): ReactElement {
  const market = { legal: [] as readonly ActionBody[], onAction: () => undefined };
  return withCatalog(
    <PremoveContext.Provider value={queuingBoard()}>
      <Board view={view} market={market} />
    </PremoveContext.Provider>,
  );
}

describe("#10510 the duel board loads no Jlards entry", () => {
  it("a duel draws the mana tray and none of the Jlards slots", () => {
    const { container } = render(withCatalog(<Board view={fullBoardView()} />));
    expect(screen.getByTestId("mana-you")).not.toHaveClass("jl-purse");
    expect(container.querySelector(".jl-purse")).toBeNull();
    expect(container.querySelector(".jl-dock")).toBeNull();
    expect(container.querySelector(".jl-shop-toggle")).toBeNull();
    expect(container.querySelector(".jl-premoves")).toBeNull();
    expect(container.querySelector(".jl-marks")).toBeNull();
    expect(screen.queryByTestId(jlardsTestid.shop)).toBeNull();
    expect(screen.queryByTestId(jlardsTestid.toggle)).toBeNull();
    expect(screen.queryByTestId(jlardsTestid.premoves)).toBeNull();
    expect(screen.getByTestId(testid.board)).not.toHaveAttribute("data-shop");
  });

  it("a sheet-mode Jlards game paints each slot's fallback, then each entry", async () => {
    // First Jlards render in this file, so every chunk still suspends: each slot shows its fallback.
    render(jlardsBoard(jlardsBoardView()));
    const tray = screen.getByTestId("mana-you");
    expect(tray).toHaveClass("mana", "jl-purse");
    expect(tray).toHaveAttribute("aria-hidden", "true");
    const purseSize = sizeOf(tray);
    // The shop's button is live at once, and its sheet is not drawn.
    const toggle = screen.getByTestId(jlardsTestid.toggle);
    expect(toggle).toHaveClass("jl-shop-toggle");
    expect(toggle).toBeEnabled();
    expect(toggle).not.toHaveAttribute("aria-hidden");
    expect(toggle).toHaveAccessibleName("Shop: 2 mana, 1 Buys");
    expect(screen.queryByTestId(jlardsTestid.shop)).toBeNull();
    const strip = screen.getByTestId(jlardsTestid.premoves);
    expect(strip).toHaveClass("jl-premoves");
    expect(strip).toHaveAttribute("aria-hidden", "true");
    expect(strip).toBeEmptyDOMElement();
    // Each chunk arrives behind the same slot: the purse, the strip and its marks.
    await waitFor(() => expect(screen.getByTestId("mana-you")).not.toHaveAttribute("aria-hidden"));
    expect(screen.getByTestId(jlardsTestid.valor("you"))).toBeInTheDocument();
    // The slot held the entry's own size: the same boxes and words, under the same rules (first-load.test.ts).
    expect(purseSize).toEqual(sizeOf(screen.getByTestId("mana-you")));
    await waitFor(() => expect(screen.getByTestId(jlardsTestid.premoveNote)).toBeInTheDocument());
    expect(screen.getByTestId(jlardsTestid.premoves)).not.toHaveAttribute("aria-hidden");
    expect(screen.getByTestId(jlardsTestid.premoveMark(1))).toBeInTheDocument();
  });

  it("a docked Jlards game paints the dock slot's fallback, then the shop", async () => {
    // The docked chunk is the only one this file has not loaded yet, so it still suspends.
    dockedState.docked = true;
    const { container } = render(jlardsBoard(jlardsBoardView()));
    const dock = container.querySelector(".jl-dock");
    expect(dock).not.toBeNull();
    expect(dock).toHaveAttribute("aria-hidden", "true");
    expect(dock).toBeEmptyDOMElement();
    await waitFor(() => expect(screen.getByTestId(jlardsTestid.shop)).toBeInTheDocument());
    expect(container.querySelector(".jl-dock")).not.toHaveAttribute("aria-hidden");
  });

  it("#10802 pressing the toggle twice before the sheet's code arrives leaves it closed", async () => {
    // No test before this one opens the sheet, so its chunk is still cold.
    render(jlardsBoard(jlardsBoardView()));
    const toggle = screen.getByTestId(jlardsTestid.toggle);
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(screen.queryByTestId(jlardsTestid.shop)).toBeNull();
    fireEvent.click(toggle);
    await act(async () => {
      await shopSheetChunk.load();
    });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByTestId(jlardsTestid.shop)).toBeNull();
  });

  it("a failed purse, toggle or mark asks again from its own slot", () => {
    const view = jlardsBoardView();
    const jlards = view.jlards;
    if (jlards === undefined) throw new Error("no Jlards view");
    const retry = vi.fn();
    const under = vi.fn();
    const failure = { busy: false, outdated: false, retry };
    render(
      <div onClick={under}>
        <PurseSlot view={view} jlards={jlards} side="you" failure={failure} />
        <ToggleSlot view={view} jlards={jlards} failure={failure} />
        <MarksRetry failure={failure} />
      </div>,
    );
    // The slot's words still hold its size, under the button.
    expect(screen.getByTestId("mana-you")).toHaveClass("jl-purse", "jl-slot");
    expect(screen.getByTestId("mana-you").querySelector(".jl-mana")).not.toBeNull();
    fireEvent.click(within(screen.getByTestId("mana-you")).getByRole("button"));
    fireEvent.click(screen.getByTestId(jlardsTestid.toggle));
    expect(under).toHaveBeenCalledTimes(2);
    const mark = screen.getByRole("button", { name: "Queued moves didn't load. Try again" });
    expect(mark).toHaveTextContent("!");
    fireEvent.click(mark);
    expect(retry).toHaveBeenCalledTimes(3);
    // The card or zone under the mark is not pressed.
    expect(under).toHaveBeenCalledTimes(2);
  });
});
