// `duos/socket.ts`'s reconnect half through a fake WebSocket, as `game/net.test.ts` covers 1v1's. Injected
// socket, timer, wake and clock seams keep it deterministic without a server.

import { describe, expect, it, vi } from "vitest";

import type { CombatForecast } from "@jackioh/shared";
import {
  MATCH_OVER_CLOSE_CODE,
  SEAT_TAKEN_CLOSE_CODE,
  SPECTATOR_EMOTE_HAND_SIZE,
  WS_CLOSE_ACCOUNT_FULL,
  WS_CLOSE_ADDRESS_FULL,
  WS_PING_INTERVAL_SECONDS,
} from "@jackioh/server-config";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import {
  ACTION_UNCONFIRMED_ERROR,
  NOT_CONNECTED_ERROR,
  RECONNECT_DELAYS_MS,
  RECONNECT_JITTER,
  REFUSAL_CLOSE_CODES,
  VOIDED_CLOSE_CODE,
  WAKE_PROBE_MS,
  type SocketLike,
  type Timers,
} from "../game/net.ts";
import { socketProtocols, tokenFromProtocols } from "../net/socketProtocols.ts";
import { createDuosClient, parseDuosFrame, type DuosClient } from "./socket.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";


class FakeSocket implements SocketLike {
  readyState = 0;
  onopen: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: ((event: { code: number; reason: string; wasClean: boolean }) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;

  readonly sent: string[] = [];
  closedWith: { code?: number; reason?: string } | null = null;

  constructor(
    readonly url: string,
    readonly protocols: readonly string[] = [],
  ) {}

  /** R6914000: the browser refuses the next sends, as a socket closing under the tap does. */
  refuseSends = false;

  send(data: string): void {
    if (this.refuseSends) throw new Error("Failed to execute 'send' on 'WebSocket': Still in CONNECTING state.");
    this.sent.push(data);
  }

  close(code?: number, reason?: string): void {
    this.readyState = 3;
    this.closedWith = { ...(code === undefined ? {} : { code }), ...(reason === undefined ? {} : { reason }) };
  }


  open(): void {
    this.readyState = 1;
    this.onopen?.({});
  }

  deliver(frame: unknown): void {
    this.onmessage?.({ data: typeof frame === "string" ? frame : JSON.stringify(frame) });
  }

  drop(code = 1006, reason = ""): void {
    this.readyState = 3;
    this.onclose?.({ code, reason, wasClean: false });
  }

  frames(): Record<string, unknown>[] {
    return this.sent.map((text) => JSON.parse(text) as Record<string, unknown>);
  }
}

type Harness = {
  client: DuosClient;
  sockets: FakeSocket[];
  socket: () => FakeSocket;
  runTimers: () => void;
  pending: () => number;
  delays: () => number[];
  advance: (ms: number) => void;
  sleep: (ms: number) => void;
  wake: () => void;
};

type HarnessOptions = {
  random?: () => number;
  pageEvents?: boolean;
};

const MATCH_ID = "dm-1";
const HELLO = { type: "hello", matchId: MATCH_ID };

const SILENCE_MS = WS_PING_INTERVAL_SECONDS * MS_PER_SECOND;

const view = (round: number): unknown => ({ type: "view", view: { round }, legal: [] });

function roundOf(h: Harness): number | null {
  const held = h.client.snapshot().view as { round?: number } | null;
  return held === null ? null : (held.round ?? null);
}

function harness(options: HarnessOptions = {}): Harness {
  const sockets: FakeSocket[] = [];
  let scheduled: { id: number; run: () => void }[] = [];
  const delays: number[] = [];
  let nextId = 1;
  let monotonicNow = 0;
  let wallNow = 0;
  let onWake: (() => void) | null = null;

  const timers: Timers = {
    setTimeout: (handler, ms) => {
      const id = nextId;
      nextId += 1;
      scheduled.push({ id, run: handler });
      delays.push(ms);
      return id;
    },
    clearTimeout: (handle) => {
      scheduled = scheduled.filter((entry) => entry.id !== handle);
    },
  };

  const client = createDuosClient({
    matchId: MATCH_ID,
    token: () => "tok",
    baseUrl: "ws://server.test/ws/duos",
    socketFactory: (url, protocols) => {
      const socket = new FakeSocket(url, protocols);
      sockets.push(socket);
      return socket;
    },
    timers,
    monotonic: () => monotonicNow,
    now: () => wallNow,
    random: options.random ?? (() => 0),
    ...(options.pageEvents === true
      ? {}
      : {
          wake: (handler: () => void) => {
            onWake = handler;
            return () => {
              onWake = null;
            };
          },
        }),
  });

  return {
    client,
    sockets,
    socket: () => {
      const last = sockets.at(-1);
      if (last === undefined) throw new Error("no socket was opened");
      return last;
    },
    runTimers: () => {
      const due = scheduled;
      scheduled = [];
      for (const entry of due) entry.run();
    },
    pending: () => scheduled.length,
    delays: () => [...delays],
    advance: (ms) => {
      monotonicNow += ms;
      wallNow += ms;
    },
    sleep: (ms) => {
      wallNow += ms;
    },
    wake: () => {
      onWake?.();
    },
  };
}

function connected(options: HarnessOptions = {}): Harness {
  const h = harness(options);
  h.client.connect();
  h.socket().open();
  return h;
}

describe("a quiet co-op socket on a woken page", () => {
  it("R1441 a co-op socket quiet past the ping interval is sent hello on wake, and replaced when nothing answers", () => {
    const h = connected();
    const old = h.socket();
    h.advance(SILENCE_MS + 1);

    h.wake();
    expect(old.frames()).toEqual([HELLO, HELLO]);
    expect(h.sockets).toHaveLength(1);
    expect(h.delays()).toEqual([WAKE_PROBE_MS]);

    h.runTimers();
    expect(old.closedWith).toEqual({ code: 1000, reason: "replaced" });
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot().connection).toBe("reconnecting");
    h.socket().open();
    expect(h.socket().frames()).toEqual([HELLO]);
    expect(h.client.snapshot().connection).toBe("open");

    // Whatever the old socket still says is no longer the match's.
    old.deliver(view(9));
    expect(h.client.snapshot().view).toBeNull();
    h.socket().deliver(view(3));
    expect(roundOf(h)).toBe(3);
  });

  it("R1441 a quiet co-op socket that answers the probe is kept", () => {
    const h = connected();
    const current = h.socket();
    h.advance(SILENCE_MS + 1);
    h.wake();
    current.deliver(view(3));

    expect(h.pending()).toBe(0);
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(current.closedWith).toBeNull();
    expect(h.client.snapshot().connection).toBe("open");

    h.wake();
    expect(current.frames()).toEqual([HELLO, HELLO]);
  });

  it("R1441 a co-op socket heard within the ping interval is left alone", () => {
    const h = connected();
    h.advance(SILENCE_MS);
    h.wake();
    expect(h.socket().frames()).toEqual([HELLO]);
    expect(h.pending()).toBe(0);
  });

  it("R1441 a co-op socket whose monotonic clock stood still through a sleep is still probed", () => {
    const h = connected();
    // `performance.now()` leaves a sleeping machine's time out; the wall clock does not.
    h.sleep(SILENCE_MS + 1);
    h.wake();
    expect(h.socket().frames()).toEqual([HELLO, HELLO]);
  });

  it("R1441 a co-op socket that is not open is replaced at once", () => {
    const h = harness();
    h.client.connect();
    const stuck = h.socket();
    h.advance(SILENCE_MS + 1);
    h.wake();
    expect(stuck.closedWith).not.toBeNull();
    expect(h.sockets).toHaveLength(2);
    expect(h.pending()).toBe(0);
  });

  it("R1441 by default the tab turning visible and the network coming back wake it", () => {
    const h = connected({ pageEvents: true });
    const current = h.socket();
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    try {
      h.advance(SILENCE_MS + 1);
      setVisibility("hidden");
      expect(current.frames()).toEqual([HELLO]);
      setVisibility("visible");
      expect(current.frames()).toEqual([HELLO, HELLO]);

      current.deliver(view(1));
      h.advance(SILENCE_MS + 1);
      window.dispatchEvent(new Event("online"));
      expect(current.frames()).toEqual([HELLO, HELLO, HELLO]);
    } finally {
      h.client.close();
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }

    h.advance(2 * SILENCE_MS);
    window.dispatchEvent(new Event("online"));
    expect(current.frames()).toHaveLength(3);
    expect(h.sockets).toHaveLength(1);
  });

  it("R1441 close() drops a waiting probe and stops listening", () => {
    const h = connected();
    h.advance(SILENCE_MS + 1);
    h.wake();
    expect(h.pending()).toBe(1);

    h.client.close();
    expect(h.pending()).toBe(0);
    expect(h.client.snapshot().connection).toBe("closed");

    h.advance(SILENCE_MS + 1);
    h.wake();
    expect(h.pending()).toBe(0);
    expect(h.sockets).toHaveLength(1);
  });
});

