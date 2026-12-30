// R8519000, R8519002, R8519003: the board's outlines of a cause and its targets, and a merged run's count.

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { legibilityBatch, playBatch } from "../test/legibilityClip.ts";
import type { AnimationEntry } from "./animations.ts";
import CauseMarks, { CAUSE_ATTR, CAUSE_COUNT_TESTID } from "./CauseMarks.tsx";
import { CAUSE_FLOOR_MS } from "./causes.ts";

const SCENARIOS = ["joggs-box", "death-chain", "worst-2"] as const;

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

/** Every element an entry's marks may name, on the page as the board draws them. */
function layOut(entries: readonly AnimationEntry[]): void {
  const ids = new Set(entries.flatMap((entry) => (entry.cause === undefined ? [] : [...entry.cause.targets, ...(entry.cause.at === null ? [] : [entry.cause.at])])));
  for (const id of ids) {
    const element = document.createElement("div");
    element.setAttribute("data-testid", id);
    document.body.appendChild(element);
  }
}

const marked = (as: string): string[] => [...document.querySelectorAll(`[${CAUSE_ATTR}="${as}"]`)].map((element) => element.getAttribute("data-testid") ?? "");

describe("R8519003 the marks", () => {
  it.each(SCENARIOS)("R8519003 with effects Off the source and its targets are marked: %s", (name) => {
    for (const opts of [{ intensity: "off" as const }, { reduced: true }]) {
      const { entries } = playBatch(legibilityBatch(name), opts);
      const beats = entries.filter((entry) => entry.beat !== undefined);
      expect(beats.length).toBeGreaterThan(0);
      layOut(entries);
      const { rerender, unmount } = render(<CauseMarks entry={null} />);
      for (const entry of entries) {
        rerender(<CauseMarks entry={entry} />);
        const { cause } = entry;
        expect(marked("source"), entry.type).toEqual(cause === undefined || cause.at === null ? [] : [cause.at]);
        expect(new Set(marked("target")), entry.type).toEqual(new Set(cause?.targets ?? []));
      }
      for (const beat of beats) expect(beat.durationMs).toBeGreaterThan(0);
      expect(beats.filter((beat) => beat.cast !== undefined).every((beat) => beat.durationMs >= CAUSE_FLOOR_MS)).toBe(true);
      unmount();
      expect(marked("source").concat(marked("target")), "nothing stays marked").toEqual([]);
      document.body.innerHTML = "";
    }
  });

  it("R8519002 a merged run says how many it reached and what each took", () => {
    const [base] = playBatch(legibilityBatch("death-chain")).entries.filter((entry) => entry.cause !== undefined);
    if (base === undefined) throw new Error("a caused entry");
    const { rerender } = render(<CauseMarks entry={{ ...base, merged: { count: 6, amount: 2, tone: "damage" } }} />);
    expect(screen.getByTestId(CAUSE_COUNT_TESTID)).toHaveTextContent("×6, 2 damage each");
    act(() => rerender(<CauseMarks entry={{ ...base, merged: { count: 4, amount: 3, tone: "heal" } }} />));
    expect(screen.getByTestId(CAUSE_COUNT_TESTID)).toHaveTextContent("×4, 3 healing each");
    act(() => rerender(<CauseMarks entry={{ ...base, merged: { count: 5, amount: null, tone: null } }} />));
    expect(screen.getByTestId(CAUSE_COUNT_TESTID)).toHaveTextContent("×5");
    act(() => rerender(<CauseMarks entry={null} />));
    expect(screen.queryByTestId(CAUSE_COUNT_TESTID)).toBeNull();
  });
});
