// #7836: `useSecondsUntil` reads a wait from the clock and asks for a re-render once a second and on every
// tab wake (`visibilitychange`, `pageshow`, `focus`). Once the deadline has passed it holds no interval and
// no wake listener: a finished wait costs a tab switch nothing. Time is vitest's fake clock.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useSecondsUntil } from "./cooldown.ts";

const START = Date.UTC(2026, 11, 16, 12, 0, 0);
const WAIT_SECONDS = 3;
const MS_PER_SECOND = 1000;
const DEADLINE = START + WAIT_SECONDS * MS_PER_SECOND;
const LONG_SLEEP_MS = 60 * MS_PER_SECOND;
const WAKE_EVENTS = ["visibilitychange", "pageshow", "focus"] as const;

type Target = Document | Window;

function targetOf(event: (typeof WAKE_EVENTS)[number]): Target {
  return event === "visibilitychange" ? document : window;
}

type Spies = {
  added: (event: string) => unknown[];
  removed: (event: string) => unknown[];
};

function spyOnListeners(): Spies {
  const docAdd = vi.spyOn(document, "addEventListener");
  const docRemove = vi.spyOn(document, "removeEventListener");
  const winAdd = vi.spyOn(window, "addEventListener");
  const winRemove = vi.spyOn(window, "removeEventListener");
  const handlers = (calls: unknown[][], event: string): unknown[] =>
    calls.filter((call) => call[0] === event).map((call) => call[1]);
  return {
    added: (event) => handlers([...docAdd.mock.calls, ...winAdd.mock.calls], event),
    removed: (event) => handlers([...docRemove.mock.calls, ...winRemove.mock.calls], event),
  };
}

function expectDetached(spies: Spies): void {
  for (const event of WAKE_EVENTS) {
    const added = spies.added(event);
    expect(added).toHaveLength(1);
    expect(spies.removed(event)).toContain(added[0]);
  }
  expect(vi.getTimerCount()).toBe(0);
}

function wakeAll(): void {
  act(() => {
    for (const event of WAKE_EVENTS) targetOf(event).dispatchEvent(new Event(event));
  });
}

describe("useSecondsUntil", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(START);
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it("a running countdown ticks every second and reads zero at the deadline", () => {
    const { result } = renderHook(() => useSecondsUntil(DEADLINE));
    const seen = [result.current];
    for (let second = 0; second < WAIT_SECONDS; second += 1) {
      act(() => {
        vi.advanceTimersByTime(MS_PER_SECOND);
      });
      seen.push(result.current);
    }
    expect(seen).toEqual([3, 2, 1, 0]);
  });

  it("a wake after a long sleep jumps to zero and detaches", () => {
    const spies = spyOnListeners();
    const { result } = renderHook(() => useSecondsUntil(DEADLINE));
    expect(result.current).toBe(WAIT_SECONDS);

    vi.setSystemTime(DEADLINE + LONG_SLEEP_MS);
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });

    expect(result.current).toBe(0);
    expectDetached(spies);
  });

  it("a wake before the deadline keeps the countdown live", () => {
    const spies = spyOnListeners();
    const { result } = renderHook(() => useSecondsUntil(DEADLINE));

    vi.setSystemTime(START + MS_PER_SECOND);
    wakeAll();

    expect(result.current).toBe(WAIT_SECONDS - 1);
    for (const event of WAKE_EVENTS) expect(spies.removed(event)).toHaveLength(0);
    expect(vi.getTimerCount()).toBe(1);

    act(() => {
      vi.advanceTimersByTime(MS_PER_SECOND);
    });
    expect(result.current).toBe(WAIT_SECONDS - 2);
  });

  it("after the deadline no interval is pending and no wake listener remains", () => {
    const spies = spyOnListeners();
    const { result } = renderHook(() => useSecondsUntil(DEADLINE));

    act(() => {
      vi.advanceTimersByTime(WAIT_SECONDS * MS_PER_SECOND);
    });

    expect(result.current).toBe(0);
    expectDetached(spies);
  });

  it("a post-deadline wake schedules nothing", () => {
    const spies = spyOnListeners();
    let renders = 0;
    const { result } = renderHook(() => {
      renders += 1;
      return useSecondsUntil(DEADLINE);
    });
    act(() => {
      vi.advanceTimersByTime(WAIT_SECONDS * MS_PER_SECOND);
    });
    const rendersAtDeadline = renders;
    const addCallsAtDeadline = WAKE_EVENTS.map((event) => spies.added(event).length);

    vi.setSystemTime(DEADLINE + LONG_SLEEP_MS);
    wakeAll();
    act(() => {
      vi.advanceTimersByTime(LONG_SLEEP_MS);
    });

    expect(result.current).toBe(0);
    expect(renders).toBe(rendersAtDeadline);
    expect(WAKE_EVENTS.map((event) => spies.added(event).length)).toEqual(addCallsAtDeadline);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("a null or already-passed deadline subscribes nothing", () => {
    const spies = spyOnListeners();
    const none = renderHook(() => useSecondsUntil(null));
    const passed = renderHook(() => useSecondsUntil(START - 1));

    expect(none.result.current).toBe(0);
    expect(passed.result.current).toBe(0);
    for (const event of WAKE_EVENTS) expect(spies.added(event)).toHaveLength(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("unmounting while running cleans up", () => {
    const spies = spyOnListeners();
    const { unmount } = renderHook(() => useSecondsUntil(DEADLINE));
    expect(vi.getTimerCount()).toBe(1);

    unmount();

    expectDetached(spies);
  });

  it("unmounting after the deadline does not throw", () => {
    const spies = spyOnListeners();
    const { unmount } = renderHook(() => useSecondsUntil(DEADLINE));
    act(() => {
      vi.advanceTimersByTime(WAIT_SECONDS * MS_PER_SECOND);
    });

    expect(() => {
      unmount();
    }).not.toThrow();
    expectDetached(spies);
  });
});