describe("the co-op socket's reconnect", () => {
  it.each([4401, 4403, 4404])("does not retry a refusal: %i is a settled answer", (code) => {
    const h = connected();
    h.socket().drop(code, "not your match");
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.client.snapshot().error).toBe("not your match");
    expect(h.pending()).toBe(0);
  });

  it("a voided match's close (4410) is final: no reconnect, the last view kept", () => {
    const h = connected();
    h.socket().deliver(view(4));
    h.socket().drop(4410, "voided");
    expect(h.client.snapshot().connection).toBe("closed");
    expect(roundOf(h)).toBe(4);
    expect(h.pending()).toBe(0);
  });

  it("R3694000 a finished co-op match's close (MATCH_OVER_CLOSE_CODE) is final: no reconnect, no error, the last view kept", () => {
    const h = connected();
    h.socket().deliver(view(4));
    h.socket().drop(MATCH_OVER_CLOSE_CODE, "the match is over");
    expect(h.client.snapshot().connection).toBe("closed");
    expect(h.client.snapshot().error).toBeNull();
    expect(roundOf(h)).toBe(4);
    expect(h.pending()).toBe(0);
  });

  it("R3694000 a co-op close with 1001, a restart's drain, reconnects with a backoff", () => {
    const h = connected();
    h.socket().drop(1001, "the server is restarting");
    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.pending()).toBe(1);

    h.runTimers();
    expect(h.sockets).toHaveLength(2);
  });

  it("R1441 a reconnect waits its backoff plus up to RECONNECT_JITTER of it more", () => {
    const h = connected({ random: () => 0.5 });
    h.socket().drop(1006);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    h.socket().drop(1006);

    const steps = RECONNECT_DELAYS_MS.slice(0, 2);
    expect(h.delays()).toEqual(steps.map((step) => Math.floor(step * (1 + RECONNECT_JITTER * 0.5))));
    h.delays().forEach((delay, index) => {
      const step = steps[index] ?? 0;
      expect(delay).toBeGreaterThanOrEqual(step);
      expect(delay).toBeLessThanOrEqual(step * (1 + RECONNECT_JITTER));
    });
  });

  it("connect() during a backoff opens a socket at once and drops the pending retry", () => {
    const h = connected();
    h.socket().drop(1006);
    expect(h.pending()).toBe(1);

    h.client.connect();
    expect(h.sockets).toHaveLength(2);
    expect(h.pending()).toBe(0);

    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    expect(h.socket().frames()).toEqual([HELLO]);

    h.client.connect();
    expect(h.sockets).toHaveLength(2);
  });

  it("a reconnect's first view clears the not-connected alert a send set while the socket was down", () => {
    const h = connected();
    h.socket().deliver(view(2));
    h.socket().drop(1006);
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().errorCode).toBe("offline");

    h.runTimers();
    h.socket().open();
    // An open alone proves nothing: `hello` is still unanswered.
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);

    h.socket().deliver(view(3));
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
    expect(roundOf(h)).toBe(3);
  });

  it("only a socket's first view clears an error: a refusal after it stays until the next ack", () => {
    const h = connected();
    h.socket().deliver(view(1));
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn" });
    h.socket().deliver(view(2));
    expect(h.client.snapshot().error).toBe("not your turn");

    h.socket().deliver({ type: "ack", nonce: "n-1", seq: 1 });
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
  });

  it("R4250000 a co-op socket refused with 4429 after open climbs the backoff", () => {
    const h = harness();
    h.client.connect();
    for (let round = 0; round < RECONNECT_DELAYS_MS.length + 1; round += 1) {
      h.socket().open();
      expect(h.socket().frames()).toEqual([HELLO]);
      h.socket().drop(4429, "too many requests; slow down");
      expect(h.client.snapshot().connection).toBe("reconnecting");
      expect(h.pending()).toBe(1);
      h.runTimers();
    }
    expect(h.delays()).toEqual([...RECONNECT_DELAYS_MS, RECONNECT_DELAYS_MS.at(-1)]);
  });

  it.each([
    ["account", WS_CLOSE_ACCOUNT_FULL],
    ["address", WS_CLOSE_ADDRESS_FULL],
  ] as const)("R9577001 a co-op socket the %s has no room for says so, keeps trying and forgets it at the first view", (full, code) => {
    const h = harness();
    h.client.connect();
    expect(h.client.snapshot().full).toBeNull();
    for (let round = 0; round < RECONNECT_DELAYS_MS.length + 1; round += 1) {
      h.socket().open();
      // Known through the next try too, so the words do not flicker while one opens.
      expect(h.client.snapshot().full).toBe(round === 0 ? null : full);
      h.socket().deliver({ type: "error", code: "forbidden", message: "too many" });
      h.socket().drop(code, "too many");
      expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", full });
      expect(h.pending()).toBe(1);
      h.runTimers();
    }
    expect(h.delays()).toEqual([...RECONNECT_DELAYS_MS, RECONNECT_DELAYS_MS.at(-1)]);

    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.client.snapshot()).toMatchObject({ connection: "open", full: null, error: null });
  });

  it("R9577001 a co-op drop for any other reason after a full refusal is an ordinary reconnect again", () => {
    const h = harness();
    h.client.connect();
    h.socket().drop(WS_CLOSE_ADDRESS_FULL, "too many");
    expect(h.client.snapshot().full).toBe("address");
    h.runTimers();
    h.socket().drop(1006);
    expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", full: null });
  });

  it("R4250000 a co-op socket closed with 1011 after open climbs the backoff", () => {
    const h = harness();
    h.client.connect();
    for (let round = 0; round < RECONNECT_DELAYS_MS.length + 1; round += 1) {
      h.socket().open();
      h.socket().drop(1011, "the server faulted");
      expect(h.client.snapshot().connection).toBe("reconnecting");
      expect(h.pending()).toBe(1);
      h.runTimers();
    }
    expect(h.delays()).toEqual([...RECONNECT_DELAYS_MS, RECONNECT_DELAYS_MS.at(-1)]);
  });

  it("R4250000 a co-op socket that delivered a view starts the backoff over", () => {
    const h = harness();
    h.client.connect();
    h.socket().open();
    h.socket().drop(1006);
    h.runTimers();
    h.socket().open();
    h.socket().drop(1006);
    h.runTimers();
    expect(h.delays()).toEqual(RECONNECT_DELAYS_MS.slice(0, 2));

    h.socket().open();
    h.socket().deliver(view(3));
    h.socket().drop(1006);
    h.runTimers();
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
  });

  it("R4250000 a co-op frame before the first view does not start the backoff over", () => {
    const h = harness();
    h.client.connect();
    for (let round = 0; round < 2; round += 1) {
      h.socket().open();
      h.socket().deliver({ type: "watchers", count: 1 });
      h.socket().drop(1006);
      h.runTimers();
    }
    expect(h.client.snapshot().watchers).toBe(1);
    expect(h.delays()).toEqual(RECONNECT_DELAYS_MS.slice(0, 2));

    h.socket().open();
    h.socket().deliver({ type: "watchers", count: 1 });
    h.socket().deliver(view(3));
    h.socket().drop(1006);
    expect(roundOf(h)).toBe(3);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
  });
});

