// #3619: a crash in this browser reaches the owners: three triggers, one report each, no hidden information.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, renderHook } from "@testing-library/react";

import {
  CLIENT_ERROR_PATH,
  CLIENT_ERROR_REPORTS_PER_PAGE,
  CLIENT_ERROR_SEEN_MAX,
  ID_ROUTES,
  installClientErrorReports,
  reportClientError,
  resetClientErrorReportsForTests,
  routeOf,
  seenClientErrorCountForTests,
} from "./clientErrors.ts";
import { guardLeaving, navigate, paths, usePathname } from "./navigate.ts";
import { clearSession, writeSession } from "./session.ts";
import { traverse } from "../test/flush.ts";

const KEYS = ["trigger", "message", "stack", "route", "catalogVersion"];

function failure(message = "boom", stack?: string): Error {
  return Object.assign(new Error(message), {
    stack: stack ?? `Error: ${message}\n    at f (${window.location.origin}/assets/index-abc.js:1:2)`,
  });
}

let fetchMock: ReturnType<typeof vi.fn>;

function sentBodies(): Record<string, unknown>[] {
  return fetchMock.mock.calls.map((call) => JSON.parse((call[1] as { body: string }).body) as Record<string, unknown>);
}

beforeEach(() => {
  resetClientErrorReportsForTests();
  fetchMock = vi.fn(() => Promise.resolve(new Response(JSON.stringify({ reported: true }), { status: 200 })));
  vi.stubGlobal("fetch", fetchMock);
  installClientErrorReports();
});

afterEach(() => {
  vi.unstubAllGlobals();
  clearSession();
  window.history.replaceState(null, "", "/");
});

