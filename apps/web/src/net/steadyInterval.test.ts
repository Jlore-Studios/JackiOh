// R8986000: the interval a hidden tab cannot slow, and its worker.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { fakeWorkers } from "../test/fakeWorker.ts";
import { must } from "../test/stubServer.ts";
import { steadyInterval } from "./steadyInterval.ts";
import type { SteadyOrder } from "./steadyInterval.worker.ts";

const PERIOD = 2_000;
const SLOW_PERIOD = 5_000;

/** Every wait a test starts, stopped after it: the helper's worker is shared by the module. */
const stops: (() => void)[] = [];

function start(run: () => void, everyMs: number = PERIOD): () => void {
  const stop = steadyInterval(run, everyMs);
  stops.push(stop);
  return stop;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  for (const stop of stops.splice(0)) stop();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("steadyInterval", () => {
  it("R8986000 waits share one worker, which starts with the first and ends with the last", () => {
    const made = fakeWorkers();
    expect(made, "nothing waits, so no worker").toHaveLength(0);
    const first = start(() => undefined);
    const second = start(() => undefined, SLOW_PERIOD);
    expect(made).toHaveLength(1);
    const worker = must(made[0], "the worker");
    expect(worker.url.href).toContain("steadyInterval.worker");
    expect(worker.options).toEqual({ type: "module" });
    expect([...worker.waits().values()]).toEqual([PERIOD, SLOW_PERIOD]);

    first();
    // A second stop of one wait does not count against the other.
    first();
    expect(worker.terminated).toBe(false);
    expect([...worker.waits().values()]).toEqual([SLOW_PERIOD]);
    second();
    expect(worker.terminated).toBe(true);

    start(() => undefined);
    expect(made).toHaveLength(2);
    expect(must(made[1], "a fresh worker").terminated).toBe(false);
  });

  it("R8986000 each wait runs on its own ticks, and a tick that lands after its stop runs nothing", () => {
    const made = fakeWorkers();
    const one = vi.fn();
    const two = vi.fn();
    const stopOne = start(one);
    start(two);
    const worker = must(made[0], "the worker");
    const [first, second] = [...worker.waits().keys()];

    worker.deliver(must(first, "the first id"));
    expect(one).toHaveBeenCalledTimes(1);
    expect(two).not.toHaveBeenCalled();
    worker.deliver(must(second, "the second id"));
    expect(two).toHaveBeenCalledTimes(1);

    stopOne();
    worker.deliver(must(first, "the first id"));
    expect(one).toHaveBeenCalledTimes(1);

    // The page's own timers tick nothing while the worker does.
    vi.advanceTimersByTime(PERIOD * 3);
    expect(two).toHaveBeenCalledTimes(1);
  });

  it("R8986000 with no Worker, or one that throws as it starts, a wait runs on setInterval", () => {
    const run = vi.fn();
    vi.stubGlobal("Worker", undefined);
    const stop = start(run);
    vi.advanceTimersByTime(PERIOD * 2);
    expect(run).toHaveBeenCalledTimes(2);
    stop();
    vi.advanceTimersByTime(PERIOD);
    expect(run).toHaveBeenCalledTimes(2);

    let tried = 0;
    vi.stubGlobal(
      "Worker",
      class {
        constructor() {
          tried += 1;
          throw new Error("refused");
        }
      },
    );
    const refused = vi.fn();
    const also = vi.fn();
    const stopRefused = start(refused);
    const stopAlso = start(also);
    expect(tried, "one refusal is enough while anything waits").toBe(1);
    vi.advanceTimersByTime(PERIOD);
    expect(refused).toHaveBeenCalledTimes(1);
    expect(also).toHaveBeenCalledTimes(1);
    stopRefused();
    stopAlso();
    vi.advanceTimersByTime(PERIOD);
    expect(refused).toHaveBeenCalledTimes(1);
  });

  it("R8986000 a worker that errors hands every live wait to setInterval at its own period", () => {
    const made = fakeWorkers();
    const quick = vi.fn();
    const slow = vi.fn();
    const stopQuick = start(quick);
    const stopSlow = start(slow, SLOW_PERIOD);
    const worker = must(made[0], "the worker");

    expect(worker.fail().defaultPrevented).toBe(true);
    expect(worker.terminated).toBe(true);
    vi.advanceTimersByTime(PERIOD);
    expect(quick).toHaveBeenCalledTimes(1);
    expect(slow).not.toHaveBeenCalled();
    vi.advanceTimersByTime(SLOW_PERIOD - PERIOD);
    expect(slow).toHaveBeenCalledTimes(1);

    // A wait added now takes the page's timer too, and a second error adds no second timer.
    const late = vi.fn();
    const stopLate = start(late);
    worker.fail();
    expect(made).toHaveLength(1);
    vi.advanceTimersByTime(PERIOD);
    expect(late).toHaveBeenCalledTimes(1);

    stopQuick();
    stopSlow();
    stopLate();
    expect(vi.getTimerCount()).toBe(0);

    // With nothing left waiting, the next wait tries a worker again.
    start(quick);
    expect(made).toHaveLength(2);
  });

  it("R8986000 the worker ticks each id at its period until it is stopped", async () => {
    const posted: number[] = [];
    const scope: { onmessage: ((event: { data: SteadyOrder }) => void) | null; postMessage(id: number): void } = {
      onmessage: null,
      postMessage: (id) => {
        posted.push(id);
      },
    };
    vi.stubGlobal("self", scope);
    await import("./steadyInterval.worker.ts");
    const tell = (order: SteadyOrder): void => must(scope.onmessage, "the worker listens")({ data: order });

    tell({ start: 1, everyMs: PERIOD });
    tell({ start: 2, everyMs: SLOW_PERIOD });
    vi.advanceTimersByTime(SLOW_PERIOD);
    expect(posted).toEqual([1, 1, 2]);
    tell({ stop: 1 });
    vi.advanceTimersByTime(SLOW_PERIOD);
    expect(posted).toEqual([1, 1, 2, 2]);
    tell({ stop: 2 });
    expect(vi.getTimerCount()).toBe(0);
  });
});
