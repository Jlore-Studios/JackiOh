// #9544: `setup.ts` stops the timers a test file leaves running, which would fire after its `window` is gone.
import { promisify } from "node:util";

import { describe, expect, it, vi } from "vitest";

import { stopTimers } from "./setup.ts";

describe("the timers a test file leaves running", () => {
  it("stops a timeout and an interval, so neither fires after the file", async () => {
    const late = vi.fn();
    setTimeout(late, 5);
    setInterval(late, 5);
    stopTimers();
    await new Promise((done) => setTimeout(done, 25));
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
