// R9689005: what a puzzle's goal still asks for, counted off the view.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import { fullBoardView } from "../test/fixtures.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import { GoalPlacard } from "./GoalPlacard.tsx";
import { puzzlesTestid } from "./testids.ts";

afterEach(cleanup);

/** The board with one enemy Unit in two lanes, as a GIGA one stands, and one card in the solver's backrow. */
function board(): PlayerView {
  const view = fullBoardView();
  const unit = view.opponent.units.find((held) => held !== null) ?? null;
  const trap = view.you.backrow.find((held) => held !== null) ?? null;
  return {
    ...view,
    you: { ...view.you, hero: { ...view.you.hero, health: 9 }, units: view.you.units.map(() => null), backrow: [trap, null, null, null, null] },
    opponent: {
      ...view.opponent,
      hero: { ...view.opponent.hero, health: 14 },
      units: [unit, unit, null, null, null],
      backrow: view.opponent.backrow.map(() => null),
    },
  };
}

const left = (): string => screen.getByTestId(puzzlesTestid.goalLeft).textContent;

describe("R9689005 the goal's placard", () => {
  it.each<[PuzzleGoal, string]>([
    [{ kind: "lethal" }, "14 Enemy Health"],
    [{ kind: "clearBoard" }, "1 Enemy Units left"],
    [{ kind: "clearAll" }, "2 Permanents left"],
    [{ kind: "reachHealth", n: 12 }, "9/12 Your Health"],
  ])("R9689005 %j says what is left", (goal, words) => {
    render(<GoalPlacard goal={goal} view={board()} />);
    expect(left()).toBe(words);
    expect(screen.getByTestId(puzzlesTestid.goal)).not.toHaveAttribute("data-met");
  });

  it.each<PuzzleGoal>([{ kind: "win" }, { kind: "mirror" }, { kind: "survive" }])("R9689005 %j has no count", (goal) => {
    render(<GoalPlacard goal={goal} view={board()} />);
    expect(screen.queryByTestId(puzzlesTestid.goalLeft)).toBeNull();
  });

  it("R9689005 a count that is reached is marked", () => {
    const view = board();
    const cleared = { ...view, opponent: { ...view.opponent, units: view.opponent.units.map(() => null) } };
    render(<GoalPlacard goal={{ kind: "clearBoard" }} view={cleared} />);
    expect(left()).toBe("0 Enemy Units left");
    expect(screen.getByTestId(puzzlesTestid.goal)).toHaveAttribute("data-met", "true");
  });
});
