// What a seat has in Jlore Jlards (#10376): its Valor against the goal, its Prophet, its Buys and a plain mana number.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import { animTestid } from "../game/animations.ts";
import { BADGE_BUBBLE_TESTID } from "../game/badgeBubble.tsx";
import Game from "../game/Game.tsx";
import { fullBoardView, jlardsView } from "../test/fixtures.ts";
import { withCatalog } from "../test/board.tsx";
import { purseChunk } from "./jlardsChunks.ts";
import { Purse } from "./Purse.tsx";
import { jlardsTestid } from "./testids.ts";

beforeAll(async () => {
  // #10510: the purse rides a lazy chunk; warmed once here, the board below draws synchronously,
  // exactly as if the import were static. Board.jlardsLazy.test.tsx pins the cold boundary itself.
  await purseChunk.load();
});

afterEach(cleanup);

describe("#10376 the seat's counters", () => {
  it("#10376 the Valor track names its value, the goal and the next Glory reward, and marks the thresholds reached", () => {
    const jlards = jlardsView();
    render(<Purse view={fullBoardView({ jlards })} jlards={jlards} side="you" />);
    const track = screen.getByRole("img", { name: "Valor 12 of 100. Next Glory reward at 30" });
    const marks = [...track.querySelectorAll(".jl-valor-mark")].map((mark) => mark.getAttribute("data-reached"));
    expect(marks).toEqual(["true", null, null]);
    expect(screen.getByTestId(jlardsTestid.prophet("you"))).toHaveTextContent("Prophet 1");
    expect(screen.getByTestId(jlardsTestid.buys("you"))).toHaveTextContent("Buys 1");
  });

  it("#10376 a tap on a count says what it is, for a player with no hover", () => {
    const jlards = jlardsView();
    render(<Purse view={fullBoardView({ jlards })} jlards={jlards} side="you" />);
    for (const [id, words] of [
      [jlardsTestid.valor("you"), "Valor 12 of 100. Next Glory reward at 30"],
      [jlardsTestid.prophet("you"), "Prophet buys from the Prophet Shop. Invoke gives it."],
      [jlardsTestid.buys("you"), "How many cards can still be bought this turn"],
    ] as const) {
      fireEvent.click(screen.getByTestId(id));
      expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent(words);
      fireEvent.click(screen.getByTestId(id));
    }
  });

  it("#10376 past the last threshold the track names no next reward, and its fill stops at the end", () => {
    const jlards = jlardsView({ you: { ...jlardsView().you, valor: 104 } });
    render(<Purse view={fullBoardView({ jlards })} jlards={jlards} side="you" />);
    const track = screen.getByRole("img", { name: "Valor 104 of 100" });
    expect(track.querySelector<HTMLElement>(".jl-valor-fill")?.style.inlineSize).toBe("100%");
  });

  it("R10807001 a level without Invoke and Glory shows no Prophet and no reward to come", () => {
    const { prophet: _, ...you } = jlardsView().you;
    const jlards = jlardsView({ complexity: 1, you, thresholds: [] });
    render(<Purse view={fullBoardView({ jlards })} jlards={jlards} side="you" />);
    expect(screen.queryByTestId(jlardsTestid.prophet("you"))).toBeNull();
    expect(screen.getByRole("img", { name: "Valor 12 of 100" })).toBeInTheDocument();
  });

  it("#10376 the board draws the counters on both seats with no crystals, and a duel's board draws neither", () => {
    const view = fullBoardView({ jlards: jlardsView() });
    const { container, unmount } = render(withCatalog(<Game view={view} legal={[]} onAction={() => undefined} />));
    for (const side of ["you", "opponent"] as const) expect(screen.getByTestId(jlardsTestid.valor(side))).toBeInTheDocument();
    expect(container.querySelector(".crystals")).toBeNull();
    expect(screen.getByTestId(animTestid.mana("you"))).toHaveAttribute("data-current", "2");
    unmount();
    const duel = render(withCatalog(<Game view={fullBoardView()} legal={[]} onAction={() => undefined} />));
    expect(screen.queryByTestId(jlardsTestid.valor("you"))).toBeNull();
    expect(screen.queryByTestId(jlardsTestid.toggle)).toBeNull();
    expect(duel.container.querySelector(".crystals")).not.toBeNull();
  });
});
