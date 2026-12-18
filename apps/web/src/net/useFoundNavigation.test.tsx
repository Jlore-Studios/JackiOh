// #8041: the one delayed match-found navigation (`useFoundNavigation.ts`): it fires once at the
// shared delay, never from an unmounted screen, and a second target supersedes the first.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MATCH_FOUND_NAV_DELAY_MS } from "@jackioh/server-config";

import { navigate } from "./navigate.ts";
import { useFoundNavigation } from "./useFoundNavigation.ts";

vi.mock("./navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

function renderTarget(onArrive: () => void = (): void => undefined): {
  rerender: (target: string | null) => void;
  unmount: () => void;
} {
  const rendered = renderHook(({ target }: { target: string | null }) => useFoundNavigation(target, onArrive), {
    initialProps: { target: null as string | null },
  });
  return {
    rerender: (target: string | null): void => {
      rendered.rerender({ target });
    },
    unmount: (): void => {
      rendered.unmount();
    },
  };
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

beforeEach(() => {
  vi.mocked(navigate).mockReset();
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("useFoundNavigation", () => {
  it("fires the single navigation at MATCH_FOUND_NAV_DELAY_MS, after its arrival work", () => {
    const onArrive = vi.fn();
    const { rerender } = renderTarget(onArrive);
    rerender("/match/m-9");

    advance(MATCH_FOUND_NAV_DELAY_MS - 1);
    expect(navigate).not.toHaveBeenCalled();
    expect(onArrive).not.toHaveBeenCalled();

    advance(1);
    expect(onArrive).toHaveBeenCalledTimes(1);
    expect(navigate).toHaveBeenCalledTimes(1);
    expect(navigate).toHaveBeenCalledWith("/match/m-9");
    expect(onArrive.mock.invocationCallOrder[0]).toBeLessThan(
      vi.mocked(navigate).mock.invocationCallOrder[0] ?? Number.NaN,
    );

    // One target is one move: the timer does not repeat.
    advance(MATCH_FOUND_NAV_DELAY_MS * 3);
    expect(navigate).toHaveBeenCalledTimes(1);
    expect(onArrive).toHaveBeenCalledTimes(1);
  });

  it("cleanup on unmount navigates nowhere", () => {
    const onArrive = vi.fn();
    const { rerender, unmount } = renderTarget(onArrive);
    rerender("/match/m-9");

    unmount();
    advance(MATCH_FOUND_NAV_DELAY_MS * 2);
    expect(navigate).not.toHaveBeenCalled();
    expect(onArrive).not.toHaveBeenCalled();
  });

  it("clearing the target before the beat navigates nowhere", () => {
    const { rerender } = renderTarget();
    rerender("/match/m-9");
    advance(MATCH_FOUND_NAV_DELAY_MS - 1);

    rerender(null);
    advance(MATCH_FOUND_NAV_DELAY_MS * 2);
    expect(navigate).not.toHaveBeenCalled();
  });

  it("a second target supersedes the first", () => {
    const { rerender } = renderTarget();
    rerender("/match/m-1");
    advance(MATCH_FOUND_NAV_DELAY_MS - 1);

    rerender("/match/m-2");
    advance(MATCH_FOUND_NAV_DELAY_MS - 1);
    expect(navigate).not.toHaveBeenCalled();
    advance(1);
    expect(navigate).toHaveBeenCalledTimes(1);
    expect(navigate).toHaveBeenCalledWith("/match/m-2");
  });
});
