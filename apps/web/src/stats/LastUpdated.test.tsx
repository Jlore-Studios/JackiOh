// R5481000: /stats' header chip "Last updated {hours} hours ago" (stats/LastUpdated.tsx).

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { StatsLoading } from "../net/api.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { STATS_LAST_UPDATED_IDLE_ASKS, STATS_LOADING_POLL_MS, STATS_MS_PER_HOUR } from "./config.ts";
import { LastUpdated, lastUpdatedHours } from "./LastUpdated.tsx";
import { statsTestid } from "./testids.ts";

/** What the server answers `loadedAgoMs` ms after its load finished, no load under way. */
function aged(loadedAgoMs: number | null, loading = false): StatsLoading {
  return { loading, step: loading ? 2 : 0, steps: 3, elapsedMs: loading ? 40_000 : 0, expectedMs: 62_000, loadedAgoMs };
}

/** Two and a half hours less a little: 2.44 hours, which reads 2.4. */
const TWO_POINT_FOUR_FOUR_HOURS_MS = 8_784_000;

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  resetVisibility();
});

/** Answers the route with `answers` in turn, the last again and again; returns the stub. */
function serve(...answers: StatsLoading[]): ReturnType<typeof vi.fn> {
  let asked = 0;
  const fetchStub = vi.fn(() => {
    const answer = answers[Math.min(asked, answers.length - 1)];
    asked += 1;
    return Promise.resolve(new Response(JSON.stringify(answer), { status: 200 }));
  });
  vi.stubGlobal("fetch", fetchStub);
  return fetchStub;
}

async function wait(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

describe("R5481000 the header's last-updated chip", () => {
  it("R5481000 the hours are written to one decimal place", () => {
    expect(lastUpdatedHours(TWO_POINT_FOUR_FOUR_HOURS_MS)).toBe("2.4");
    expect(lastUpdatedHours(360_000)).toBe("0.1");
    expect(lastUpdatedHours(0)).toBe("0.0");
  });

  it("R5481000 the chip reads Last updated 2.4 hours ago for an answer of 2.44 hours", async () => {
    vi.useFakeTimers();
    serve(aged(TWO_POINT_FOUR_FOUR_HOURS_MS));
    render(<LastUpdated />);
    await wait(0);
    const chip = screen.getByTestId(statsTestid.lastUpdated);
    expect(chip).toHaveTextContent(/^Last updated 2\.4 hours ago$/u);
    expect(chip).toHaveClass("stats-current-patch");
  });

  it("R5481000 just after a load it reads 0.1 hours ago", async () => {
    vi.useFakeTimers();
    serve(aged(360_000));
    render(<LastUpdated />);
    await wait(0);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent(/^Last updated 0\.1 hours ago$/u);
  });

  it("R5481000 the chip is hidden with no load yet, and while a load runs", async () => {
    vi.useFakeTimers();
    serve(aged(null));
    const first = render(<LastUpdated />);
    await wait(0);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
    first.unmount();

    serve(aged(TWO_POINT_FOUR_FOUR_HOURS_MS, true));
    render(<LastUpdated />);
    await wait(0);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
  });

  it("R5481000 it asks again until an age arrives, then stops", async () => {
    vi.useFakeTimers();
    const asked = serve(aged(null), aged(TWO_POINT_FOUR_FOUR_HOURS_MS));
    render(<LastUpdated />);
    await wait(0);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
    expect(asked).toHaveBeenCalledTimes(1);

    await wait(STATS_LOADING_POLL_MS);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 2.4 hours ago");
    expect(asked).toHaveBeenCalledTimes(2);

    await wait(STATS_MS_PER_HOUR);
    expect(asked).toHaveBeenCalledTimes(2);
  });

  it("R5481000 a server that never loads is asked a bounded number of times", async () => {
    vi.useFakeTimers();
    const asked = serve(aged(null));
    render(<LastUpdated />);
    await wait(STATS_LOADING_POLL_MS * STATS_LAST_UPDATED_IDLE_ASKS * 2);
    expect(asked).toHaveBeenCalledTimes(STATS_LAST_UPDATED_IDLE_ASKS);
    await wait(STATS_MS_PER_HOUR);
    expect(asked).toHaveBeenCalledTimes(STATS_LAST_UPDATED_IDLE_ASKS);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
  });

  it("R5481000 a load that runs is waited out however long it takes", async () => {
    vi.useFakeTimers();
    const asked = serve(aged(null, true));
    render(<LastUpdated />);
    await wait(STATS_LOADING_POLL_MS * STATS_LAST_UPDATED_IDLE_ASKS * 3);
    expect(asked.mock.calls.length).toBeGreaterThan(STATS_LAST_UPDATED_IDLE_ASKS);
  });

  it("R5481000 left open, the hours advance without a new request", async () => {
    vi.useFakeTimers();
    const asked = serve(aged(TWO_POINT_FOUR_FOUR_HOURS_MS));
    render(<LastUpdated />);
    await wait(0);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 2.4 hours ago");

    await wait(STATS_MS_PER_HOUR);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 3.4 hours ago");
    expect(asked).toHaveBeenCalledTimes(1);
  });

  it("R5481000 the hours come from the server's age, whatever the client's clock", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("1999-01-01T00:00:00Z"));
    serve(aged(TWO_POINT_FOUR_FOUR_HOURS_MS));
    render(<LastUpdated />);
    await wait(0);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 2.4 hours ago");
  });

  it("R5481000 R3205000 a hidden tab sends no asks; showing it reads once at once and the pace starts over", async () => {
    vi.useFakeTimers();
    const asked = serve(aged(null));
    render(<LastUpdated />);
    await wait(0);
    expect(asked).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
    act(() => {
      setVisibility("hidden");
    });
    await wait(5 * STATS_LOADING_POLL_MS);
    expect(asked).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
    act(() => {
      setVisibility("visible");
    });
    await wait(0);
    expect(asked).toHaveBeenCalledTimes(2);
    await wait(STATS_LOADING_POLL_MS - 1);
    expect(asked).toHaveBeenCalledTimes(2);
    await wait(1);
    expect(asked).toHaveBeenCalledTimes(3);
  });

  it("R5481000 R3205000 a hidden tab's hours stand still and show the caught-up hours at once on show", async () => {
    vi.useFakeTimers();
    serve(aged(TWO_POINT_FOUR_FOUR_HOURS_MS));
    render(<LastUpdated />);
    await wait(0);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 2.4 hours ago");
    act(() => {
      setVisibility("hidden");
    });
    await wait(STATS_MS_PER_HOUR);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 2.4 hours ago");
    act(() => {
      setVisibility("visible");
    });
    await wait(0);
    // What continuous ticking would show, from the server's age and `Date.now()`.
    expect(screen.getByTestId(statsTestid.lastUpdated)).toHaveTextContent("Last updated 3.4 hours ago");
  });

  it("R5481000 a failed ask is tried again later", async () => {
    vi.useFakeTimers();
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(() => {
        asked += 1;
        return asked === 1
          ? Promise.reject(new TypeError("offline"))
          : Promise.resolve(new Response(JSON.stringify(aged(360_000)), { status: 200 }));
      }),
    );
    render(<LastUpdated />);
    await wait(0);
    expect(screen.queryByTestId(statsTestid.lastUpdated)).toBeNull();
    await wait(STATS_MS_PER_HOUR);
    expect(screen.getByTestId(statsTestid.lastUpdated)).toBeInTheDocument();
  });
});