/** R8942000: the network comes back. The harness's `wake` seam does not carry it. */
function cameOnline(): void {
  window.dispatchEvent(new Event("online"));
}

/** Drops `h`'s sockets until the backoff's last step waits; the last drop closes with `code`. */
function waitOnLastStep(h: Harness, code = 1006): void {
  for (let round = 1; round < RECONNECT_DELAYS_MS.length; round += 1) {
    h.socket().drop(1006);
    h.runTimers();
  }
  h.socket().drop(code);
  expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS.at(-1));
  expect(h.pending()).toBe(1);
}

describe("R8942000 the network coming back to a co-op socket", () => {
  it.each([1006, 4429, 1011])("R8942000 co-op online while the last step waits opens exactly one socket at once (close %i)", (code) => {
    const h = connected();
    waitOnLastStep(h, code);
    const opened = h.sockets.length;

    cameOnline();
    expect(h.sockets).toHaveLength(opened + 1);
    expect(h.pending()).toBe(0);
    h.runTimers();
    cameOnline();
    expect(h.sockets).toHaveLength(opened + 1);

    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    expect(h.socket().frames()).toEqual([HELLO]);
    h.client.close();
  });

  it("R8942000 a co-op socket that fails after online is retried on the first step", () => {
    const h = connected();
    waitOnLastStep(h);
    cameOnline();

    h.socket().drop(1006);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
    expect(h.pending()).toBe(1);
    h.client.close();
  });

  it("R8942000 co-op online opens nothing once refused, voided, over, elsewhere or closed", () => {
    for (const code of [...REFUSAL_CLOSE_CODES, VOIDED_CLOSE_CODE, MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE]) {
      const h = connected();
      h.socket().drop(code);
      const settled = h.client.snapshot().connection;
      h.advance(SILENCE_MS + 1);

      cameOnline();
      expect(h.sockets, `close ${String(code)}`).toHaveLength(1);
      expect(h.pending()).toBe(0);
      expect(h.client.snapshot().connection).toBe(settled);
      h.client.close();
    }

    // Closed on purpose while a step waited.
    const h = connected();
    h.socket().drop(1006);
    h.client.close();
    cameOnline();
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(h.client.snapshot().connection).toBe("closed");
  });

  it("R8942000 co-op online leaves a healthy open socket alone", () => {
    const h = connected();
    h.socket().drop(1006);
    h.runTimers();
    h.socket().open();

    cameOnline();
    expect(h.sockets).toHaveLength(2);
    expect(h.socket().frames()).toEqual([HELLO]);
    expect(h.pending()).toBe(0);

    // No view had arrived, so the steps have not started over (R4250000).
    h.socket().drop(1006);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[1]);
    h.client.close();
  });

  it("R8942000 a tab turning visible while a co-op step waits opens nothing early", () => {
    const h = connected({ pageEvents: true });
    try {
      waitOnLastStep(h);
      const opened = h.sockets.length;
      h.advance(SILENCE_MS + 1);

      setVisibility("visible");
      expect(h.sockets).toHaveLength(opened);
      expect(h.pending()).toBe(1);
    } finally {
      h.client.close();
      resetVisibility();
    }
  });

  it("R8942000 co-op connect() twice listens for online once, and close() stops it", () => {
    const added = vi.spyOn(window, "addEventListener");
    const removed = vi.spyOn(window, "removeEventListener");
    const online = (calls: readonly (readonly unknown[])[]): unknown[] =>
      calls.filter(([type]) => type === "online").map(([, listener]) => listener);
    try {
      const h = harness();
      h.client.connect();
      h.client.connect();
      expect(online(added.mock.calls)).toHaveLength(1);

      h.client.close();
      expect(online(removed.mock.calls)).toEqual(online(added.mock.calls));
    } finally {
      added.mockRestore();
      removed.mockRestore();
    }
  });
});

