// #10510: a duel's first paint downloads no Jlards shop/queue module. A duel draws none of their
// slots, and a Jlards game paints each slot's sized fallback until its chunk arrives, then the
// entry itself, moving no other row.

import { cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, PlayerView } from "@jackioh/shared";

import { PremoveContext, type PremoveBoard } from "../jlards/usePremoves.ts";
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
    expect(tray).toBeEmptyDOMElement();
    const toggle = screen.getByTestId(jlardsTestid.toggle);
    expect(toggle).toHaveClass("jl-shop-toggle");
    expect(toggle).toHaveAttribute("aria-hidden", "true");
    expect(toggle).toHaveStyle({ minHeight: "44px" });
    expect(toggle).toBeEmptyDOMElement();
    const strip = screen.getByTestId(jlardsTestid.premoves);
    expect(strip).toHaveClass("jl-premoves");
    expect(strip).toHaveAttribute("aria-hidden", "true");
    expect(strip).toBeEmptyDOMElement();
    // Each chunk arrives behind the same slot: the purse, the toggle, the strip and its marks.
    await waitFor(() => expect(screen.getByTestId("mana-you")).not.toHaveAttribute("aria-hidden"));
    expect(screen.getByTestId(jlardsTestid.valor("you"))).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId(jlardsTestid.toggle)).not.toHaveAttribute("aria-hidden"));
    expect(screen.getByTestId(jlardsTestid.toggle)).toHaveTextContent("Shop");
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
});
