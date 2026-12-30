// #7880: the board's fallback turn clock (hotseat or practice, where no live clock frame
// is mounted) renders through `formatClock`, so a stored `clockMs` slightly past the deadline
// clamps to zero seconds instead of showing a negative. `clockMs: null` still renders nothing
// (SPEC §10.8, presentation only; the match-clock ruling is R79, shared, no new ruling).
import { cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { baseView } from "../test/fixtures.ts";
import { renderBoard } from "../test/board.tsx";
import { formatClock } from "./Clock.tsx";

afterEach(() => {
  cleanup();
});

describe("Board fallback turn clock", () => {
  it.each([-500, 0, 500, 59_000])("clockMs %i renders exactly what formatClock returns", (clockMs) => {
    const container = renderBoard(baseView({ clockMs }));
    const node = container.querySelector(".turn-mechanism-clock");
    expect(node).not.toBeNull();
    expect(node?.textContent).toBe(formatClock(clockMs));
    expect(node?.textContent).not.toContain("-");
  });

  it("clockMs 65_000 renders 1:05", () => {
    const container = renderBoard(baseView({ clockMs: 65_000 }));
    expect(container.querySelector(".turn-mechanism-clock")?.textContent).toBe("1:05");
  });

  it("clockMs null renders nothing", () => {
    const container = renderBoard(baseView({ clockMs: null }));
    expect(container.querySelector(".turn-mechanism-clock")).toBeNull();
  });
});