describe("R3767000 a seat another tab or device took", () => {
  it("R3767000 a close with SEAT_TAKEN_CLOSE_CODE leaves the client elsewhere: no backoff, no socket however far the clock goes, the last view kept, no error", () => {
    const h = connected();
    h.socket().deliver(view(4));
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    expect(h.client.snapshot().connection).toBe("elsewhere");
    expect(h.client.snapshot().error).toBeNull();
    expect(roundOf(h)).toBe(4);
    expect(h.pending()).toBe(0);

    h.advance(10 * SILENCE_MS);
    h.wake();
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(h.client.snapshot().connection).toBe("elsewhere");
  });

  it("R3767000 a close with 1000 still reconnects", () => {
    const h = connected();
    h.socket().drop(1000, "replaced by a new socket");
    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.pending()).toBe(1);

    h.runTimers();
    expect(h.sockets).toHaveLength(2);
  });

  it("R3767000 connect() takes the seat back by opening exactly one socket", () => {
    const h = connected();
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");

    h.client.connect();
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot().connection).toBe("connecting");
    h.client.connect();
    expect(h.sockets).toHaveLength(2);

    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    expect(h.socket().frames()).toEqual([HELLO]);
  });

  it("R3767000 a tab's own replacement of a stale socket never reaches elsewhere", () => {
    const h = connected();
    const old = h.socket();
    h.advance(SILENCE_MS + 1);
    h.wake();
    h.runTimers();
    expect(h.sockets).toHaveLength(2);

    // The server closes the stale socket with SEAT_TAKEN_CLOSE_CODE as the successor attaches; this tab let
    // that socket go itself, so the close is not its seat taken.
    old.drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    expect(h.client.snapshot().connection).toBe("reconnecting");

    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    expect(h.sockets).toHaveLength(2);
  });
});


describe("the co-op handshake", () => {
  it("R1379000 the co-op address names the match and never the token, which is offered as a subprotocol", () => {
    const h = connected();
    const url = new URL(h.socket().url);
    expect(url.pathname).toBe("/ws/duos");
    expect(url.searchParams.get("matchId")).toBe(MATCH_ID);
    expect(url.searchParams.has("token")).toBe(false);
    expect(h.socket().url).not.toContain("tok");
    expect(h.socket().protocols).toEqual(socketProtocols("tok"));
  });

  it("the default co-op url() names the match and carries no token", () => {
    const client = createDuosClient({
      matchId: MATCH_ID,
      token: () => "tok",
      socketFactory: (url, protocols) => new FakeSocket(url, protocols),
      wake: () => () => undefined,
    });
    const address = client.url();
    expect(address).toContain(`matchId=${MATCH_ID}`);
    expect(address).not.toContain("tok");
    expect(address).not.toContain("token");
  });

  it("R1379000 a co-op reconnect after a renewal offers the renewed token, never in the address", () => {
    const h = connected();
    h.client.setToken("new");
    h.socket().drop(1006);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");
    expect(h.socket().url).not.toContain("new");
  });
});


/** The token a socket's handshake offered (R1379000). */
function handshakeToken(socket: FakeSocket): string | null {
  return tokenFromProtocols(socket.protocols);
}

describe("a co-op socket refused for its sign-in", () => {
  it("R1115000 a co-op 4401, then a renewed token, opens one more socket that carries it", () => {
    const h = connected();
    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.client.snapshot().error).toBe("sign in first");

    h.client.setToken("new");
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");
    expect(h.client.snapshot().error).toBeNull();

    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    expect(h.socket().frames()).toEqual([HELLO]);
  });

  it("R1115000 a co-op token the 4401 refused opens no socket", () => {
    const h = connected();
    h.socket().drop(4401, "sign in first");
    h.client.setToken("tok");
    expect(h.sockets).toHaveLength(1);
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.pending()).toBe(0);
  });

  it("R1115000 a co-op 4401 on the socket a renewed token opened is final for that token", () => {
    const h = connected();
    h.socket().drop(4401, "sign in first");
    h.client.setToken("new");
    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.pending()).toBe(0);

    h.client.setToken("new");
    expect(h.sockets).toHaveLength(2);
    // One refusal per token: the next renewal gets its one socket.
    h.client.setToken("newer");
    expect(h.sockets).toHaveLength(3);
    expect(handshakeToken(h.socket())).toBe("newer");
  });

  it("R1115000 a co-op token renewed before the 4401 arrives opens one more socket at once", () => {
    const h = connected();
    // R194: a healthy socket is not reopened by a renewal.
    h.client.setToken("new");
    expect(h.sockets).toHaveLength(1);

    h.socket().drop(4401, "sign in first");
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");
    expect(h.pending()).toBe(0);

    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.sockets).toHaveLength(2);
  });

  it("R1115000 a co-op 4403 or 4404 is not reopened by a renewed token, even after a 4401's retry", () => {
    for (const code of [4403, 4404]) {
      const direct = connected();
      direct.socket().drop(code, "not your match");
      direct.client.setToken("new");
      expect(direct.sockets).toHaveLength(1);

      const afterRetry = connected();
      afterRetry.socket().drop(4401, "sign in first");
      afterRetry.client.setToken("new");
      afterRetry.socket().drop(code, "not your match");
      afterRetry.client.setToken("newer");
      expect(afterRetry.sockets).toHaveLength(2);
      expect(afterRetry.client.snapshot().connection).toBe("refused");
    }
  });

  it("R1115000 a co-op socket opened after a 4401 forgets the refusal: a renewal once the seat is taken or the match is gone opens nothing", () => {
    for (const [code, connection] of [
      [SEAT_TAKEN_CLOSE_CODE, "elsewhere"],
      [4410, "closed"],
    ] as const) {
      const h = connected();
      h.socket().drop(4401, "sign in first");
      // The page's Reconnect opens a socket on the same token, and the server takes it this time.
      h.client.connect();
      h.socket().open();
      h.socket().drop(code, "gone");
      expect(h.client.snapshot().connection).toBe(connection);

      h.client.setToken("new");
      expect(h.sockets, String(code)).toHaveLength(2);
      expect(h.client.snapshot().connection).toBe(connection);
      expect(h.pending()).toBe(0);
    }
  });
});

