// R3205000: the daily clock's tick (`useVisibleNow`). The daily-games list and a
// daily board say whose move it is and how long is left, refreshed every `DAILY_TICK_MS`; a hidden
// tab's tick draws nothing, and showing the tab draws the caught-up time at once (the board already
// re-reads on show, so the pause loses no update).

import { act, cleanup, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetVisibility, setVisibility } from "../test/setup.ts";
import { dailyConstants } from "../wasm/index.ts";
import { DAILY_TICK_MS } from "./config.ts";
import { useVisibleNow } from "../game/visibleNow.ts";
import { DailyClockPill } from "./DailyClockPill.tsx";
import { dailyTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetVisibility();
});

/** A clock pill whose move runs out `deadline` ms after the page's clock, through `useVisibleNow` as the board and list use it. */
function Pill({ deadline }: { deadline: number }): ReactElement {
  const now = useVisibleNow(DAILY_TICK_MS);
  return <DailyClockPill holds={[{ player: "p1", key: "turn:active", since: 0, deadline }]} seat="p1" now={now} />;
}

/** Let what a timer set off settle, inside `act`. */
async function advance(ms: number): Promise<void> {
  await act(async () => {
    vi.advanceTimersByTime(ms);
    for (let i = 0; i < 10; i += 1) await Promise.resolve();
  });
}

/** A deadline a minute past the hour boundary: "1h left" until one tick passes, "Under 1h left" after. */
function hourBoundary(): number {
  const { MS_PER_HOUR } = dailyConstants();
  return Date.now() + MS_PER_HOUR + 30_000;
}

describe("R3205000 the daily clock's tick", () => {
  it("R3205000 a visible tab's tick redraws the pill", async () => {
    vi.useFakeTimers();
    render(<Pill deadline={hourBoundary()} />);
    await advance(0);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · 1h left");
    await advance(DAILY_TICK_MS);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · Under 1h left");
  });

  it("R3205000 a hidden tab's minute tick updates the pill zero times", async () => {
    vi.useFakeTimers();
    render(<Pill deadline={hourBoundary()} />);
    await advance(0);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · 1h left");
    act(() => {
      setVisibility("hidden");
    });
    await advance(3 * DAILY_TICK_MS);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · 1h left");
  });

  it("R3205000 showing the tab draws the caught-up time at once", async () => {
    vi.useFakeTimers();
    render(<Pill deadline={hourBoundary()} />);
    await advance(0);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · 1h left");
    act(() => {
      setVisibility("hidden");
    });
    // Past the hour boundary while hidden: continuous ticking would read "Under 1h left" by now.
    await advance(3 * DAILY_TICK_MS);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · 1h left");
    act(() => {
      setVisibility("visible");
    });
    // The wake draws at once what continuous ticking would show, from `Date.now()`, with no further tick.
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · Under 1h left");
    await advance(DAILY_TICK_MS);
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · Under 1h left");
  });
});
