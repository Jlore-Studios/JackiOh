// R5381000: the live-game banner's Abandon gives the game up by sending intent only: a match's concede over a
// socket of its own once the server lists it as legal, a series' forfeit over HTTP; the server ends the game.

import { afterEach, describe, expect, it, vi } from "vitest";

import { MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL } from "@jackioh/server-config";
import { createMatchClient, VOIDED_CLOSE_CODE, type Timers } from "../game/net.ts";
import { baseView } from "../test/fixtures.ts";
import { fakeSockets } from "../test/fakeSocket.ts";
import { forfeitSeries, type SeriesView } from "./api.ts";
import { ABANDON_REFUSED_REASON, ABANDON_TIMEOUT_MS, ABANDON_TIMEOUT_REASON, abandonLiveGame, canAbandon, concedeMatch } from "./abandon.ts";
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

describe("R5381000 the reasons the banner names", () => {
  it("R5381000 the two client-composed reasons are the sentences the dictionary and the banner hold", () => {
    expect(ABANDON_REFUSED_REASON).toBe("The server didn't let this tab into the match.");
    expect(ABANDON_TIMEOUT_REASON).toBe("The server didn't end the match in time.");
  });
});

describe("R5381000 Abandon", () => {
  it("R5381000 offers Abandon for a match and a series, never for a co-op game", () => {
    expect(canAbandon({ kind: "match", id: "m", path: "/match/m" })).toBe(true);
    expect(canAbandon({ kind: "series", id: "s", path: "/series/s" })).toBe(true);
    expect(canAbandon({ kind: "duos", id: "d", path: "/duos/d" })).toBe(false);
    expect(canAbandon({ kind: "battlegrounds", id: "b", path: "/battlegrounds/game/b" })).toBe(false);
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
    const timers = manualTimers();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
    sockets[0]!.open();
    sockets[0]!.deliver({ type: "view", view: conceded, legal: [] });
    await expect(abandon).resolves.toBeUndefined();
    expect(sockets[0]!.frames().filter((frame) => frame.type === "action")).toEqual([]);
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 R679 says when the game was voided, which a Conquest series starts again under the same id", async () => {
    const { factory, sockets } = fakeSockets();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers: manualTimers() });
    sockets[0]!.open();
    sockets[0]!.deliver({ type: "view", view: baseView({ viewer: "p1", result: { winner: "draw", reason: "voided" } }), legal: [] });
    await expect(abandon).resolves.toBe("voided");
  });

  it("R5381000 a refused socket, an error answering the concede, or no end in time fails, and lets the socket go", async () => {
    const refused = fakeSockets();
    const refusedTimers = manualTimers();
    const first = concedeMatch("m-1", "token-1", { socketFactory: refused.factory, timers: refusedTimers });
    refused.sockets[0]!.drop(4403, "not your match");
    await expect(first).rejects.toThrow(ABANDON_REFUSED_REASON);
    expect(refusedTimers.pending()).toEqual([]);

    const errored = fakeSockets();
    const erroredTimers = manualTimers();
    const second = concedeMatch("m-1", "token-1", { socketFactory: errored.factory, timers: erroredTimers });
    errored.sockets[0]!.open();
    errored.sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    errored.sockets[0]!.deliver({ type: "error", code: "illegal_action", message: "That action is not legal now." });
    await expect(second).rejects.toThrow("That action is not legal now.");
    expect(errored.sockets[0]!.closedWith).not.toBeNull();
    expect(erroredTimers.pending()).toEqual([]);

    const silent = fakeSockets();
    const timers = manualTimers();
    const third = concedeMatch("m-1", "token-1", { socketFactory: silent.factory, timers });
    silent.sockets[0]!.open();
    silent.sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    timers.fire();
    await expect(third).rejects.toThrow(ABANDON_TIMEOUT_REASON);
    expect(silent.sockets[0]!.closedWith).not.toBeNull();
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 a series between games is forfeited with POST /api/series/:id/forfeit as the signed-in player", async () => {
    writeSession({ accessToken: "token-s", refreshToken: "refresh-s" });
    vi.mocked(forfeitSeries).mockResolvedValue({} as SeriesView);
    await abandonLiveGame({ kind: "series", id: "s-1", path: "/series/s-1" });
    expect(forfeitSeries).toHaveBeenCalledWith("token-s", "s-1");
  });
});