describe("a co-op view without a usable legal list keeps the earlier actions", () => {
  it("a view without a usable legal list keeps the earlier actions", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: { round: 1 }, legal: [{ kind: "concede" }] });
    expect(h.client.snapshot().legal).toEqual([{ kind: "concede" }]);
    // A view with no `legal` keeps the earlier list, as a 1v1 view does (§13 S6).
    h.socket().deliver({ type: "view", view: { round: 2 } });
    expect(roundOf(h)).toBe(2);
    expect(h.client.snapshot().legal).toEqual([{ kind: "concede" }]);
    // So does one whose `legal` is no list.
    h.socket().deliver({ type: "view", view: { round: 3 }, legal: "soon" });
    expect(roundOf(h)).toBe(3);
    expect(h.client.snapshot().legal).toEqual([{ kind: "concede" }]);
  });
});

describe("R1483000 a finished view carries jloreCapped, absent while false", () => {
  it("R1483000 a finished view carries jloreCapped, absent while false", () => {
    const h = connected();
    expect(h.client.snapshot().jloreCapped).toBe(false);
    h.socket().deliver({ type: "view", view: { round: 1 }, legal: [] });
    expect(h.client.snapshot().jloreCapped).toBe(false);
    expect(roundOf(h)).toBe(1);
    h.socket().deliver({ type: "view", view: { round: 2 }, legal: [], jloreCapped: true });
    expect(h.client.snapshot().jloreCapped).toBe(true);
    // The server leaves a false flag off the frame.
    h.socket().deliver({ type: "view", view: { round: 3 }, legal: [] });
    expect(h.client.snapshot().jloreCapped).toBe(false);
    // A non-boolean flag makes the frame unknown, changing nothing.
    h.socket().deliver({ type: "view", view: { round: 3 }, legal: [], jloreCapped: true });
    h.socket().deliver({ type: "view", view: { round: 4 }, legal: [], jloreCapped: "yes" });
    expect(h.client.snapshot().jloreCapped).toBe(true);
    expect(roundOf(h)).toBe(3);
    expect(parseDuosFrame(JSON.stringify({ type: "view", view: { round: 0 }, legal: [] }))).toMatchObject({
      type: "view",
      jloreCapped: false,
    });
  });
});


const ECONOMY = {
  jlore: 30,
  xp: 540,
  jloreCapped: false,
  tracks: [
    {
      setId: "Core",
      before: { level: 1, xp: 60, levelXp: 100, xpToNext: 40 },
      after: { level: 2, xp: 130, levelXp: 200, xpToNext: 170 },
      levels: [{ level: 2, rewards: { jlore: 25, setPacks: 2, cardTokens: 3 } }],
    },
  ],
  quests: [{ questId: "win-3", title: "Win 3 games", jlore: 80, xp: 4000 }],
};

describe("#1664 a finished view carries the seat's economy", () => {
  it("#1664 reads the economy for the seat, none for a frame without it", () => {
    const h = connected();
    expect(h.client.snapshot().economy).toBeNull();
    h.socket().deliver({ type: "view", view: { round: 1 }, legal: [] });
    expect(h.client.snapshot().economy).toBeNull();

    h.socket().deliver({ type: "view", view: { round: 2 }, legal: [], economy: ECONOMY });
    expect(h.client.snapshot().economy).toEqual(ECONOMY);
    h.socket().deliver({ type: "view", view: { round: 3 }, legal: [], economy: ECONOMY });
    expect(h.client.snapshot().economy).toEqual(ECONOMY);
    h.socket().deliver({ type: "view", view: { round: 4 }, legal: [] });
    expect(h.client.snapshot().economy).toBeNull();
    expect(parseDuosFrame(JSON.stringify({ type: "view", view: { round: 0 }, legal: [] }))).not.toHaveProperty("economy");
    expect(parseDuosFrame(JSON.stringify({ type: "view", view: { round: 0 }, legal: [], economy: ECONOMY }))).toMatchObject({
      type: "view",
      economy: ECONOMY,
    });
  });

  it("#1664 an economy that is not whole is no economy, and never costs the board its view", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: { round: 2 }, legal: [], economy: { ...ECONOMY, quests: 5 } });
    expect(roundOf(h)).toBe(2);
    expect(h.client.snapshot().economy).toBeNull();
  });
});

describe("R3477000 a seat's view carries the forecast of the attacks it is offered", () => {
  it("R3477000 a view frame's forecast is kept with its view and one without clears it", () => {
    const forecast: CombatForecast = {
      attacks: [
        { attackerId: "u1", targetId: "hero-p2", dealt: 3, taken: 0, kills: false, survives: true, pops: false, attackerSize: 6, targetSize: 0 },
      ],
      lethal: false,
    };
    const h = connected();
    expect(h.client.snapshot().forecast).toBeNull();
    h.socket().deliver({ type: "view", view: { round: 1 }, legal: [], forecast });
    expect(h.client.snapshot().forecast).toEqual(forecast);
    // A watcher's frame carries none.
    h.socket().deliver({ type: "view", view: { round: 2 }, legal: [] });
    expect(roundOf(h)).toBe(2);
    expect(h.client.snapshot().forecast).toBeNull();
    h.socket().deliver({ type: "view", view: { round: 3 }, legal: [], forecast: { attacks: 5 } });
    expect(roundOf(h)).toBe(3);
    expect(h.client.snapshot().forecast).toBeNull();
    expect(parseDuosFrame(JSON.stringify({ type: "view", view: { round: 0 }, legal: [] }))).not.toHaveProperty("forecast");
    expect(parseDuosFrame(JSON.stringify({ type: "view", view: { round: 0 }, legal: [], forecast }))).toMatchObject({
      type: "view",
      forecast,
    });
  });
});


