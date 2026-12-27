// #9544: `setup.ts` stops the timers a test file leaves running, which would fire after its `window` is gone.
import { promisify } from "node:util";

import { describe, expect, it, vi } from "vitest";

import { stopTimers } from "./setup.ts";

describe("the timers a test file leaves running", () => {
  it("stops a timeout and an interval, so neither fires after the file", async () => {
    const late = vi.fn();
    setTimeout(late, 0);
    setInterval(late, 0);
    stopTimers();
    // Node fires timers of one delay in the order they were set, so this one is past both.
    await new Promise((done) => setTimeout(done, 0));
    expect(late).not.toHaveBeenCalled();
  });

  it("leaves a running timer to the test that waits for it", async () => {
    const fired = vi.fn();
    setTimeout(fired, 1);
    await vi.waitFor(() => expect(fired).toHaveBeenCalledTimes(1));
    expect(await promisify(setTimeout)(1, "kept")).toBe("kept");
  });

  it("gives way to fake timers and comes back after them", () => {
    const real = globalThis.setTimeout;
    vi.useFakeTimers();
    const fired = vi.fn();
    setTimeout(fired, 60_000);
    vi.advanceTimersByTime(60_000);
    vi.useRealTimers();
    expect(fired).toHaveBeenCalledTimes(1);
    expect(globalThis.setTimeout).toBe(real);
  });
});