describe("abandon states 6533", () => {
  /** Timers a test runs by hand, by what they wait for: the abandon's own `ABANDON_TIMEOUT_MS`, or a backoff step (shorter). */
  function stepTimers(): Timers & { pending: () => number[]; timeout: () => void; backoff: () => void } {
    let next = 0;
    const set = new Map<number, { handler: () => void; ms: number }>();
    const fire = (matches: (ms: number) => boolean): void => {
      const found = [...set.entries()].find(([, entry]) => matches(entry.ms));
      if (found === undefined) throw new Error("no such timer is set");
      set.delete(found[0]);
      found[1].handler();
    };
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
      timeout: () => {
        fire((ms) => ms === ABANDON_TIMEOUT_MS);
      },
      backoff: () => {
        fire((ms) => ms < ABANDON_TIMEOUT_MS);
      },
    };
  }

  const concedes = (socket: { frames: () => Record<string, unknown>[] }): number =>
    socket.frames().filter((frame) => frame.type === "action").length;

  /** Whether `promise` has settled, without waiting on it. */
  async function settledYet(promise: Promise<unknown>): Promise<boolean> {
    let settled = false;
    promise.then(
      () => (settled = true),
      () => (settled = true),
    );
    await Promise.resolve();
    await Promise.resolve();
    return settled;
  }

  it("R5381000 R679 R3694000 a match the server closes (4410 or 4411), before or after the concede, is abandoned and sends nothing more", async () => {
    for (const code of [VOIDED_CLOSE_CODE, MATCH_OVER_CLOSE_CODE]) {
      for (const afterConcede of [false, true]) {
        const { factory, sockets } = fakeSockets();
        const timers = stepTimers();
        const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
        const socket = sockets[0]!;
        socket.open();
        socket.deliver({ type: "view", view: live, legal: afterConcede ? [{ type: "concede" }] : [] });
        socket.drop(code, "gone");
        await expect(abandon).resolves.toBeUndefined();
        expect(concedes(socket)).toBe(afterConcede ? 1 : 0);
        expect(sockets).toHaveLength(1);
        expect(timers.pending()).toEqual([]);
      }
    }
  });

  it("R5381000 R3767000 Rejoin while sending: the match page's socket takes the seat, the abandon's closes with 4412 and fails, sending no second concede", async () => {
    for (const afterConcede of [false, true]) {
      const { factory, sockets } = fakeSockets();
      const timers = stepTimers();
      const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
      const mine = sockets[0]!;
      mine.open();
      mine.deliver({ type: "view", view: live, legal: afterConcede ? [{ type: "concede" }] : [] });
      expect(concedes(mine)).toBe(afterConcede ? 1 : 0);

      // Rejoin: the board's own client opens a socket for the same seat, and the server gives it the seat.
      const page = createMatchClient({ matchId: "m-1", token: "token-1", socketFactory: factory, timers });
      page.connect();
      const board = sockets[1]!;
      board.open();
      mine.drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
      await expect(abandon).rejects.toThrow(ABANDON_REFUSED_REASON);
      expect(concedes(mine)).toBe(afterConcede ? 1 : 0);
      // No socket of the abandon's takes the seat back, and the board's is left alone.
      expect(sockets).toHaveLength(2);
      expect(board.closedWith).toBeNull();
      expect(page.snapshot().connection).toBe("open");
      expect(timers.pending()).toEqual([]);
      page.close();
    }
  });

  it("R5381000 a socket refused with 4401 or 4404 fails at once, with no reconnect", async () => {
    for (const code of [4401, 4404]) {
      const { factory, sockets } = fakeSockets();
      const timers = stepTimers();
      const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
      sockets[0]!.drop(code, "");
      await expect(abandon).rejects.toThrow(ABANDON_REFUSED_REASON);
      expect(sockets).toHaveLength(1);
      expect(timers.pending()).toEqual([]);
    }
  });

  it("R5381000 a socket dropped after the concede was sent reconnects, and is done when the new socket's view carries the result", async () => {
    const { factory, sockets } = fakeSockets();
    const timers = stepTimers();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
    sockets[0]!.open();
    sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    sockets[0]!.drop(1006);
    // A dropped socket is not an answer: nothing settles, and the client waits its backoff.
    expect(await settledYet(abandon)).toBe(false);
    timers.backoff();
    const next = sockets[1]!;
    next.open();
    expect(next.frames()).toEqual([{ type: "hello", token: "token-1", matchId: "m-1" }]);
    next.deliver({ type: "view", view: conceded, legal: [] });
    await expect(abandon).resolves.toBeUndefined();
    // One concede in all: the first socket's, never sent again on the new one.
    expect(concedes(sockets[0]!)).toBe(1);
    expect(concedes(next)).toBe(0);
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 a concede the drop lost is never sent again, so the abandon fails at ABANDON_TIMEOUT_MS", async () => {
    const { factory, sockets } = fakeSockets();
    const timers = stepTimers();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
    sockets[0]!.open();
    sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    sockets[0]!.drop(1006);
    timers.backoff();
    const next = sockets[1]!;
    next.open();
    // The new socket's view lists concede again: the server never had it.
    next.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    // One concede in all: the first socket's, never sent again on the new one.
    expect(concedes(sockets[0]!)).toBe(1);
    expect(concedes(next)).toBe(0);
    expect(await settledYet(abandon)).toBe(false);
    timers.timeout();
    await expect(abandon).rejects.toThrow(ABANDON_TIMEOUT_REASON);
    expect(next.closedWith).not.toBeNull();
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 a socket dropped before the concede reconnects and sends it once the new socket's view lists it", async () => {
    const { factory, sockets } = fakeSockets();
    const timers = stepTimers();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
    sockets[0]!.open();
    sockets[0]!.deliver({ type: "view", view: live, legal: [] });
    sockets[0]!.drop(1006);
    timers.backoff();
    const next = sockets[1]!;
    next.open();
    next.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    expect(concedes(sockets[0]!)).toBe(0);
    expect(concedes(next)).toBe(1);
    next.deliver({ type: "view", view: conceded, legal: [] });
    await expect(abandon).resolves.toBeUndefined();
    expect(timers.pending()).toEqual([]);
  });

  // Unspecified: R9577001 says what the match and co-op screens show for these, and nothing of the banner.
  it.each([WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL])("a socket closed for want of room (%i) is tried again, and with no room to the end the abandon ran out of time", async (code) => {
    const { factory, sockets } = fakeSockets();
    const timers = manualTimers();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
    const outcome = expect(abandon).rejects.toThrow(ABANDON_TIMEOUT_REASON);
    sockets[0]!.open();
    sockets[0]!.drop(code, "no room");
    expect(timers.pending()[0]).toBe(ABANDON_TIMEOUT_MS);
    expect(timers.pending(), "the backoff").toHaveLength(2);
    timers.fire();
    await outcome;
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 a socket the browser cannot construct is no answer: the abandon waits and fails at ABANDON_TIMEOUT_MS", async () => {
    let made = 0;
    const timers = stepTimers();
    const abandon = concedeMatch("m-1", "token-1", {
      socketFactory: () => {
        made += 1;
        throw new Error("blocked scheme");
      },
      timers,
    });
    expect(made).toBe(1);
    timers.backoff();
    expect(made).toBe(2);
    expect(await settledYet(abandon)).toBe(false);
    timers.timeout();
    await expect(abandon).rejects.toThrow(ABANDON_TIMEOUT_REASON);
    // The client is closed: its backoff is gone with it.
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 an error frame before the concede was sent is no answer to it", async () => {
    const { factory, sockets } = fakeSockets();
    const timers = stepTimers();
    const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
    const socket = sockets[0]!;
    socket.open();
    socket.deliver({ type: "view", view: live, legal: [] });
    socket.deliver({ type: "error", code: "rate_limited", message: "Slow down." });
    expect(await settledYet(abandon)).toBe(false);
    socket.deliver({ type: "view", view: live, legal: [{ type: "concede" }] });
    expect(concedes(socket)).toBe(1);
    socket.deliver({ type: "view", view: conceded, legal: [] });
    await expect(abandon).resolves.toBeUndefined();
    expect(timers.pending()).toEqual([]);
  });

  it("R5381000 a socket that never opens, or views that never list concede, send nothing and fail at ABANDON_TIMEOUT_MS", async () => {
    for (const opens of [false, true]) {
      const { factory, sockets } = fakeSockets();
      const timers = stepTimers();
      const abandon = concedeMatch("m-1", "token-1", { socketFactory: factory, timers });
      if (opens) {
        sockets[0]!.open();
        sockets[0]!.deliver({ type: "view", view: live, legal: [{ type: "endTurn" }] });
      }
      timers.timeout();
      await expect(abandon).rejects.toThrow(ABANDON_TIMEOUT_REASON);
      expect(concedes(sockets[0]!)).toBe(0);
      expect(sockets[0]!.closedWith).not.toBeNull();
      expect(timers.pending()).toEqual([]);
    }
  });

  it("R5381000 R334 a refused series forfeit fails", async () => {
    writeSession({ accessToken: "token-s", refreshToken: "refresh-s" });
    vi.mocked(forfeitSeries).mockRejectedValue(new Error("series already decided"));
    await expect(abandonLiveGame({ kind: "series", id: "s-1", path: "/series/s-1" })).rejects.toThrow("series already decided");
  });
});