describe("R2881000 a co-op seat hears how many friends watch", () => {
  it("R2881000 a watchers frame sets the seat's watcher count; one not a whole count is no frame", () => {
    const h = connected();
    expect(h.client.snapshot().watchers).toBe(0);
    h.socket().deliver({ type: "watchers", count: 2 });
    expect(h.client.snapshot().watchers).toBe(2);
    h.socket().deliver({ type: "watchers", count: 0 });
    expect(h.client.snapshot().watchers).toBe(0);
    for (const count of [1.5, -1, "3", null]) {
      expect(parseDuosFrame(JSON.stringify({ type: "watchers", count }))).toBeNull();
      h.socket().deliver({ type: "watchers", count });
    }
    expect(h.client.snapshot().watchers).toBe(0);
    expect(parseDuosFrame(JSON.stringify({ type: "watchers", count: 1 }))).toEqual({ type: "watchers", count: 1 });
  });
});


describe("R2990000 a co-op seat hears the watchers' emotes", () => {
  it("R2990000 a spectatorEmote frame reaches the seat's snapshot with a seq that bumps on a repeat", () => {
    const h = connected();
    expect(h.client.snapshot().spectatorEmote).toBeNull();
    h.socket().deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "heart" });
    expect(h.client.snapshot().spectatorEmote).toEqual({ watcher: "Wes#13", emote: "heart", seq: 1 });
    h.socket().deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "heart" });
    expect(h.client.snapshot().spectatorEmote).toEqual({ watcher: "Wes#13", emote: "heart", seq: 2 });

    for (const frame of [
      { type: "spectatorEmote", watcher: "", emote: "heart" },
      { type: "spectatorEmote", watcher: "Wes#13", emote: "thanks" },
      { type: "spectatorEmote", watcher: "Wes#13" },
    ]) {
      expect(parseDuosFrame(JSON.stringify(frame)), JSON.stringify(frame)).toBeNull();
      h.socket().deliver(frame);
    }
    expect(h.client.snapshot().spectatorEmote?.seq).toBe(2);
  });

  it("R2990001 a spectatorHand frame parses for the co-op watch screen; a voice line, too many, a repeat or no list is no frame", () => {
    const hand = ["yawn", "cool", "gasp"];
    expect(parseDuosFrame(JSON.stringify({ type: "spectatorHand", emotes: hand }))).toEqual({ type: "spectatorHand", emotes: hand });
    const pool = ["sob", "yawn", "laugh", "angry", "wahWah", "wave", "clap", "thumbsUp"];
    for (const emotes of [[], ["oops"], pool.slice(0, SPECTATOR_EMOTE_HAND_SIZE + 1), ["cool", "cool"], "cool", null]) {
      expect(parseDuosFrame(JSON.stringify({ type: "spectatorHand", emotes })), JSON.stringify(emotes)).toBeNull();
    }
    // A seat is dealt none: the frame changes nothing it holds.
    const h = connected();
    const before = h.client.snapshot();
    h.socket().deliver({ type: "spectatorHand", emotes: hand });
    expect(h.client.snapshot()).toBe(before);
  });
});

describe("R3731002 a 2v2's team B people have disconnect graces too", () => {
  it("R3731002 a clock frame with team B's graces parses", () => {
    const clock = (graceDeadlines: Record<string, unknown>): string => JSON.stringify({ type: "clock", now: 5, roundDeadline: 90, graceDeadlines });
    // A team B person's grace rides beside team A's while it runs.
    expect(parseDuosFrame(clock({ a1: null, a2: 7, b1: 40, b2: 60 }))).toEqual({
      type: "clock",
      now: 5,
      roundDeadline: 90,
      graceDeadlines: { a1: null, a2: 7, b1: 40, b2: 60 },
    });
    // Absent is none: a co-op frame, and a 2v2's with no team B grace running.
    expect(parseDuosFrame(clock({ a1: 3, a2: null, b2: 60 }))).toMatchObject({ graceDeadlines: { a1: 3, a2: null, b1: null, b2: 60 } });
    expect(parseDuosFrame(clock({ a1: null, a2: null }))).toMatchObject({ graceDeadlines: { a1: null, a2: null, b1: null, b2: null } });
    // One that is not a time is no frame this client knows.
    expect(parseDuosFrame(clock({ a1: null, a2: null, b1: "soon" }))).toBeNull();
    // A seat's snapshot keeps them.
    const h = connected();
    h.socket().deliver({ type: "clock", now: 5, roundDeadline: null, graceDeadlines: { a1: null, a2: null, b1: 40 } });
    expect(h.client.snapshot().clock?.graceDeadlines).toEqual({ a1: null, a2: null, b1: 40, b2: null });
  });
});

describe("#4015 prototype pollution", () => {
  it("a duos frame with proto keys does not pollute", () => {
    expect(parseDuosFrame('{"type":"nope","__proto__":{"polluted":true}}')).toBeNull();
    expect(parseDuosFrame('{"type":"nope","constructor":{"prototype":{"polluted":true}}}')).toBeNull();
    expect(parseDuosFrame('{"type":"watchers","count":2,"__proto__":{"polluted":true}}')).toEqual({
      type: "watchers",
      count: 2,
    });
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });
});