describe("#3619 a crash reaches the owners", () => {
  it("an uncaught error sends one report", () => {
    window.dispatchEvent(new ErrorEvent("error", { error: failure() }));
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(String(fetchMock.mock.calls[0]?.[0])).toContain(CLIENT_ERROR_PATH);
    expect((fetchMock.mock.calls[0]?.[1] as { method: string }).method).toBe("POST");
    const body = sentBodies()[0] ?? {};
    expect(body.trigger).toBe("error");
    expect(body.message).toBe("boom");
    for (const key of Object.keys(body)) expect(KEYS).toContain(key);
  });

  it("an unhandled rejection sends one report", () => {
    window.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason: failure("rejected") }));
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const body = sentBodies()[0] ?? {};
    expect(body.trigger).toBe("unhandledrejection");
    expect(body.message).toBe("rejected");
  });

  it("a report carries no hidden information", () => {
    window.history.replaceState(null, "", "/lobby/ABCD?room=SECRET#frag");
    writeSession({ accessToken: "token-xyz" });
    reportClientError("boundary", failure());
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const init = fetchMock.mock.calls[0]?.[1] as { body: string; headers: Record<string, string> };
    for (const secret of ["ABCD", "SECRET", "frag", "token-xyz"]) expect(init.body).not.toContain(secret);
    expect(sentBodies()[0]?.route).toBe("/lobby/:id");
    expect(init.headers.authorization).toBe("Bearer token-xyz");
  });

  it("chunk load failures and extension errors send nothing", () => {
    reportClientError(
      "boundary",
      new TypeError("Failed to fetch dynamically imported module: /assets/login-3f9a.js"),
    );
    reportClientError(
      "error",
      failure("from an extension", "Error: x\n    at g (chrome-extension://abcdef/content.js:1:2)"),
    );
    reportClientError("error", failure("no stack", ""));
    reportClientError("unhandledrejection", "a string");
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("at most CLIENT_ERROR_REPORTS_PER_PAGE reports go out, and a repeat counts once", () => {
    for (let n = 0; n < 5; n += 1) reportClientError("error", failure(`distinct ${n}`));
    expect(fetchMock).toHaveBeenCalledTimes(CLIENT_ERROR_REPORTS_PER_PAGE);

    fetchMock.mockClear();
    resetClientErrorReportsForTests();
    reportClientError("error", failure("same"));
    reportClientError("error", failure("same"));
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it("resets the per-screen budget after navigation", () => {
    vi.spyOn(window, "scrollTo").mockImplementation(() => {});
    for (let n = 0; n < 3; n += 1) reportClientError("error", failure(`screen one ${n}`));
    expect(fetchMock).toHaveBeenCalledTimes(3);
    reportClientError("error", failure("capped on this screen"));
    expect(fetchMock).toHaveBeenCalledTimes(3);

    navigate(paths.decks);
    reportClientError("error", failure("first on the next screen"));
    expect(fetchMock).toHaveBeenCalledTimes(4);
  });

  it("a repeat signature after navigation still sends nothing", () => {
    vi.spyOn(window, "scrollTo").mockImplementation(() => {});
    reportClientError("error", failure("same everywhere"));
    expect(fetchMock).toHaveBeenCalledTimes(1);
    navigate(paths.decks);
    reportClientError("error", failure("same everywhere"));
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it("#7641 the error dedup caps at CLIENT_ERROR_SEEN_MAX and evicts the oldest first", () => {
    vi.spyOn(window, "scrollTo").mockImplementation(() => {});
    const screens = [paths.decks, paths.play];
    const total = CLIENT_ERROR_SEEN_MAX + 10;
    let screen = 0;
    for (let n = 0; n < total; n += 1) {
      // A fresh screen every budget, alternating so each move is a real screen change.
      if (n % CLIENT_ERROR_REPORTS_PER_PAGE === 0) {
        navigate(screens[screen % screens.length] ?? paths.decks);
        screen += 1;
      }
      reportClientError("error", failure(`overflow ${String(n)}`));
    }
    expect(fetchMock).toHaveBeenCalledTimes(total);
    expect(seenClientErrorCountForTests()).toBe(CLIENT_ERROR_SEEN_MAX);

    // A first occurrence still sends once, and an immediate repeat is still suppressed.
    navigate(paths.collection);
    reportClientError("error", failure("fresh after overflow"));
    expect(fetchMock).toHaveBeenCalledTimes(total + 1);
    expect(seenClientErrorCountForTests()).toBe(CLIENT_ERROR_SEEN_MAX);
    reportClientError("error", failure("fresh after overflow"));
    expect(fetchMock).toHaveBeenCalledTimes(total + 1);

    // The oldest signature was evicted, so it sends again, then suppresses its own repeat.
    navigate(paths.practice);
    reportClientError("error", failure("overflow 0"));
    expect(fetchMock).toHaveBeenCalledTimes(total + 2);
    reportClientError("error", failure("overflow 0"));
    expect(fetchMock).toHaveBeenCalledTimes(total + 2);
    expect(seenClientErrorCountForTests()).toBe(CLIENT_ERROR_SEEN_MAX);
  });

  it("R9231000 a card's address reports as /almanac/:id and shares the Almanac's budget", () => {
    expect(routeOf(paths.almanacCard("core-001"))).toBe("/almanac/:id");
    navigate(paths.almanac);
    for (let at = 0; at < CLIENT_ERROR_REPORTS_PER_PAGE; at += 1) reportClientError("boundary", failure(`card ${String(at)}`));
    expect(fetchMock).toHaveBeenCalledTimes(CLIENT_ERROR_REPORTS_PER_PAGE);
    navigate(paths.almanacCard("core-001"));
    reportClientError("boundary", failure("past the budget"));
    expect(fetchMock).toHaveBeenCalledTimes(CLIENT_ERROR_REPORTS_PER_PAGE);
    navigate(paths.collection);
    reportClientError("boundary", failure("another screen"));
    expect(fetchMock).toHaveBeenCalledTimes(CLIENT_ERROR_REPORTS_PER_PAGE + 1);
  });

  it("a query-only move keeps the screen's budget", () => {
    vi.spyOn(window, "scrollTo").mockImplementation(() => {});
    navigate(paths.collection);
    for (let n = 0; n < 3; n += 1) reportClientError("error", failure(`query ${n}`));
    expect(fetchMock).toHaveBeenCalledTimes(3);
    navigate(paths.collectionSection("cards"));
    reportClientError("error", failure("after a query move"));
    expect(fetchMock).toHaveBeenCalledTimes(3);
  });

  it("Back to another screen restarts the budget", () => {
    for (let n = 0; n < 3; n += 1) reportClientError("error", failure(`pop ${n}`));
    expect(fetchMock).toHaveBeenCalledTimes(3);
    window.history.replaceState(null, "", paths.decks);
    window.dispatchEvent(new PopStateEvent("popstate"));
    reportClientError("error", failure("after back"));
    expect(fetchMock).toHaveBeenCalledTimes(4);
  });

  it("a held Back keeps the popped screen's budget fresh", async () => {
    vi.spyOn(window, "scrollTo").mockImplementation(() => {});
    // Reach the guarded screen through real moves so the budget is anchored there.
    navigate(paths.play);
    navigate("/match/abc123");
    // A live reader, as in the app: without one the guard never holds the Back.
    const { unmount } = renderHook(() => usePathname());
    const held: (() => void)[] = [];
    const release = guardLeaving((leave) => {
      held.push(leave);
    });
    try {
      for (let n = 0; n < CLIENT_ERROR_REPORTS_PER_PAGE; n += 1)
        reportClientError("error", failure(`guarded ${n}`));
      expect(fetchMock).toHaveBeenCalledTimes(3);
      reportClientError("error", failure("capped on the guarded screen"));
      expect(fetchMock).toHaveBeenCalledTimes(3);

      // Back off the guarded page: the reporter sees `/play` first, then the guard puts
      // `/match/abc123` back and holds the move.
      await traverse(() => {
        window.history.back();
      });
      expect(window.location.pathname).toBe("/match/abc123");
      expect(held).toHaveLength(1);

      // The screen never changed, so its budget is untouched.
      reportClientError("error", failure("still guarded"));
      expect(fetchMock).toHaveBeenCalledTimes(4);

      // Confirming the held leave lands on `/play`: a real screen change with a fresh budget.
      await traverse(() => {
        held[0]?.();
      });
      expect(window.location.pathname).toBe(paths.play);

      for (let n = 0; n < CLIENT_ERROR_REPORTS_PER_PAGE; n += 1)
        reportClientError("error", failure(`popped ${n}`));
      expect(fetchMock).toHaveBeenCalledTimes(7);
    } finally {
      release();
      unmount();
      cleanup();
    }
  });

  it("a failing report is silent", async () => {
    fetchMock.mockImplementation(() => Promise.reject(new TypeError("Failed to fetch")));
    const unhandled = vi.fn();
    window.addEventListener("unhandledrejection", unhandled);
    reportClientError("error", failure());
    for (let turn = 0; turn < 5; turn += 1) await Promise.resolve();
    window.removeEventListener("unhandledrejection", unhandled);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(unhandled).not.toHaveBeenCalled();
  });

  it("routeOf names a pattern, never an id", () => {
    expect(routeOf("/play")).toBe("/play");
    expect(routeOf("/dungeon/stats")).toBe("/dungeon/stats");
    expect(routeOf("/match/xyz")).toBe("/match/:id");
    expect(routeOf("/nothing/here/now")).toBe("unknown");
  });

  it("route buckets match the route table", () => {
    const sentinel = "jackiohsentinelabc123";
    const expectedByFirst = new Map<string, string>();
    for (const [key, value] of Object.entries(paths)) {
      if (typeof value !== "function") continue;
      const built = (value as unknown as (id: string) => string)(sentinel);
      const pathname = built.split("?")[0]?.split("#")[0] ?? built;
      const match = pathname.match(/^\/([^/]+)\/([^/]+)$/);
      if (match?.[1] === undefined || match[2] !== sentinel) continue;
      if (!expectedByFirst.has(match[1])) expectedByFirst.set(match[1], key);
    }
    const expected = [...expectedByFirst.keys()].sort();
    const actual = [...ID_ROUTES].sort();
    const missing = expected
      .filter((first) => !actual.includes(first))
      .map((first) => `first segment "${first}" from paths.${expectedByFirst.get(first)} is not bucketed by ID_ROUTES`);
    expect(missing).toEqual([]);
    const extra = actual
      .filter((first) => !expected.includes(first))
      .map((first) => `ID_ROUTES buckets "${first}" but no id-bearing path route in paths uses it`);
    expect(extra).toEqual([]);
    expect(actual).toEqual(expected);
  });
});
