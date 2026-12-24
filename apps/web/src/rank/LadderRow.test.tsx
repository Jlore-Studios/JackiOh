// `LadderRow` (#8997): the row `/leaderboard` and `/arena` share. It draws what it is given, in cells.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { LadderRow } from "./LadderRow.tsx";

afterEach(() => {
  cleanup();
});

const cell = (row: HTMLElement, name: string): Element | null => row.querySelector(`.ladder-row__${name}`);

describe("LadderRow", () => {
  it("#8997 a row draws its place, name, badge, note and figure in cells of their own, and leaves out the ones it is not given", () => {
    render(
      <ol className="ladder">
        <LadderRow testId="full" place="1" name="GrapeBot" badge="Automated" note="Lena#7" figure={["Division III", "2 pips"]} />
        <LadderRow testId="bare" place="2" name="Max" />
      </ol>,
    );

    const full = screen.getByTestId("full");
    expect(full.tagName).toBe("LI");
    expect(cell(full, "place")?.textContent).toBe("1");
    expect(cell(full, "name")?.textContent).toBe("GrapeBot");
    expect(cell(full, "badge")?.textContent).toBe("Automated");
    expect(cell(full, "note")?.textContent).toBe("Lena#7");
    expect([...full.querySelectorAll(".ladder-row__part")].map((part) => part.textContent)).toEqual(["Division III", "·2 pips"]);
    // The separator is drawing, not words.
    expect(full.querySelectorAll(".ladder-row__sep")).toHaveLength(1);
    expect(cell(full, "sep")).toHaveAttribute("aria-hidden", "true");
    expect(cell(full, "you")).toBeNull();

    const bare = screen.getByTestId("bare");
    expect(bare.textContent).toBe("2Max");
    for (const name of ["badge", "note", "figure", "you"]) expect(cell(bare, name)).toBeNull();
  });

  it("#8997 your row is marked and says (you)", () => {
    render(
      <ul className="ladder">
        <LadderRow testId="mine" place="1" name="Max" you />
        <LadderRow testId="theirs" place="2" name="Lena" />
      </ul>,
    );

    const mine = screen.getByTestId("mine");
    expect(mine).toHaveAttribute("data-you", "you");
    expect(cell(mine, "you")?.textContent).toBe("(you)");
    expect(screen.getByTestId("theirs")).not.toHaveAttribute("data-you");
    expect(screen.getByTestId("theirs").textContent).not.toContain("(you)");
  });
});