describe("R6914000 co-op action sent as the socket drops", () => {
  const MAY_NOT_HAVE_GONE_THROUGH = ACTION_UNCONFIRMED_ERROR;

  it("R6914000 a drop after a send with no answer says the move may not have gone through", () => {
    const h = connected();
    h.socket().deliver(view(1));
    h.client.send({ kind: "concede" });
    h.socket().drop(1006);

    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    // "transport" keeps `net/abandon.ts` from reading a dropped socket as the server refusing a concede.
    expect(h.client.snapshot().errorCode).toBe("transport");
  });

  it("R6914000 a co-op 4401 answered with a renewed token forgets the pending send, so a later drop sets no error", () => {
    const h = connected();
    h.client.setToken("new");
    h.client.send({ kind: "concede" });
    h.socket().drop(4401, "sign in first");
    expect(h.sockets).toHaveLength(2);
    h.socket().open();
    h.socket().drop(1006);
    expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", error: null });
  });

  it("R6914000 an ack clears the pending send, so a later drop sets no error", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    const nonce = (h.socket().frames().at(-1) as { nonce: string }).nonce;
    h.socket().deliver({ type: "ack", nonce, seq: 1 });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an ack for the first of two rapid sends leaves the second pending, so a drop warns", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.client.send({ kind: "concede" });
    const [first] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame as { nonce: string }).nonce);
    h.socket().deliver({ type: "ack", nonce: first, seq: 1 });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");
  });

  it("R6914000 an ack for the second of two rapid sends clears the pending send, so a drop sets no error", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.client.send({ kind: "concede" });
    const [, second] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame as { nonce: string }).nonce);
    h.socket().deliver({ type: "ack", nonce: second, seq: 2 });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an error frame clears the pending send, so a later drop keeps that error", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn" });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe("not your turn");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
  });

  it("R6914000 an error naming the first of two rapid sends leaves the second pending, so a drop warns", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.client.send({ kind: "concede" });
    const [first] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame as { nonce: string }).nonce);
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn", nonce: first });
    expect(h.client.snapshot().error).toBe("not your turn");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");
  });

  it("R6914000 an error naming the pending send clears it, so a later drop keeps the rejection", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.client.send({ kind: "concede" });
    const [, second] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame as { nonce: string }).nonce);
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn", nonce: second });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe("not your turn");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
  });

  it("R6914000 the error survives the reconnect's first view and clears on the next send or ack", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.socket().drop(1006);
    h.runTimers();
    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);

    // A later view of the same socket leaves it too, until an answer or a send does.
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().error).toBeNull();

    // And an ack clears it as well.
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "ack", nonce: "n", seq: 2 });
    expect(h.client.snapshot().error).toBeNull();
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 a drop with nothing pending, a deliberate close and a refusal set no such error", () => {
    const idle = connected();
    idle.socket().drop(1006);
    expect(idle.client.snapshot().error).toBeNull();

    const closed = connected();
    closed.client.send({ kind: "concede" });
    closed.client.close();
    expect(closed.client.snapshot().error).toBeNull();
    // The pending send does not leak into the next connection.
    closed.client.connect();
    closed.socket().open();
    closed.socket().drop(1006);
    expect(closed.client.snapshot().error).toBeNull();

    const refused = connected();
    refused.client.send({ kind: "concede" });
    refused.socket().drop(4403, "not your match");
    expect(refused.client.snapshot().error).toBe("not your match");
    expect(refused.client.snapshot().errorCode).toBe("forbidden");

    const over = connected();
    over.client.send({ kind: "concede" });
    over.socket().drop(MATCH_OVER_CLOSE_CODE, "the match is over");
    expect(over.client.snapshot().error).toBeNull();
  });

  it("R6914000 the error does not repeat on a second failed reconnect", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.socket().drop(1006);
    h.runTimers();
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.runTimers();
    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
  });

  it("R6914000 a send that throws says the move may not have gone through", async () => {
    const h = connected();
    h.socket().refuseSends = true;
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");
    try {
      await setLocale("zh-CN");
      expect(t(h.client.snapshot().error ?? "")).toBe("你的上一步可能没有生效。请查看棋盘，必要时再发送一次。");
    } finally {
      resetLocaleForTests();
    }
  });

  it("R6914000 a send that threw, or one made offline, is not reported again by the drop", () => {
    const h = connected();
    h.socket().drop(1006);
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().errorCode).toBe("offline");
    h.runTimers();
    h.socket().open();
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
  });

  it("R6914000 an offline tap after a drop keeps the may-not-have-gone-through warning through the reconnect", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);

    // A tap while the socket is down neither replaces the warning nor drops the transport code.
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");

    h.runTimers();
    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.socket().frames().filter((frame) => frame["type"] === "action")).toEqual([]);

    // A send on the live socket clears it.
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an ack after an offline tap that kept the warning clears it", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.socket().drop(1006);
    h.client.send({ kind: "concede" });
    h.runTimers();
    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.socket().deliver({ type: "ack", nonce: "n", seq: 2 });
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an offline tap while the socket is closing but not yet reported keeps the pending send", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    // The socket reads as closed before its `onclose` has fired.
    h.socket().readyState = 3;
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().error).toBeNull();
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
  });

  it("R6914000 a later error replacing it is wiped by the next socket's first view as any other is", () => {
    const h = connected();
    h.client.send({ kind: "concede" });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.runTimers();
    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot().error).toBe("sign in first");

    h.client.setToken("new");
    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
  });
});

describe("R9862000 a co-op offline tap keeps a settled line", () => {
  it("R9862000 a tap with no live socket while refused keeps the refusal's message and forbidden code", () => {
    const h = connected();
    h.socket().drop(4403, "not your match");
    expect(h.client.snapshot().connection).toBe("refused");
    const sent = h.socket().sent.length;
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.client.snapshot().error).toBe("not your match");
    expect(h.client.snapshot().errorCode).toBe("forbidden");
    expect(h.socket().sent).toHaveLength(sent);
  });

  it("R9862000 a tap while elsewhere adds no not-connected error", () => {
    const h = connected();
    h.socket().deliver(view(4));
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    expect(h.client.snapshot().connection).toBe("elsewhere");
    const sent = h.socket().sent.length;
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().connection).toBe("elsewhere");
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
    expect(h.socket().sent).toHaveLength(sent);
  });

  it("R9862000 a tap while connecting/reconnecting with nothing settled writes the not-connected line", () => {
    const idle = harness();
    idle.client.connect();
    idle.client.send({ kind: "concede" });
    expect(idle.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
    expect(idle.client.snapshot().errorCode).toBe("offline");

    const h = connected();
    h.socket().drop(1006);
    expect(h.client.snapshot().connection).toBe("reconnecting");
    h.client.send({ kind: "concede" });
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
    expect(h.client.snapshot().errorCode).toBe("offline");
  });

  it("R9862000 a tap while reconnecting keeps a forbidden refusal, and writes the not-connected line over a refused move", () => {
    const after = (code: string): Harness => {
      const h = connected();
      h.socket().deliver(view(1));
      h.socket().deliver({ type: "error", code, message: "not your turn" });
      h.socket().drop(1006);
      expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", errorCode: code });
      const sent = h.socket().sent.length;
      h.client.send({ kind: "concede" });
      expect(h.socket().sent).toHaveLength(sent);
      return h;
    };
    expect(after("forbidden").client.snapshot()).toMatchObject({ error: "not your turn", errorCode: "forbidden" });
    expect(after("illegal_action").client.snapshot()).toMatchObject({ error: NOT_CONNECTED_ERROR, errorCode: "offline" });
  });
});

