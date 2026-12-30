// R7203050: while a C+ #35 Rollback's N (and on the Radiant face its side) is chosen, each choice shows the
// board the engine says that play would leave (`modePreview`). The client draws the words it is given.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, PlayerView } from "@jackioh/shared";

import Prompt from "./Prompt.tsx";
import type { Interaction } from "./actions.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide } from "../test/fixtures.ts";

afterEach(cleanup);

const ROLLBACK = "classicplus-035";
const NS = ["1", "2", "3"];
const SIDES = ["your side", "your opponent's side", "both sides"];

function boardFor(modes: readonly string[]): string {
  return `Mr. Vanilla 1/1, ? | ${modes.join(" + ")}`;
}

function rollbackView(radiant: boolean, sets: readonly string[][]): PlayerView {
  const modePreview = sets.map((modes) => ({ modes, board: boardFor(modes) }));
  return baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: ROLLBACK, radiant, modePreview })] }) });
}

function playing(sets: readonly string[][]): Interaction {
  const candidates = sets.map((modes): ActionBody => ({ type: "play", instanceId: "h1", modes }));
  return { stage: "playing", instanceId: "h1", candidates, picked: {} };
}

describe("R7203050 Rollback's choices preview their boards", () => {
  it("R7203050 each N lists the board its play leaves, and a pick still sends just its N", () => {
    const sets = NS.map((n) => [n]);
    const onAction = vi.fn();
    render(withCatalog(<Prompt view={rollbackView(false, sets)} interaction={playing(sets)} onAction={onAction} />));
    for (const n of NS) expect(screen.getByTestId(`prompt-option-${n}`)).toHaveTextContent(boardFor([n]));
    fireEvent.click(screen.getByTestId("prompt-option-2"));
    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h1", modes: ["2"] });
  });

  it("R7203050 on the Radiant face the N and side chosen show the board they leave, and nothing before", () => {
    const sets = NS.flatMap((n) => SIDES.map((side) => [n, side]));
    render(withCatalog(<Prompt view={rollbackView(true, sets)} interaction={playing(sets)} onAction={vi.fn()} />));
    expect(screen.queryByTestId("prompt-board-preview")).toBeNull();
    fireEvent.click(screen.getByTestId("prompt-option-2"));
    expect(screen.queryByTestId("prompt-board-preview")).toBeNull();
    fireEvent.click(screen.getByTestId("prompt-option-your opponent's side"));
    expect(screen.getByTestId("prompt-board-preview")).toHaveTextContent(boardFor(["2", "your opponent's side"]));
    expect(screen.getByTestId("prompt-modal").querySelector(".prompt-board-note")).toBeNull();
  });

  it("R7203050 a card the engine gives no boards for keeps its number pad", () => {
    const sets = NS.map((n) => [n]);
    render(withCatalog(<Prompt view={rollbackView(false, [])} interaction={playing(sets)} onAction={vi.fn()} />));
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "number");
    expect(screen.queryByText(/Mr\. Vanilla/)).toBeNull();
  });

  it("R10100000 the board a choice leaves names its cards in the reader's language", async () => {
    try {
      await act(async () => {
        await setLocale("es");
      });
      const view = rollbackView(false, [["1"], ["2"]]);
      const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
      for (const preview of hand[0]?.modePreview ?? []) preview.board = "Big Felinor 3/10, ? | Tempo Timmy 3/3";
      render(withCatalog(<Prompt view={view} interaction={playing([["1"], ["2"]])} onAction={vi.fn()} />));
      expect(screen.getByTestId("prompt-option-1")).toHaveTextContent("Gran Felinor 3/10, ? | Tempo Timmy 3/3");
    } finally {
      resetLocaleForTests();
    }
  });
});
