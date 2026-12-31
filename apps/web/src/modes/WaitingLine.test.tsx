import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { WaitingIn } from "../net/liveGame.ts";
import { WAITING_LINE_MS, WaitingLine, waitingLines } from "./WaitingLine.tsx";

const QUEUES: readonly WaitingIn[] = ["bo1", "bo3", "random", "jlards", "battlegrounds"];

describe("R10049001 the wait's lines", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("R10049001 a queue's lines come one at a time, in order, and start over, hidden from a screen reader", () => {
    for (const mode of QUEUES) {
      const { container, unmount } = render(<WaitingLine mode={mode} />);
      const lines = waitingLines(mode);
      for (const line of [...lines, lines[0]]) {
        expect(container.querySelector("p"), mode).toHaveTextContent(line ?? "");
        expect(container.querySelector("p"), mode).toHaveAttribute("aria-hidden", "true");
        act(() => {
          vi.advanceTimersByTime(WAITING_LINE_MS);
        });
      }
      unmount();
    }
  });

  it("R10049001 no two queues share a line", () => {
    const all = QUEUES.flatMap((mode) => waitingLines(mode));
    expect(new Set(all).size).toBe(all.length);
  });
});