describe("R9561000 a co-op move nothing answers", () => {
  /** An open socket that has delivered a view and just sent `concede`. */
  function moved(): Harness {
    const h = connected();
    h.socket().deliver(view(1));
    h.client.send({ kind: "concede" });
    return h;
  }

  const hellos = (socket: FakeSocket): number => socket.frames().filter((frame) => frame["type"] === "hello").length;

  it("R9561000 a co-op move nothing answers sends one hello, then replaces the socket and says it may not have gone through", () => {
    const h = moved();
    const old = h.socket();
    expect(h.delays()).toEqual([WAKE_PROBE_MS]);
    expect(hellos(old)).toBe(1);

    h.runTimers();
    expect(hellos(old)).toBe(2);
    expect(h.sockets).toHaveLength(1);
    expect(h.delays()).toEqual([WAKE_PROBE_MS, WAKE_PROBE_MS]);
    expect(h.client.snapshot().error).toBeNull();

    h.runTimers();
    expect(old.closedWith).toEqual({ code: 1000, reason: "replaced" });
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", error: ACTION_UNCONFIRMED_ERROR, errorCode: "transport" });
    h.socket().open();
    h.socket().deliver(view(1));
    expect(h.socket().frames().map((frame) => frame["type"])).toEqual(["hello"]);
    expect(h.client.snapshot()).toMatchObject({ connection: "open", error: ACTION_UNCONFIRMED_ERROR });
    expect(h.pending()).toBe(0);
  });

  it("R9561000 a co-op ack, an error or any other frame in time sends no probe", () => {
    const answers = [
      (nonce: string): unknown => ({ type: "ack", nonce, seq: 1 }),
      (nonce: string): unknown => ({ type: "error", code: "illegal_action", message: "not your turn", nonce }),
      (): unknown => view(1),
      (): unknown => ({ type: "clock", now: 1, roundDeadline: null, graceDeadlines: { a1: null, a2: null } }),
      (): unknown => ({ type: "a frame this client does not know" }),
    ];
    for (const answer of answers) {
      const h = moved();
      const nonce = (h.socket().frames().at(-1) as { nonce?: string; action?: { nonce: string } }).nonce;
      h.socket().deliver(answer(nonce ?? ""));
      expect(h.pending()).toBe(0);
      h.runTimers();
      expect(hellos(h.socket())).toBe(1);
      expect(h.sockets).toHaveLength(1);
    }
  });

  it("R9561000 a co-op answer after the probe but before its deadline keeps the socket", () => {
    const h = moved();
    h.runTimers();
    expect(h.pending()).toBe(1);
    h.socket().deliver(view(1));

    expect(h.pending()).toBe(0);
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(h.socket().closedWith).toBeNull();
    expect(h.client.snapshot()).toMatchObject({ connection: "open", error: null });
  });

  it("R9561000 a second co-op move does not restart the wait, and one made during the probe arms nothing", () => {
    const h = moved();
    h.client.send({ kind: "concede" });
    expect(h.delays()).toEqual([WAKE_PROBE_MS]);
    expect(h.pending()).toBe(1);

    h.runTimers();
    h.client.send({ kind: "concede" });
    expect(h.delays()).toEqual([WAKE_PROBE_MS, WAKE_PROBE_MS]);
    expect(h.pending()).toBe(1);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
  });

  it("R9561000 a page wake past the silence probes at once while a co-op move waits", () => {
    const h = moved();
    // A wake within the silence leaves the wait running.
    h.wake();
    expect(hellos(h.socket())).toBe(1);
    expect(h.pending()).toBe(1);

    h.advance(SILENCE_MS + 1);
    h.wake();
    expect(hellos(h.socket())).toBe(2);
    expect(h.pending()).toBe(1);
    h.wake();
    expect(hellos(h.socket())).toBe(2);

    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot().error).toBe(ACTION_UNCONFIRMED_ERROR);
  });

  it("R9561000 a close, a voided or finished match, a taken seat and a refusal leave a co-op client no timer", () => {
    const codes = [VOIDED_CLOSE_CODE, MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE, ...REFUSAL_CLOSE_CODES];
    const endings: [string, (h: Harness) => void][] = [
      ["close()", (h) => h.client.close()],
      ...codes.map((code): [string, (h: Harness) => void] => [String(code), (h) => h.socket().drop(code)]),
    ];
    for (const [name, end] of endings) {
      for (const stage of ["the wait", "the probe"]) {
        const h = moved();
        if (stage === "the probe") h.runTimers();
        expect(h.pending()).toBe(1);
        end(h);
        expect(h.pending(), `${name} during ${stage}`).toBe(0);
        h.runTimers();
        expect(h.sockets, `${name} during ${stage}`).toHaveLength(1);
      }
    }
  });

  it("R9561000 a co-op move that threw or was made offline arms nothing", () => {
    const threw = connected();
    threw.socket().refuseSends = true;
    threw.client.send({ kind: "concede" });
    expect(threw.pending()).toBe(0);

    const offline = connected();
    offline.socket().readyState = 3;
    offline.client.send({ kind: "concede" });
    expect(offline.pending()).toBe(0);
  });

  it("R9561000 a socket already closing when a co-op wait ends is replaced at once", () => {
    const h = moved();
    const old = h.socket();
    old.readyState = 2;
    h.runTimers();
    expect(hellos(old)).toBe(1);
    expect(old.closedWith).toEqual({ code: 1000, reason: "replaced" });
    expect(h.sockets).toHaveLength(2);
    expect(h.pending()).toBe(0);
  });
});
