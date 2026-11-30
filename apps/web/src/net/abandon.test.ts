// R5381000: the live-game banner's Abandon gives the game up by sending intent only: a match's concede over a
// socket of its own once the server lists it as legal, a series' forfeit over HTTP; the server ends the game.

import { afterEach, describe, expect, it, vi } from "vitest";

import type { Timers } from "../game/net.ts";
import { baseView } from "../test/fixtures.ts";
import { fakeSockets } from "../test/fakeSocket.ts";
import { forfeitSeries, type SeriesView } from "./api.ts";
import { ABANDON_TIMEOUT_MS, abandonLiveGame, canAbandon, concedeMatch } from "./abandon.ts";
import { writeSession } from "./session.ts";

vi.mock("./api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./api.ts")>();
  return { ...actual, forfeitSeries: vi.fn() };
});

/** Timers a test runs by hand: `fire` runs the earliest one still set. */
function manualTimers(): Timers & { pending: () => number[]; fire: () => void } {
  let next = 0;
  const set = new Map<number, { handler: () => void; ms: number }>();
  return {
    setTimeout: (handler, ms) => {
      next += 1;
      set.set(next, { handler, ms });
      return next;
    },
    clearTimeout: (handle) => {
      set.delete(handle as number);
    },
    pending: () => [...set.values()].map((entry) => entry.ms),
    fire: () => {
      const [handle, entry] = [...set.entries()][0] ?? [];
      if (handle === undefined || entry === undefined) return;
      set.delete(handle);
      entry.handler();
    },
  };
}

const live = baseView({ viewer: "p1", active: "p2" });
const conceded = baseView({ viewer: "p1", active: "p2", result: { winner: "p2", reason: "concede" } });

afterEach(() => {
  vi.mocked(forfeitSeries).mockReset();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("R5381000 Abandon", () => {
  it("R5381000 offers Abandon for a match and a series, never for a co-op game", () => {
    expect(canAbandon({ kind: "match", id: "m", path: "/match/m" })).toBe(true);
    expect(canAbandon({ kind: "series", id: "s", path: "/series/s" })).toBe(true);
    expect(canAbandon({ kind: "duos", id: "d", path: "/duos/d" })).toBe(false);
  });

  it("R5381000 concedes a match once the server's view lists concede, and is done when a view carries the result", async () => {
    const { factory, sockets } = fakeSockets();
    const timers = manualTimers();
    let done = false;
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers }).then(() => {
      done = true;
    });
    expect(sockets).toHaveLength(1);
    const socket = sockets[0]!;
    expect(socket.url).toContain("matchId=m-1");
    socket.open();
    expect(socket.frames()).toEqual([{ type: "hello", token: "token-1", matchId: "m-1" }]);

    // A view that does not list concede (yet) sends nothing: the client never decides what is legal.
    socket.deliver({ type: "view", view: live, legal: [] });
    expect(socket.frames().filter((frame) => frame.type === "action")).toEqual([]);

    socket.deliver({ type: "view", view: live, legal: [{ type: "endTurn" }, { type: "concede" }] });
    socket.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    const actions = socket.frames().filter((frame) => frame.type === "action");
    expect(actions).toHaveLength(1);
    expect(actions[0]).toMatchObject({ action: { type: "concede" } });
    expect(timers.pending()).toEqual([ABANDON_TIMEOUT_MS]);

    await Promise.resolve();
    expect(done).toBe(false);
    socket.deliver({ type: "view", view: conceded, legal: [] });
    await abandon;
    expect(done).toBe(true);
    // It lets the socket go and leaves no timer behind.
    expect(socket.closedWith).not.toBeNull();
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 a match the server already closed is abandoned: there is nothing left to give up", async () => {
    const { factory, sockets } = fakeSockets();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers: manualTimers() });
    sockets[0]!.open();
    sockets[0]!.deliver({ type: "view", view: conceded, legal: [] });
    await expect(abandon).resolves.toBeUndefined();
    expect(sockets[0]!.frames().filter((frame) => frame.type === "action")).toEqual([]);
  });

  it("R5381000 a refused socket, an error answering the concede, or no end in time fails, and lets the socket go", async () => {
    const refused = fakeSockets();
    const first = concedeMatch("m-1", "token-1", { socketFactory: refused.factory, timers: manualTimers() });
    refused.sockets[0]!.drop(4403, "not your match");
    await expect(first).rejects.toThrow("The server did not let this tab into the match.");

    const errored = fakeSockets();
    const second = concedeMatch("m-1", "token-1", { socketFactory: errored.factory, timers: manualTimers() });
    errored.sockets[0]!.open();
    errored.sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    errored.sockets[0]!.deliver({ type: "error", code: "illegal_action", message: "That action is not legal now." });
    await expect(second).rejects.toThrow("That action is not legal now.");
    expect(errored.sockets[0]!.closedWith).not.toBeNull();

    const silent = fakeSockets();
    const timers = manualTimers();
    const third = concedeMatch("m-1", "token-1", { socketFactory: silent.factory, timers });
    silent.sockets[0]!.open();
    silent.sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    timers.fire();
    await expect(third).rejects.toThrow("The server did not end the match in time.");
    expect(silent.sockets[0]!.closedWith).not.toBeNull();
  });

  it("R5381000 a series between games is forfeited with POST /api/series/:id/forfeit as the signed-in player", async () => {
    writeSession({ accessToken: "token-s", refreshToken: "refresh-s" });
    vi.mocked(forfeitSeries).mockResolvedValue({} as SeriesView);
    await abandonLiveGame({ kind: "series", id: "s-1", path: "/series/s-1" });
    expect(forfeitSeries).toHaveBeenCalledWith("token-s", "s-1");
  });
});
