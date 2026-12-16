// R5449000: the Win % rates behind the deck builder's and the Almanac's sort (both use this hook) ask again
// while the server loads the card statistics, and say failed in every other case.

import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { StatsLoading } from "../../net/api.ts";
import { clearReadCache } from "../../net/readCache.ts";
import type { SortKey } from "./filters.ts";
import { useCardWinRates } from "./useCardWinRates.ts";

const AT_REST: StatsLoading = { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: null, loadedAgoMs: null };
const LOADING: StatsLoading = { loading: true, step: 2, steps: 3, elapsedMs: 40_000, expectedMs: null, loadedAgoMs: null };

const OK = (): Promise<Response> =>
  Promise.resolve(new Response(JSON.stringify({ cards: [{ id: "x-04", winRate: 0.7, hasEnoughGames: true }] }), { status: 200 }));
const UNREACHABLE = (): Promise<Response> => Promise.reject(new TypeError("Failed to fetch"));
const SERVER_ERROR = (): Promise<Response> => Promise.resolve(new Response("{}", { status: 500 }));

/** Stubs `fetch`: the nth card-statistics read gets the nth answer (the last from then on); the loading probe
 *  answers `probe`, or fails when it is `"fails"`, once `gate` (if any) opens. Returns the two read counts. */
function stubRoutes(
  probe: StatsLoading | "fails",
  answers: (() => Promise<Response>)[],
  gate?: Promise<void>,
): { asked: () => number; probed: () => number } {
  let asked = 0;
  let probed = 0;
  vi.stubGlobal(
    "fetch",
    vi.fn((input: RequestInfo | URL) => {
      const url = new URL(String(input), window.location.origin);
      if (url.pathname === "/api/stats/loading") {
        probed += 1;
        const answer = (): Promise<Response> =>
          probe === "fails"
            ? Promise.reject(new TypeError("Failed to fetch"))
            : Promise.resolve(new Response(JSON.stringify(probe), { status: 200 }));
        return gate === undefined ? answer() : gate.then(answer);
      }
      if (url.pathname !== "/api/stats/cards") return new Promise<Response>(() => {});
      const answer = answers[Math.min(asked, answers.length - 1)];
      asked += 1;
      return answer === undefined ? new Promise<Response>(() => {}) : answer();
    }),
  );
  return { asked: () => asked, probed: () => probed };
}

function mountHook(): ReturnType<typeof renderHook<ReturnType<typeof useCardWinRates>, { key: SortKey }>> {
  return renderHook(({ key }) => useCardWinRates(key), { initialProps: { key: "winRate" as SortKey } });
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("useCardWinRates (R377, R5449000)", () => {
  it("R5449000 stays loading through an unreachable read while the server loads, then is ready with the rates", async () => {
    const { asked, probed } = stubRoutes(LOADING, [UNREACHABLE, OK]);
    const view = mountHook();
    await waitFor(() => expect(view.result.current.status).toBe("ready"));
    expect(view.result.current.rates?.get("x-04")?.winRate).toBe(0.7);
    expect(asked()).toBe(2);
    expect(probed()).toBe(1);
  });

  it("R5449000 says failed after an unreachable read when no load is under way", async () => {
    const { asked } = stubRoutes(AT_REST, [UNREACHABLE]);
    const view = mountHook();
    await waitFor(() => expect(view.result.current.status).toBe("failed"));
    expect(asked()).toBe(1);
  });

  it("R5449000 says failed after an unreachable read whose loading probe fails", async () => {
    const { asked } = stubRoutes("fails", [UNREACHABLE]);
    const view = mountHook();
    await waitFor(() => expect(view.result.current.status).toBe("failed"));
    expect(asked()).toBe(1);
  });

  it("R5449000 says failed after a read that fails otherwise, even while the server loads, without probing", async () => {
    const { asked, probed } = stubRoutes(LOADING, [SERVER_ERROR]);
    const view = mountHook();
    await waitFor(() => expect(view.result.current.status).toBe("failed"));
    expect(asked()).toBe(1);
    expect(probed()).toBe(0);
  });

  it("#5873 a failed read is asked again after leaving the win-rate sort and coming back to it", async () => {
    const { asked } = stubRoutes(AT_REST, [SERVER_ERROR, OK]);
    const view = mountHook();
    await waitFor(() => expect(view.result.current.status).toBe("failed"));
    view.rerender({ key: "name" });
    expect(view.result.current.status).toBe("idle");
    view.rerender({ key: "winRate" });
    expect(view.result.current.status, "the failure was forgotten on leaving").toBe("loading");
    await waitFor(() => expect(view.result.current.status).toBe("ready"));
    expect(asked()).toBe(2);
  });

  it("R5449000 a rate-limited read states its wait until retried or left", async () => {
    const wait = 9_000;
    const limited = (): Promise<Response> =>
      Promise.resolve(
        new Response(
          JSON.stringify({ error: { code: "rate_limited", message: "Slow down.", details: { retryAfterMs: wait } } }),
          { status: 429 },
        ),
      );
    const failing = stubRoutes(AT_REST, [limited, OK]);
    const view = mountHook();
    await waitFor(() => expect(view.result.current.status).toBe("failed"));
    expect(failing.asked()).toBe(1);
    expect(view.result.current.retryAfterMs).toBe(wait);

    // Retrying clears the stated wait and asks again.
    act(() => {
      view.result.current.retry();
    });
    expect(view.result.current.status).toBe("loading");
    expect(view.result.current.retryAfterMs).toBeUndefined();
    await waitFor(() => expect(view.result.current.status).toBe("ready"));
    expect(view.result.current.retryAfterMs).toBeUndefined();
    expect(failing.asked()).toBe(2);
    view.unmount();

    // A failure that states no wait exposes none.
    clearReadCache();
    const refused = stubRoutes(AT_REST, [SERVER_ERROR]);
    const plain = mountHook();
    await waitFor(() => expect(plain.result.current.status).toBe("failed"));
    expect(refused.asked()).toBe(1);
    expect(plain.result.current.retryAfterMs).toBeUndefined();
    plain.unmount();

    // Leaving the win-rate sort clears a stated wait, so coming back asks again.
    clearReadCache();
    const left = stubRoutes(AT_REST, [limited, OK]);
    const again = mountHook();
    await waitFor(() => expect(again.result.current.status).toBe("failed"));
    expect(again.result.current.retryAfterMs).toBe(wait);
    again.rerender({ key: "name" });
    expect(again.result.current.status).toBe("idle");
    expect(again.result.current.retryAfterMs).toBeUndefined();
    again.rerender({ key: "winRate" });
    expect(again.result.current.status, "the failure was forgotten on leaving").toBe("loading");
    expect(again.result.current.retryAfterMs).toBeUndefined();
    await waitFor(() => expect(again.result.current.status).toBe("ready"));
    expect(left.asked()).toBe(2);
  });

  it("R5449000 leaving the win-rate sort while a read is being asked again sends no further card-statistics read", async () => {
    let open: () => void = () => {};
    const gate = new Promise<void>((resolve) => {
      open = resolve;
    });
    const { asked, probed } = stubRoutes(LOADING, [UNREACHABLE, OK], gate);
    const view = mountHook();
    await waitFor(() => expect(probed()).toBe(1));
    view.rerender({ key: "name" });
    expect(view.result.current.status).toBe("idle");
    await act(async () => {
      open();
      await gate;
    });
    expect(asked()).toBe(1);
    expect(view.result.current.status).toBe("idle");
  });
});
