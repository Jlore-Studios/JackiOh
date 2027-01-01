// `game/net.ts` protocol coverage through a fake WebSocket.
// Injected socket, timer and clock seams keep it deterministic without a server.

import { afterEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, CombatForecast, PlayerView } from "@jackioh/shared";
import {
  MATCH_OVER_CLOSE_CODE,
  POST_GAME_FRAME_VERSION,
  SEAT_TAKEN_CLOSE_CODE,
  SPECTATOR_EMOTE_HAND_SIZE,
  WS_CLOSE_ACCOUNT_FULL,
  WS_CLOSE_ADDRESS_FULL,
  WS_PING_INTERVAL_SECONDS,
} from "@jackioh/server-config";

import { DEFAULT_CARD_COSMETICS, cosmeticsOf, type CardCosmetics, type CosmeticKind } from "../cards/cosmetics.ts";
import { socketProtocols, tokenFromProtocols } from "../net/socketProtocols.ts";
import { baseView, pendingFor } from "../test/fixtures.ts";
import { MATCH_JOIN_RETRIES } from "./config.ts";
import {
  ACTION_UNCONFIRMED_ERROR,
  NOT_CONNECTED_ERROR,
  RECONNECT_DELAYS_MS,
  REFUSAL_CLOSE_CODES,
  SOCKET_REFUSED_ERROR,
  VOIDED_CLOSE_CODE,
  WAKE_PROBE_MS,
  awaitsYou,
  createMatchClient,
  pageWake,
  parseServerFrame,
  pollWhileVisible,
  remainingMs,
  socketUrlFor,
  viewDerivedState,
  type MatchClient,
  type SocketLike,
  type Timers,
} from "./net.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { IDLE_QUIET_MS } from "../together/config.ts";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";

/** #1664: what a result's write paid the account. */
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

// Fakes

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

  // Test drivers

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
  client: MatchClient;
  sockets: FakeSocket[];
  socket: () => FakeSocket;
  runTimers: () => void;
  pending: () => number;
  delays: () => number[];
  now: (value: number) => void;
  /** R1441: the page wakes (its tab turns visible, the network comes back). */
  wake: () => void;
};

type HarnessOptions = {
  matchId?: string;
  token?: string;
  /** The reconnect jitter's draw; 0 adds nothing. */
  random?: () => number;
  /** Leave the client to listen for the page itself (`visibilitychange`, `online`). */
  pageEvents?: boolean;
  /** How many of the first sockets the browser cannot construct: the factory throws for each. */
  failOpens?: number;
  /** R9575000: the account read a refused join asks. */
  accountNames?: (token: string) => Promise<boolean>;
};

/** How long a socket must have said nothing before a woken page doubts it (R1441). */
const SILENCE_MS = WS_PING_INTERVAL_SECONDS * 1000;

function harness(options: HarnessOptions = {}): Harness {
  const sockets: FakeSocket[] = [];
  let scheduled: { id: number; run: () => void }[] = [];
  const delays: number[] = [];
  let nextId = 1;
  let monotonicNow = 0;
  let onWake: (() => void) | null = null;
  let failOpens = options.failOpens ?? 0;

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

  const client = createMatchClient({
    matchId: options.matchId ?? "m-1",
    token: options.token ?? "tok",
    baseUrl: "ws://server.test/ws/match",
    socketFactory: (url, protocols) => {
      if (failOpens > 0) {
        failOpens -= 1;
        throw new Error("the browser refused to construct the socket");
      }
      const socket = new FakeSocket(url, protocols);
      sockets.push(socket);
      return socket;
    },
    timers,
    monotonic: () => monotonicNow,
    random: options.random ?? (() => 0),
    ...(options.accountNames === undefined ? {} : { accountNames: options.accountNames }),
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
    now: (value) => {
      monotonicNow = value;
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

describe("the handshake", () => {
  it("R1379000 the address names the match and never the token, which is offered as a subprotocol", () => {
    // `ws_server.rs` reads the match from `?matchId=` and the token from the offered protocols (SURFACE §11.3).
    const url = new URL(socketUrlFor("ws://server.test/ws/match", "m-1"));
    expect(url.searchParams.get("matchId")).toBe("m-1");
    expect(url.searchParams.has("token")).toBe(false);

    const traced = new URL(socketUrlFor("ws://server.test/ws/match?trace=1", "m"));
    expect(traced.searchParams.get("trace")).toBe("1");
    expect(traced.searchParams.get("matchId")).toBe("m");
    expect(traced.searchParams.has("token")).toBe(false);

    const h = connected();
    expect(h.socket().protocols).toEqual(socketProtocols("tok"));
    expect(h.socket().url).not.toContain("tok");
    expect(h.client.url()).not.toContain("tok");
  });

  it("R1379000 a reconnect after a renewal offers the renewed token, never in the address", () => {
    const h = connected();
    h.client.setToken("new");
    h.socket().drop();
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");
    expect(h.socket().url).not.toContain("new");
  });

  it("sends `hello` on open: §9.5's 'push me a fresh full view'", () => {
    const h = connected();
    expect(h.socket().frames()).toEqual([{ type: "hello", token: "tok", matchId: "m-1" }]);
    expect(h.client.snapshot().connection).toBe("open");
  });
});

describe("server frames", () => {
  it("a `view` frame becomes the rendered view", () => {
    const h = connected();
    const view = baseView({ turn: 7 });
    h.socket().deliver({ type: "view", view });
    expect(h.client.snapshot().view?.turn).toBe(7);
  });

  it("with no legal list anywhere, the board stays empty and says so", () => {
    // Missing `legalActions` leaves the board read-only; the client never computes them (BUILD M5-T2).
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().legal).toEqual([]);
    expect(h.client.snapshot().legalSource).toBe("none");
  });

  it("accepts a `legal` field riding alongside the view", () => {
    const h = connected();
    const legal: ActionBody[] = [{ type: "endTurn" }];
    h.socket().deliver({ type: "view", view: baseView(), legal });
    expect(h.client.snapshot().legal).toEqual(legal);
    expect(h.client.snapshot().legalSource).toBe("view");
  });

  it("a view without a legal field does not blank a list an earlier view set", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView(), legal: [{ type: "endTurn" }] });
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().legal).toEqual([{ type: "endTurn" }]);
  });

  it("a view without a usable legal list keeps the earlier actions", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView(), legal: [{ type: "endTurn" }] });
    expect(h.client.snapshot().legal).toEqual([{ type: "endTurn" }]);
    // A view with no `legal` keeps the earlier list.
    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }) });
    expect(h.client.snapshot().view?.turn).toBe(2);
    expect(h.client.snapshot().legal).toEqual([{ type: "endTurn" }]);
    // So does one whose `legal` is no list: the board stays playable, never blanked.
    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }), legal: "soon" });
    expect(h.client.snapshot().view?.turn).toBe(3);
    expect(h.client.snapshot().legal).toEqual([{ type: "endTurn" }]);
    expect(h.client.snapshot().legalSource).toBe("view");
  });

  it("R1483000 keeps the account's cap flag from view frames", () => {
    const h = connected();
    expect(h.client.snapshot().jloreCapped).toBe(false);
    h.socket().deliver({ type: "view", view: baseView(), jloreCapped: true });
    expect(h.client.snapshot().jloreCapped).toBe(true);
    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }), jloreCapped: true });
    expect(h.client.snapshot().jloreCapped).toBe(true);
    // The server leaves a false flag off the frame, so a view without it reads false.
    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }) });
    expect(h.client.snapshot().jloreCapped).toBe(false);
    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }), jloreCapped: true });
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }), jloreCapped: "yes" });
    expect(h.client.snapshot().jloreCapped).toBe(true);
    expect(h.client.snapshot().view?.turn).toBe(3);
    expect(parseServerFrame(JSON.stringify({ type: "view", view: baseView() }))).toMatchObject({
      type: "view",
      jloreCapped: false,
    });
  });

  it("#1664 keeps the seat's economy from view frames, none for a frame without it", () => {
    const h = connected();
    expect(h.client.snapshot().economy).toBeNull();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().economy).toBeNull();

    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }), economy: ECONOMY });
    expect(h.client.snapshot().economy).toEqual(ECONOMY);
    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }), economy: ECONOMY });
    expect(h.client.snapshot().economy).toEqual(ECONOMY);
    // A view without it, as the server sends to a watcher or after a restart, leaves the seat none.
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }) });
    expect(h.client.snapshot().economy).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "view", view: baseView() }))).not.toHaveProperty("economy");
    expect(parseServerFrame(JSON.stringify({ type: "view", view: baseView(), economy: ECONOMY }))).toMatchObject({
      type: "view",
      economy: ECONOMY,
    });
  });

  it("R3477000 a view frame's forecast is kept with its view and one without clears it", () => {
    const forecast: CombatForecast = {
      attacks: [
        { attackerId: "u1", targetId: "e1", dealt: 2, taken: 3, kills: true, survives: false, pops: false, attackerSize: 5, targetSize: 4 },
      ],
      lethal: false,
    };
    const h = connected();
    expect(h.client.snapshot().forecast).toBeNull();
    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }), legal: [], forecast });
    expect(h.client.snapshot().forecast).toEqual(forecast);
    // A watcher's frame, or one from a server without it, carries none: the seat shows none.
    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }), legal: [] });
    expect(h.client.snapshot().view?.turn).toBe(3);
    expect(h.client.snapshot().forecast).toBeNull();
    // A forecast that is no forecast is dropped, never the view.
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }), forecast: { attacks: "no" } });
    expect(h.client.snapshot().view?.turn).toBe(4);
    expect(h.client.snapshot().forecast).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "view", view: baseView() }))).not.toHaveProperty("forecast");
    expect(parseServerFrame(JSON.stringify({ type: "view", view: baseView(), forecast }))).toMatchObject({ type: "view", forecast });
  });

  it("#1664 an economy that is not whole is no economy, and never costs the board its view", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }), economy: { ...ECONOMY, tracks: "no" } });
    expect(h.client.snapshot().view?.turn).toBe(2);
    expect(h.client.snapshot().economy).toBeNull();
  });

  it("relays an `error` verbatim (§9.3: the reducer's reason, never reworded)", () => {
    const h = connected();
    h.socket().deliver({
      type: "error",
      code: "illegal_action",
      message: "that zone is Locked",
      nonce: "n1",
    });
    expect(h.client.snapshot().error).toBe("that zone is Locked");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
  });

  it("an `ack` clears the refusal on screen and reports the log seq", () => {
    const h = connected();
    h.socket().deliver({ type: "error", code: "illegal_action", message: "no" });
    h.socket().deliver({ type: "ack", nonce: "n1", seq: 12 });
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().ack).toEqual({ nonce: "n1", seq: 12 });
  });

  it("splits `prompt` on forYou, exactly as §10.6 splits it", () => {
    const h = connected();
    h.socket().deliver({ type: "prompt", forYou: false, pendingFor: "p2", deadline: 99 });
    expect(h.client.snapshot().prompt).toEqual({ forYou: false, pendingFor: "p2", deadline: 99 });

    h.socket().deliver({
      type: "prompt",
      forYou: true,
      pendingFor: "p1",
      choiceId: "c1",
      kind: "mode",
      deadline: null,
    });
    expect(h.client.snapshot().prompt).toEqual({
      forYou: true,
      pendingFor: "p1",
      choiceId: "c1",
      kind: "mode",
      deadline: null,
    });
  });

  it("keeps a `clock` frame with the monotonic reading it landed at", () => {
    const h = connected();
    h.now(1_000);
    h.socket().deliver({
      type: "clock",
      now: 50_000,
      clocks: {
        turnDeadline: 125_000,
        promptDeadline: null,
        graceDeadline: { p1: null, p2: null },
        ceilingAt: 3_650_000,
      },
    });
    const clock = h.client.snapshot().clock;
    expect(clock?.clocks.turnDeadline).toBe(125_000);
    expect(clock?.receivedAt).toBe(1_000);
  });

  it("ignores a frame it does not understand rather than taking the board down", () => {
    const h = connected();
    h.socket().deliver({ type: "somethingNew", payload: 1 });
    h.socket().deliver("not json at all");
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }) });
    expect(h.client.snapshot().view?.turn).toBe(4);
  });

  it("#936 B51 a `watchers` frame sets how many friends watch, 0 until one arrives", () => {
    const h = connected();
    expect(h.client.snapshot().watchers).toBe(0);
    h.socket().deliver({ type: "watchers", count: 2 });
    expect(h.client.snapshot().watchers).toBe(2);
    h.socket().deliver({ type: "watchers", count: 0 });
    expect(h.client.snapshot().watchers).toBe(0);
    expect(parseServerFrame(JSON.stringify({ type: "watchers", count: -1 }))).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "watchers" }))).toBeNull();
  });
});

describe("parseServerFrame", () => {
  it("refuses a malformed frame of a type it does know", () => {
    expect(parseServerFrame(JSON.stringify({ type: "ack", nonce: 1, seq: 2 }))).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "view" }))).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "clock", now: 1 }))).toBeNull();
    expect(parseServerFrame("[]")).toBeNull();
  });

  it("a frame with proto keys does not pollute (#4015)", () => {
    expect(parseServerFrame('{"type":"nope","__proto__":{"polluted":true}}')).toBeNull();
    expect(parseServerFrame('{"type":"nope","constructor":{"prototype":{"polluted":true}}}')).toBeNull();
    expect(parseServerFrame('{"type":"ack","nonce":"n","seq":1,"__proto__":{"polluted":true}}')).toEqual({
      type: "ack",
      nonce: "n",
      seq: 1,
    });
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });
});

describe("remainingMs", () => {
  it("counts down against the monotonic delta, not the browser's wall clock", () => {
    const clock = {
      now: 10_000,
      receivedAt: 500,
      clocks: {
        turnDeadline: 85_000,
        promptDeadline: null,
        graceDeadline: { p1: null, p2: null },
        ceilingAt: 0,
      },
    };
    expect(remainingMs(85_000, clock, () => 2_500)).toBe(73_000);
    expect(remainingMs(null, clock, () => 2_500)).toBeNull();
    expect(remainingMs(85_000, clock, () => 500_000)).toBe(0);
  });

  it("is null before any clock frame has arrived", () => {
    expect(remainingMs(1, null)).toBeNull();
  });
});

// Sending

describe("actions", () => {
  it("sends `{type:'action', action:{...body, nonce}}` and never a playerId", () => {
    const h = connected();
    h.client.send({ type: "play", instanceId: "c1", zone: { row: "backrow", lane: 1 } });

    const frame = h.socket().frames().at(-1) as { type: string; action: Record<string, unknown> };
    expect(frame.type).toBe("action");
    expect(frame.action.type).toBe("play");
    expect(frame.action.instanceId).toBe("c1");
    expect(frame.action.zone).toEqual({ row: "backrow", lane: 1 });
    expect(typeof frame.action.nonce).toBe("string");
    expect(frame.action).not.toHaveProperty("playerId");
  });

  it("mints a fresh nonce per action (§9.3: deduped server-side)", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.client.send({ type: "endTurn" });
    const [first, second] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame.action as { nonce: string }).nonce);
    expect(first).not.toEqual(second);
    expect(String(first).length).toBeLessThanOrEqual(128);
  });

  it("refuses out loud when the socket is not open, rather than dropping the click", () => {
    const h = harness();
    h.client.connect();
    h.client.send({ type: "endTurn" });
    expect(h.socket().sent).toEqual([]);
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
  });
});

describe("R9862000 an offline tap keeps a settled line", () => {
  it("R9862000 a tap with no live socket while refused keeps the refusal's message and forbidden code", () => {
    const h = connected();
    h.socket().drop(4403, "not your match");
    expect(h.client.snapshot().connection).toBe("refused");
    const sent = h.socket().sent.length;
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.client.snapshot().error).toBe("not your match");
    expect(h.client.snapshot().errorCode).toBe("forbidden");
    expect(h.socket().sent).toHaveLength(sent);
  });

  it("R9862000 a tap while elsewhere adds no not-connected error", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }) });
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    expect(h.client.snapshot().connection).toBe("elsewhere");
    const sent = h.socket().sent.length;
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().connection).toBe("elsewhere");
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
    expect(h.socket().sent).toHaveLength(sent);
  });

  it("R9862000 a tap while connecting/reconnecting with nothing settled writes the not-connected line", () => {
    const idle = harness();
    idle.client.connect();
    idle.client.send({ type: "endTurn" });
    expect(idle.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
    expect(idle.client.snapshot().errorCode).toBe("offline");

    const h = connected();
    h.socket().drop(1006);
    expect(h.client.snapshot().connection).toBe("reconnecting");
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
    expect(h.client.snapshot().errorCode).toBe("offline");
  });

  it("R9862000 a tap while reconnecting keeps a forbidden refusal, and writes the not-connected line over a refused move", () => {
    const after = (code: string): Harness => {
      const h = connected();
      h.socket().deliver({ type: "view", view: baseView() });
      h.socket().deliver({ type: "error", code, message: "it is not your turn" });
      h.socket().drop(1006);
      expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", errorCode: code });
      const sent = h.socket().sent.length;
      h.client.send({ type: "endTurn" });
      expect(h.socket().sent).toHaveLength(sent);
      return h;
    };
    expect(after("forbidden").client.snapshot()).toMatchObject({ error: "it is not your turn", errorCode: "forbidden" });
    expect(after("illegal_action").client.snapshot()).toMatchObject({ error: NOT_CONNECTED_ERROR, errorCode: "offline" });
  });
});

// Portraits and emotes (R642, R643)
describe("portraits and emotes", () => {
  it("R642 a `portraits` frame names both seats' heroes, on join and again on reconnect", () => {
    const h = connected();
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder" });
    expect(h.client.snapshot().portraits).toEqual({ p1: "gary", p2: "shredder" });

    h.socket().deliver({ type: "portraits", p1: "timmy", p2: "dfender" });
    expect(h.client.snapshot().portraits).toEqual({ p1: "timmy", p2: "dfender" });
  });

  it("R642 a `portraits` frame with an id the roster does not know is refused", () => {
    const h = connected();
    h.socket().deliver({ type: "portraits", p1: "nobody", p2: "shredder" });
    h.socket().deliver({ type: "portraits", p1: "gary" });
    h.socket().deliver({ type: "portraits", p1: "gary", p2: 4 });
    expect(h.client.snapshot().portraits).toBeNull();

    expect(parseServerFrame(JSON.stringify({ type: "portraits", p1: "gary", p2: "nobody" }))).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "portraits", p1: "core-008", p2: "shredder" }))).toBeNull();
  });

  it("R10040000 a watcher's `portraits` frame, its hand empty, still names both heroes and deals no hand", () => {
    const frame = { type: "portraits", p1: "ky", p2: "gary", emotes: [], format: "all" };
    expect(parseServerFrame(JSON.stringify(frame))).toMatchObject({ type: "portraits", p1: "ky", p2: "gary", emotes: null });
  });

  it("R6371000 a `portraits` frame names the game's format, a drawn Random format as the one drawn, and none is all", () => {
    const h = connected();
    expect(h.client.snapshot().format).toBe("all");
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder", format: "core" });
    expect(h.client.snapshot().format).toBe("core");
    // A reconnect names it again; a frame that names none is All sets.
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder", format: "stinkyscape" });
    expect(h.client.snapshot().format).toBe("stinkyscape");
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder" });
    expect(h.client.snapshot().format).toBe("all");
  });

  it("R6371000 a `portraits` frame with a format this build does not know, or the pick random, is refused", () => {
    expect(parseServerFrame(JSON.stringify({ type: "portraits", p1: "gary", p2: "shredder", format: "standard" }))).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "portraits", p1: "gary", p2: "shredder", format: "random" }))).toBeNull();
    expect(parseServerFrame(JSON.stringify({ type: "portraits", p1: "gary", p2: "shredder", format: "all" }))).toMatchObject({ format: "all" });
  });

  it("R1342 a `portraits` frame carries this account's own emote hand, which replaces the last", () => {
    const h = connected();
    const hand = ["greetings", "thanks", "threaten", "laugh", "wahWah", "wave", "thumbsUp", "party"];
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder", emotes: hand });
    expect(h.client.snapshot().portraits).toEqual({ p1: "gary", p2: "shredder" });
    expect(h.client.snapshot().emoteHand).toEqual(hand);

    // R1341: a reconnect can replace the hand; no dealt hand restores the default.
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder", emotes: hand });
    expect(h.client.snapshot().emoteHand).toEqual(hand);
    h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder" });
    expect(h.client.snapshot().emoteHand).toBeNull();
    expect(h.client.snapshot().portraits).toEqual({ p1: "gary", p2: "shredder" });
  });

  it("R1342 a `portraits` frame whose emotes are not a hand of eight pool ids is refused whole", () => {
    const h = connected();
    const hand = ["greetings", "thanks", "threaten", "laugh", "wahWah", "wave", "thumbsUp", "party"];
    for (const emotes of [
      hand.slice(0, 7),
      [...hand, "sob"],
      [...hand.slice(0, 7), "greetings"],
      [...hand.slice(0, 7), "poke"],
      "greetings",
      [1, 2, 3, 4, 5, 6, 7, 8],
    ]) {
      expect(parseServerFrame(JSON.stringify({ type: "portraits", p1: "gary", p2: "shredder", emotes })), JSON.stringify(emotes)).toBeNull();
      h.socket().deliver({ type: "portraits", p1: "gary", p2: "shredder", emotes });
    }
    expect(h.client.snapshot().portraits).toBeNull();
    expect(h.client.snapshot().emoteHand).toBeNull();
  });

  it("R643 an `emote` relay lands with a seq that bumps, so the same emote twice still notifies twice", () => {
    const h = connected();
    let notified = 0;
    const stop = h.client.subscribe(() => {
      notified += 1;
    });

    h.socket().deliver({ type: "emote", from: "p1", emote: "wahWah" });
    expect(h.client.snapshot().emote).toEqual({ from: "p1", emote: "wahWah", seq: 1 });

    h.socket().deliver({ type: "emote", from: "p1", emote: "wahWah" });
    expect(h.client.snapshot().emote).toEqual({ from: "p1", emote: "wahWah", seq: 2 });
    expect(notified).toBe(2);
    stop();
  });

  it("R643 an `emote` frame with an unknown id or a non-player `from` is refused", () => {
    const h = connected();
    h.socket().deliver({ type: "emote", from: "p1", emote: "poke" });
    h.socket().deliver({ type: "emote", from: "p3", emote: "sob" });
    h.socket().deliver({ type: "emote", emote: "sob" });
    expect(h.client.snapshot().emote).toBeNull();

    expect(parseServerFrame(JSON.stringify({ type: "emote", from: "p2", emote: "gg" }))).toBeNull();
  });

  it("R10041002 a relayed emote this client does not know shows nothing and fails nothing; one it does not own shows", () => {
    const h = connected();
    h.socket().deliver({ type: "emote", from: "p2", emote: "an-emote-from-a-newer-server" });
    expect(h.client.snapshot().emote).toBeNull();
    h.socket().deliver({ type: "emote", from: "p2", emote: "void-stare" });
    expect(h.client.snapshot().emote).toEqual({ from: "p2", emote: "void-stare", seq: 1 });
  });

  it("R643 `sendEmote` writes {type:'emote', emote} verbatim — no nonce, no ack to wait for", () => {
    const h = connected();
    h.client.sendEmote("laugh");
    expect(h.socket().frames().at(-1)).toEqual({ type: "emote", emote: "laugh" });
    expect(Object.keys(h.socket().frames().at(-1) ?? {})).toEqual(["type", "emote"]);
  });

  it("R643 an emote on a socket that is not open drops silently, the way the server drops a limited one", () => {
    const h = harness();
    h.client.connect(); // connecting, never `open()`ed
    h.client.sendEmote("sob");
    expect(h.socket().sent).toEqual([]);
    expect(h.client.snapshot().error).toBeNull();
  });
});

// A watcher's emotes (R2990000, R2990001)
describe("R2990000 the watchers' emote frames", () => {
  it("R2990000 a `spectatorEmote` relay lands with a seq that bumps, so the same emote twice still notifies twice", () => {
    const h = connected();
    expect(h.client.snapshot().spectatorEmote).toBeNull();
    let notified = 0;
    const stop = h.client.subscribe(() => {
      notified += 1;
    });

    h.socket().deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "clap" });
    expect(h.client.snapshot().spectatorEmote).toEqual({ watcher: "Wes#13", emote: "clap", seq: 1 });
    h.socket().deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "clap" });
    expect(h.client.snapshot().spectatorEmote).toEqual({ watcher: "Wes#13", emote: "clap", seq: 2 });
    expect(notified).toBe(2);
    stop();
    // A watcher's emote is no seat's: the opponent's emote is untouched.
    expect(h.client.snapshot().emote).toBeNull();
  });

  it("R2990000 a `spectatorEmote` with no watcher's name, or anything but an emoji, is no frame", () => {
    const h = connected();
    for (const frame of [
      { type: "spectatorEmote", watcher: "", emote: "clap" },
      { type: "spectatorEmote", emote: "clap" },
      { type: "spectatorEmote", watcher: 13, emote: "clap" },
      { type: "spectatorEmote", watcher: "Wes#13", emote: "greetings" },
      { type: "spectatorEmote", watcher: "Wes#13", emote: "poke" },
    ]) {
      expect(parseServerFrame(JSON.stringify(frame)), JSON.stringify(frame)).toBeNull();
      h.socket().deliver(frame);
    }
    expect(h.client.snapshot().spectatorEmote).toBeNull();
  });

  it("R2990001 a `spectatorHand` is up to SPECTATOR_EMOTE_HAND_SIZE distinct emoji; a voice line, too many, a repeat or no list is no frame", () => {
    const hand = ["sob", "wave", "clap", "fire", "party"].slice(0, SPECTATOR_EMOTE_HAND_SIZE);
    expect(parseServerFrame(JSON.stringify({ type: "spectatorHand", emotes: hand }))).toEqual({ type: "spectatorHand", emotes: hand });
    expect(parseServerFrame(JSON.stringify({ type: "spectatorHand", emotes: ["skull"] }))).toEqual({ type: "spectatorHand", emotes: ["skull"] });

    const pool = ["sob", "yawn", "laugh", "angry", "wahWah", "wave", "clap", "thumbsUp"];
    for (const emotes of [
      [],
      ["greetings", "sob"],
      pool.slice(0, SPECTATOR_EMOTE_HAND_SIZE + 1),
      ["sob", "sob"],
      ["sob", "poke"],
      "sob",
      null,
      undefined,
    ]) {
      expect(parseServerFrame(JSON.stringify({ type: "spectatorHand", emotes })), JSON.stringify(emotes)).toBeNull();
    }
  });
});

// The opponent's hovered option (R2739001)
describe("choice hovers", () => {
  it("R2739001 parses a choiceHover frame", () => {
    expect(parseServerFrame(JSON.stringify({ type: "choiceHover", from: "p2", index: 1 }))).toEqual({ type: "choiceHover", from: "p2", index: 1 });
    expect(parseServerFrame(JSON.stringify({ type: "choiceHover", from: "p1", index: 0 }))).toEqual({ type: "choiceHover", from: "p1", index: 0 });
    expect(parseServerFrame(JSON.stringify({ type: "choiceHover", from: "p2", index: null }))).toEqual({ type: "choiceHover", from: "p2", index: null });
    for (const frame of [
      { type: "choiceHover", from: "p2", index: -1 },
      { type: "choiceHover", from: "p2", index: 1.5 },
      { type: "choiceHover", from: "p2", index: "1" },
      { type: "choiceHover", from: "p2" },
      { type: "choiceHover", from: "p3", index: 1 },
      { type: "choiceHover", index: 1 },
    ]) {
      expect(parseServerFrame(JSON.stringify(frame)), JSON.stringify(frame)).toBeNull();
    }
  });

  it("R2739001 a relayed hover reaches the snapshot, a null or a dropped socket clears it", () => {
    const h = connected();
    expect(h.client.snapshot().choiceHover).toBeNull();
    h.socket().deliver({ type: "choiceHover", from: "p2", index: 2 });
    expect(h.client.snapshot().choiceHover).toEqual({ from: "p2", index: 2 });
    h.socket().deliver({ type: "choiceHover", from: "p2", index: null });
    expect(h.client.snapshot().choiceHover).toBeNull();

    h.socket().deliver({ type: "choiceHover", from: "p2", index: 0 });
    h.socket().drop();
    expect(h.client.snapshot().choiceHover).toBeNull();
  });

  it("R2739001 `sendChoiceHover` writes {type:'choiceHover', index}, and a socket that is not open drops it", () => {
    const h = connected();
    h.client.sendChoiceHover(1);
    h.client.sendChoiceHover(null);
    expect(h.socket().frames().slice(-2)).toEqual([
      { type: "choiceHover", index: 1 },
      { type: "choiceHover", index: null },
    ]);

    const idle = harness();
    idle.client.connect(); // connecting, never `open()`ed
    idle.client.sendChoiceHover(0);
    expect(idle.socket().sent).toEqual([]);
    expect(idle.client.snapshot().error).toBeNull();
  });

  it("R738 R2739001 a dropped or replaced socket clears the relayed aim and hover", () => {
    const aim = {
      source: { at: "hand", player: "p2", index: 2 },
      target: { at: "zone", player: "p1", row: "units", lane: 1 },
    } as const;
    const h = connected();
    h.socket().deliver({ type: "aim", from: "p2", aim });
    h.socket().deliver({ type: "choiceHover", from: "p2", index: 0 });
    expect(h.client.snapshot().aim).toEqual({ from: "p2", aim });
    expect(h.client.snapshot().choiceHover).toEqual({ from: "p2", index: 0 });

    // A drop forgets both.
    h.socket().drop();
    expect(h.client.snapshot().aim).toBeNull();
    expect(h.client.snapshot().choiceHover).toBeNull();

    // So does a silent socket the woken page replaces.
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "aim", from: "p2", aim });
    h.socket().deliver({ type: "choiceHover", from: "p2", index: 1 });
    h.now(SILENCE_MS + 1);
    h.wake();
    h.runTimers();
    expect(h.client.snapshot().aim).toBeNull();
    expect(h.client.snapshot().choiceHover).toBeNull();
  });
});

// Loadouts (R1834003)
describe("loadouts", () => {
  const item = (kind: CosmeticKind): string => cosmeticsOf(kind).find((cosmetic) => !cosmetic.default)?.id ?? "";
  /** A seat's six picks as the `loadouts` frame carries them: every default but those named. */
  const seat = (picks: Partial<CardCosmetics> = {}): CardCosmetics => ({ ...DEFAULT_CARD_COSMETICS, ...picks });
  const THEIRS = seat({ table: item("table"), cardBack: item("cardBack"), border: item("border") });

  it("R1834003 loadouts and cardLoadouts reach the snapshot", () => {
    const h = connected();
    expect(h.client.snapshot().loadouts).toBeNull();

    // A card's picks that come before any `loadouts` frame are kept for it.
    h.socket().deliver({ type: "cardLoadouts", seat: "p2", cards: [{ cardId: "core-004", foil: item("foil"), fullArt: true }] });
    expect(h.client.snapshot().loadouts).toBeNull();
    h.socket().deliver({ type: "loadouts", p1: seat(), p2: THEIRS });
    expect(h.client.snapshot().loadouts).toEqual({
      p1: { seat: seat(), cards: {} },
      p2: { seat: THEIRS, cards: { "core-004": { foil: item("foil"), fullArt: true } } },
    });

    // Later cards merge in by seat and card id. A kind the entry names is its word (an id this client
    // does not know draws as the default), a kind it leaves out stays out, and only `true` prints a full art.
    h.socket().deliver({
      type: "cardLoadouts",
      seat: "p1",
      cards: [{ cardId: "core-005", finish: "finish-from-a-newer-client", border: item("border"), fullArt: false }],
    });
    const merged = {
      p1: { seat: seat(), cards: { "core-005": { finish: DEFAULT_CARD_COSMETICS.finish, border: item("border") } } },
      p2: { seat: THEIRS, cards: { "core-004": { foil: item("foil"), fullArt: true } } },
    };
    expect(h.client.snapshot().loadouts).toEqual(merged);

    // A reconnect's hello brings both seats' picks again, and what the cards' frames sent stands.
    h.socket().drop();
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "loadouts", p1: seat(), p2: THEIRS });
    expect(h.client.snapshot().loadouts).toEqual(merged);

    for (const frame of [
      { type: "loadouts", p1: seat() },
      { type: "loadouts", p1: seat(), p2: { ...THEIRS, table: 4 } },
      { type: "loadouts", p1: "loadout", p2: THEIRS },
      { type: "cardLoadouts", seat: "p3", cards: [] },
      { type: "cardLoadouts", seat: "p1", cards: "core-004" },
    ]) {
      expect(parseServerFrame(JSON.stringify(frame)), JSON.stringify(frame)).toBeNull();
      h.socket().deliver(frame);
    }
    expect(h.client.snapshot().loadouts).toEqual(merged);
  });
});

// The post-game frames (R3213000)
describe("R3213000 post-game frames", () => {
  /** This seat's rematch status, as `GET /api/matches/:id/rematch` answers it. */
  const REMATCH = { youOffered: 1, opponentOffer: null, opponentHere: true, matchId: null, mode: "bo1" } as const;
  /** Enough of a series view for the client, which checks its id alone. */
  const SERIES = { id: "series-1", status: "picking", gameNo: 2 };
  const rematchFrame = (fields: Record<string, unknown> = {}): Record<string, unknown> => ({
    type: "rematch",
    v: POST_GAME_FRAME_VERSION,
    ...REMATCH,
    ...fields,
  });
  const seriesFrame = (fields: Record<string, unknown> = {}): Record<string, unknown> => ({
    type: "series",
    v: POST_GAME_FRAME_VERSION,
    series: SERIES,
    ...fields,
  });

  it("R3213000 a `rematch` and a `series` frame are kept in the snapshot until the socket drops", () => {
    const h = connected();
    expect(h.client.snapshot().rematch).toBeNull();
    expect(h.client.snapshot().series).toBeNull();

    h.socket().deliver(rematchFrame());
    h.socket().deliver(seriesFrame());
    expect(h.client.snapshot().rematch).toEqual(REMATCH);
    expect(h.client.snapshot().series).toEqual(SERIES);
    // A later frame stands in for the one before it, and the other frames leave both be.
    h.socket().deliver(rematchFrame({ opponentOffer: 2, opponentHere: false, mode: "random" }));
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().rematch).toEqual({ ...REMATCH, opponentOffer: 2, opponentHere: false, mode: "random" });
    expect(h.client.snapshot().series).toEqual(SERIES);

    // A drop forgets both, and the next socket holds none until it sends its own.
    h.socket().drop();
    expect(h.client.snapshot().rematch).toBeNull();
    expect(h.client.snapshot().series).toBeNull();
    h.runTimers();
    h.socket().open();
    expect(h.client.snapshot().rematch).toBeNull();
    expect(h.client.snapshot().series).toBeNull();

    // So does a silent socket the woken page replaces (R1441)...
    h.socket().deliver(rematchFrame());
    h.socket().deliver(seriesFrame());
    h.now(SILENCE_MS + 1);
    h.wake();
    h.runTimers();
    expect(h.sockets).toHaveLength(3);
    expect(h.client.snapshot().rematch).toBeNull();
    expect(h.client.snapshot().series).toBeNull();

    // ...and `close()`.
    h.socket().open();
    h.socket().deliver(rematchFrame());
    h.socket().deliver(seriesFrame());
    expect(h.client.snapshot().rematch).toEqual(REMATCH);
    h.client.close();
    expect(h.client.snapshot().rematch).toBeNull();
    expect(h.client.snapshot().series).toBeNull();
  });

  it("R3213000 a frame of another `v`, or with a field this client does not know, is no frame", () => {
    expect(parseServerFrame(JSON.stringify(rematchFrame()))).toEqual(rematchFrame());
    expect(parseServerFrame(JSON.stringify(seriesFrame()))).toEqual(seriesFrame());

    const h = connected();
    for (const frame of [
      rematchFrame({ v: POST_GAME_FRAME_VERSION + 1 }),
      rematchFrame({ v: undefined }),
      rematchFrame({ youOffered: 3 }),
      rematchFrame({ youOffered: undefined }),
      rematchFrame({ opponentOffer: "2" }),
      rematchFrame({ opponentHere: "yes" }),
      rematchFrame({ matchId: 7 }),
      rematchFrame({ mode: "bo3" }),
      rematchFrame({ mode: undefined }),
      seriesFrame({ v: POST_GAME_FRAME_VERSION + 1 }),
      seriesFrame({ v: undefined }),
      seriesFrame({ series: null }),
      seriesFrame({ series: "series-1" }),
      seriesFrame({ series: { status: "picking" } }),
    ]) {
      expect(parseServerFrame(JSON.stringify(frame)), JSON.stringify(frame)).toBeNull();
      h.socket().deliver(frame);
    }
    expect(h.client.snapshot().rematch).toBeNull();
    expect(h.client.snapshot().series).toBeNull();
  });
});

// The socket's life

describe("reconnect", () => {
  it("reopens after an unexpected close, with a backoff", () => {
    const h = connected();
    h.socket().drop(1006);
    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.pending()).toBe(1);

    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    // Reconnection requests a fresh full view (§9.5), never a log replay.
    expect(h.socket().frames()).toEqual([{ type: "hello", token: "tok", matchId: "m-1" }]);
  });

  it("does not retry a refusal: 4401/4403/4404 are settled answers", () => {
    for (const code of [4401, 4403, 4404]) {
      const h = connected();
      h.socket().drop(code, "you're not in that match");
      expect(h.client.snapshot().connection).toBe("refused");
      expect(h.client.snapshot().error).toBe("you're not in that match");
      expect(h.pending()).toBe(0);
    }
  });

  it("#10641 a 1v1 open with no token says to sign in again, and opens no socket", () => {
    const factory = vi.fn((url: string) => new FakeSocket(url));
    // Not through `harness()`, which puts a token in place of a missing one.
    const client = createMatchClient({ matchId: "m-1", token: null as unknown as string, socketFactory: factory });
    client.connect();
    expect(client.snapshot()).toMatchObject({ connection: "refused", error: "Sign in again to play.", errorCode: "forbidden" });
    expect(factory).not.toHaveBeenCalled();
    client.close();
  });

  it("#10641 a refusal with no reason still says the server refused the match socket", () => {
    const h = connected();
    h.socket().drop(4403, "");
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.client.snapshot().error).toBe(SOCKET_REFUSED_ERROR);
  });

  it("R679 a voided match's close (4410) is final: no reconnect, the last view kept", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }) });
    h.socket().drop(4410, "voided");
    expect(h.client.snapshot().connection).toBe("closed");
    expect(h.client.snapshot().view?.turn).toBe(4);
    expect(h.pending()).toBe(0);
  });

  it("R3694000 a finished match's close (MATCH_OVER_CLOSE_CODE) is final: no reconnect, no error, the last view kept", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView({ turn: 4, result: { winner: "p1", reason: "hero-death" } }) });
    h.socket().drop(MATCH_OVER_CLOSE_CODE, "the match is over");
    expect(h.client.snapshot().connection).toBe("closed");
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().view?.turn).toBe(4);
    expect(h.pending()).toBe(0);

    h.now(SILENCE_MS + 1);
    h.wake();
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
  });

  it("close() stops the reconnect and the socket", () => {
    const h = connected();
    h.client.close();
    expect(h.socket().closedWith?.code).toBe(1000);
    expect(h.client.snapshot().connection).toBe("closed");
    expect(h.pending()).toBe(0);
  });

  it("a view that arrives after close() is ignored", () => {
    const h = connected();
    const stale = h.socket();
    h.client.close();
    stale.deliver({ type: "view", view: baseView({ turn: 9 }) });
    expect(h.client.snapshot().view).toBeNull();
  });

  it("notifies subscribers on every change", () => {
    const h = connected();
    let notified = 0;
    const stop = h.client.subscribe(() => {
      notified += 1;
    });
    h.socket().deliver({ type: "view", view: baseView() });
    expect(notified).toBe(1);
    stop();
    h.socket().deliver({ type: "view", view: baseView({ turn: 5 }) });
    expect(notified).toBe(1);
  });

  it("R1441 a reconnect waits its backoff plus up to a quarter more", () => {
    const h = connected({ random: () => 0.5 });
    h.socket().drop(1006);
    h.runTimers();
    h.socket().drop(1006);
    // 250 and 500 ms, each with 12.5% (half of the quarter) added and rounded down.
    expect(h.delays()).toEqual([281, 562]);
  });

  it("a reconnect's first view clears the not-connected alert a send set while the socket was down", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }) });
    h.socket().drop(1006);
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().errorCode).toBe("offline");

    h.runTimers();
    h.socket().open();
    // An open alone proves nothing: `hello` is still unanswered.
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);

    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }) });
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
    expect(h.client.snapshot().view?.turn).toBe(3);
  });

  it("only a socket's first view clears an error: a refusal after it stays until the next ack or send", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView() });
    h.socket().deliver({ type: "error", code: "illegal_action", message: "it is not your turn" });
    h.socket().deliver({ type: "view", view: baseView({ turn: 2 }) });
    expect(h.client.snapshot().error).toBe("it is not your turn");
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
    expect(h.socket().frames()).toEqual([{ type: "hello", token: "tok", matchId: "m-1" }]);

    h.client.connect();
    expect(h.sockets).toHaveLength(2);
  });

  it("R3694000 a close with 1001, a restart's drain, reconnects with a backoff", () => {
    const h = connected();
    h.socket().drop(1001, "the server is restarting");
    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.pending()).toBe(1);

    h.runTimers();
    expect(h.sockets).toHaveLength(2);
  });

  it("a socket the browser cannot construct is retried on the backoff, with a transport error", () => {
    const h = harness({ failOpens: 1 });
    h.client.connect();
    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.client.snapshot().errorCode).toBe("transport");
    expect(h.client.snapshot().error).toBe("the browser refused to construct the socket");
    expect(h.sockets).toHaveLength(0);
    expect(h.pending()).toBe(1);

    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
  });

  it("R1441 the backoff's last step repeats, and a socket that delivered a view starts the steps over", () => {
    const h = connected();
    for (let round = 0; round <= RECONNECT_DELAYS_MS.length; round += 1) {
      h.socket().drop(1006);
      h.runTimers();
    }
    expect(h.delays()).toEqual([...RECONNECT_DELAYS_MS, RECONNECT_DELAYS_MS.at(-1)]);

    h.socket().open();
    h.socket().deliver({ type: "view", view: baseView() });
    h.socket().drop(1006);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
  });

  it("R4250000 a socket refused with 4429 after open climbs the backoff", () => {
    const h = harness();
    h.client.connect();
    for (let round = 0; round < RECONNECT_DELAYS_MS.length + 1; round += 1) {
      h.socket().open();
      expect(h.socket().frames()).toEqual([{ type: "hello", token: "tok", matchId: "m-1" }]);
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
  ] as const)("R9577001 a socket the %s has no room for says so, keeps trying and forgets it at the first view", (full, code) => {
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
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot()).toMatchObject({ connection: "open", full: null, error: null });
  });

  it("R9577001 a drop for any other reason after a full refusal is an ordinary reconnect again", () => {
    const h = harness();
    h.client.connect();
    h.socket().drop(WS_CLOSE_ADDRESS_FULL, "too many");
    expect(h.client.snapshot().full).toBe("address");
    h.runTimers();
    h.socket().drop(1006);
    expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", full: null });
  });

  it("R4250000 a socket closed with 1011 after open climbs the backoff", () => {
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

  it("R4250000 a socket that delivered a view starts the backoff over", () => {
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
    h.socket().deliver({ type: "view", view: baseView() });
    h.socket().drop(1006);
    h.runTimers();
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
  });

  it("R4250000 a frame before the first view does not start the backoff over", () => {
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
    h.socket().deliver({ type: "view", view: baseView() });
    h.socket().drop(1006);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
  });
});

const HELLO = { type: "hello", token: "tok", matchId: "m-1" };

describe("R9575000 a match just paired that the server does not let the player into yet", () => {
  const REFUSALS = [
    { code: 4404, reason: "no such match" },
    { code: 4403, reason: "you're not in that match" },
  ];

  /** The promise callbacks a settled account read runs. */
  async function read(): Promise<void> {
    for (let i = 0; i < 4; i += 1) await Promise.resolve();
  }

  for (const { code, reason } of REFUSALS) {
    it(`R9575000 a ${String(code)} on a match the account still names is retried, and the next socket joins`, async () => {
      const accountNames = vi.fn((_token: string) => Promise.resolve(true));
      const h = connected({ accountNames });
      h.socket().deliver({ type: "error", code: "forbidden", message: reason });
      h.socket().drop(code, reason);
      expect(h.client.snapshot()).toMatchObject({ connection: "connecting", error: null });
      expect(h.pending()).toBe(0);
      await read();
      expect(accountNames.mock.calls).toEqual([["tok"]]);
      expect(h.sockets).toHaveLength(1);
      expect(h.delays()).toEqual([RECONNECT_DELAYS_MS[0]]);
      h.runTimers();
      expect(h.sockets).toHaveLength(2);
      h.socket().open();
      h.socket().deliver({ type: "view", view: baseView({ turn: 1 }) });
      expect(h.client.snapshot()).toMatchObject({ connection: "open", error: null, view: { turn: 1 } });
    });

    it(`R9575000 a ${String(code)} on a match the account no longer names shows the refusal`, async () => {
      const h = connected({ accountNames: () => Promise.resolve(false) });
      h.socket().drop(code, reason);
      await read();
      expect(h.client.snapshot()).toMatchObject({ connection: "refused", error: reason, errorCode: "forbidden" });
      expect(h.pending()).toBe(0);
      expect(h.sockets).toHaveLength(1);
    });
  }

  it("R9575000 stops after MATCH_JOIN_RETRIES sockets, each a backoff step later, and a failed read costs one", async () => {
    let reads = 0;
    const h = connected({
      accountNames: () => {
        reads += 1;
        return reads === 1 ? Promise.reject(new Error("the server is busy")) : Promise.resolve(true);
      },
    });
    for (let i = 0; i < MATCH_JOIN_RETRIES; i += 1) {
      h.socket().drop(4404, "no such match");
      await read();
      expect(h.client.snapshot().connection).toBe("connecting");
      h.runTimers();
      h.socket().open();
    }
    h.socket().drop(4404, "no such match");
    expect(h.client.snapshot()).toMatchObject({ connection: "refused", error: "no such match" });
    await read();
    expect(reads).toBe(MATCH_JOIN_RETRIES);
    expect(h.sockets).toHaveLength(MATCH_JOIN_RETRIES + 1);
    expect(h.delays()).toEqual(RECONNECT_DELAYS_MS.slice(0, MATCH_JOIN_RETRIES));
  });

  it("R9575000 a match that has shown a view, or a sign-in refused, asks nothing and is refused at once", async () => {
    const accountNames = vi.fn(() => Promise.resolve(true));
    const seen = connected({ accountNames });
    seen.socket().deliver({ type: "view", view: baseView() });
    seen.socket().drop(4403, "you're not in that match");
    const signedOut = connected({ accountNames });
    signedOut.socket().drop(4401, "sign in first");
    await read();
    for (const h of [seen, signedOut]) {
      expect(h.client.snapshot().connection).toBe("refused");
      expect(h.pending()).toBe(0);
    }
    expect(accountNames).not.toHaveBeenCalled();
  });

  it.each([true, false])("a socket connect() opens while the account is read makes its answer nothing (named: %s)", async (named) => {
    const h = connected({ accountNames: () => Promise.resolve(named) });
    h.socket().drop(4404, "no such match");
    h.client.connect();
    expect(h.sockets).toHaveLength(2);
    await read();
    expect(h.client.snapshot()).toMatchObject({ connection: "connecting", error: null });
    expect(h.pending()).toBe(0);
    expect(h.sockets).toHaveLength(2);
  });

  it.each([true, false])("R9575000 leaving while the account is read opens nothing and stays closed (named: %s)", async (named) => {
    const h = connected({ accountNames: () => Promise.resolve(named) });
    h.socket().drop(4404, "no such match");
    h.client.close();
    await read();
    expect(h.client.snapshot()).toMatchObject({ connection: "closed", error: null });
    expect(h.pending()).toBe(0);
    expect(h.sockets).toHaveLength(1);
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

describe("R8942000 the network coming back", () => {
  it.each([1006, 4429, 1011])("R8942000 online while the last step waits opens exactly one socket at once (close %i)", (code) => {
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

  it("R8942000 a socket that fails after online is retried on the first step", () => {
    const h = connected();
    waitOnLastStep(h);
    cameOnline();

    h.socket().drop(1006);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
    expect(h.pending()).toBe(1);
    h.client.close();
  });

  it("R8942000 online opens nothing once refused, voided, over, elsewhere or closed", () => {
    for (const code of [...REFUSAL_CLOSE_CODES, VOIDED_CLOSE_CODE, MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE]) {
      const h = connected();
      h.socket().drop(code);
      const settled = h.client.snapshot().connection;
      h.now(SILENCE_MS + 1);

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

  it("R8942000 online leaves a healthy open socket alone", () => {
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

  it("R8942000 a tab turning visible while a step waits opens nothing early", () => {
    const h = connected({ pageEvents: true });
    try {
      waitOnLastStep(h);
      const opened = h.sockets.length;
      h.now(SILENCE_MS + 1);

      setVisibility("visible");
      expect(h.sockets).toHaveLength(opened);
      expect(h.pending()).toBe(1);
    } finally {
      h.client.close();
      resetVisibility();
    }
  });

  it("R8942000 connect() twice listens for online once, and close() stops it", () => {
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

describe("a silent socket", () => {
  it("R1441 a silent socket is replaced when the tab turns visible, and the new socket sends hello", () => {
    const h = connected();
    const old = h.socket();
    h.now(SILENCE_MS + 1);

    h.wake();
    expect(old.frames()).toEqual([HELLO, HELLO]);
    expect(h.sockets).toHaveLength(1);

    h.runTimers();
    expect(old.closedWith).not.toBeNull();
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot().connection).toBe("reconnecting");
    h.socket().open();
    expect(h.socket().frames()).toEqual([HELLO]);
    expect(h.client.snapshot().connection).toBe("open");

    old.deliver({ type: "view", view: baseView({ turn: 9 }) });
    expect(h.client.snapshot().view).toBeNull();
    h.socket().deliver({ type: "view", view: baseView({ turn: 3 }) });
    expect(h.client.snapshot().view?.turn).toBe(3);
  });

  it("R1441 a quiet socket that answers the probe is kept", () => {
    const h = connected();
    const live = h.socket();
    h.now(SILENCE_MS + 1);
    h.wake();
    live.deliver({ type: "view", view: baseView({ turn: 3 }) });

    expect(h.pending()).toBe(0);
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(live.closedWith).toBeNull();
    expect(h.client.snapshot().connection).toBe("open");

    // It was just heard from, so waking again asks nothing.
    h.wake();
    expect(live.frames()).toEqual([HELLO, HELLO]);
  });

  it("R1441 a socket whose monotonic clock stood still through a sleep is still probed", () => {
    const h = connected();
    // `performance.now()` leaves a sleeping machine's time out; the wall clock does not.
    const wall = vi.spyOn(Date, "now").mockReturnValue(Date.now() + SILENCE_MS + 1);
    try {
      h.wake();
      expect(h.socket().frames()).toEqual([HELLO, HELLO]);
    } finally {
      wall.mockRestore();
    }
  });

  it("R1441 a socket heard within the ping interval is not probed", () => {
    const h = connected();
    h.now(SILENCE_MS);
    h.wake();
    expect(h.socket().frames()).toEqual([HELLO]);
    expect(h.pending()).toBe(0);
  });

  it("R1441 a socket that never opened is replaced at once when the page wakes", () => {
    const h = harness();
    h.client.connect();
    const stuck = h.socket();
    h.now(SILENCE_MS + 1);
    h.wake();
    expect(stuck.closedWith).not.toBeNull();
    expect(h.sockets).toHaveLength(2);
  });

  it("R1441 a socket already closing when the page wakes is replaced at once", () => {
    const h = connected();
    const closing = h.socket();
    closing.readyState = 2;
    h.now(SILENCE_MS + 1);
    h.wake();
    expect(closing.closedWith).toEqual({ code: 1000, reason: "replaced" });
    expect(closing.frames()).toEqual([HELLO]);
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot().connection).toBe("reconnecting");
  });

  it("R1441 by default the tab turning visible and the network coming back wake it", () => {
    const h = connected({ pageEvents: true });
    const live = h.socket();
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    try {
      h.now(SILENCE_MS + 1);
      setVisibility("hidden");
      expect(live.frames()).toEqual([HELLO]);
      setVisibility("visible");
      expect(live.frames()).toEqual([HELLO, HELLO]);

      live.deliver({ type: "view", view: baseView() });
      h.now(2 * SILENCE_MS + 2);
      window.dispatchEvent(new Event("online"));
      expect(live.frames()).toEqual([HELLO, HELLO, HELLO]);
    } finally {
      h.client.close();
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }

    h.now(4 * SILENCE_MS);
    window.dispatchEvent(new Event("online"));
    expect(live.frames()).toHaveLength(3);
    expect(h.sockets).toHaveLength(1);
  });
});

describe("R3767000 a seat another tab or device took", () => {
  it("R3767000 a close with SEAT_TAKEN_CLOSE_CODE leaves the client elsewhere: no backoff, no socket however far the clock goes, the last view kept, no error", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView({ turn: 4 }) });
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    expect(h.client.snapshot().connection).toBe("elsewhere");
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().view?.turn).toBe(4);
    expect(h.pending()).toBe(0);

    h.now(10 * SILENCE_MS);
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
    h.now(SILENCE_MS + 1);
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

  it("R3767000 a wake probe waiting when the seat is taken is dropped", () => {
    const h = connected();
    h.now(SILENCE_MS + 1);
    h.wake();
    expect(h.pending()).toBe(1);

    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    expect(h.pending()).toBe(0);
    expect(h.client.snapshot().connection).toBe("elsewhere");
  });

  it("R3767000 a renewed token while elsewhere opens no socket, and Play here carries it", () => {
    const h = connected();
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE, "this game is open somewhere else");
    h.client.setToken("new");
    expect(h.sockets).toHaveLength(1);
    expect(h.client.snapshot().connection).toBe("elsewhere");

    h.client.connect();
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");
  });
});

// The token a socket's handshake offered (R1379000).
function handshakeToken(socket: FakeSocket): string | null {
  return tokenFromProtocols(socket.protocols);
}

describe("a socket refused for its sign-in", () => {
  it("R1115000 a 4401, then a renewed token, opens one more socket that carries it", () => {
    const h = connected();
    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot().connection).toBe("refused");

    h.client.setToken("new");
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");

    h.socket().open();
    expect(h.client.snapshot().connection).toBe("open");
    expect(h.socket().frames()).toEqual([{ type: "hello", token: "new", matchId: "m-1" }]);
  });

  it("R1115000 the token the 4401 refused opens no socket", () => {
    const h = connected();
    h.socket().drop(4401, "sign in first");
    h.client.setToken("tok");
    expect(h.sockets).toHaveLength(1);
    expect(h.client.snapshot().connection).toBe("refused");
    expect(h.pending()).toBe(0);
  });

  it("R1115000 a 4401 on the socket a renewed token opened is final for that token", () => {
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

  it("R1115000 a token renewed before the 4401 arrives opens one more socket at once", () => {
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

  it("R1115000 a 4403 or 4404 is not reopened by a renewed token, even after a 4401's retry", () => {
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

  it("R1115000 a socket opened after a 4401 forgets the refusal: a renewal once the seat is taken or the match is gone opens nothing", () => {
    for (const [code, connection] of [
      [SEAT_TAKEN_CLOSE_CODE, "elsewhere"],
      [4410, "closed"],
    ] as const) {
      const h = connected();
      h.socket().drop(4401, "sign in first");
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

  it("R1115000 a renewed token after a 4401 clears the refusal's line as it opens the next socket", () => {
    const h = connected();
    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot()).toMatchObject({ connection: "refused", error: "sign in first" });

    h.client.setToken("new");
    expect(h.sockets).toHaveLength(2);
    expect(handshakeToken(h.socket())).toBe("new");
    expect(h.client.snapshot()).toMatchObject({ connection: "connecting", error: null, errorCode: null });

    h.socket().open();
    expect(h.socket().frames()).toEqual([{ type: "hello", token: "new", matchId: "m-1" }]);
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot()).toMatchObject({ connection: "open", error: null });
  });
});

// The dev-handle shim

describe("viewDerivedState", () => {
  const view: PlayerView = baseView({
    viewer: "p1",
    turn: 6,
    active: "p2",
    phase: "main",
    pending: { forYou: false, pendingFor: "p2" },
  });

  it("is a view-derived shim, and carries no seed", () => {
    // The server withholds its seed: `(seed, log)` reconstructs hidden library order (§9.1, §9.3).
    const state = viewDerivedState(view);
    expect(state.seed).toBe("");
    expect(state.turn).toBe(6);
    expect(state.active).toBe("p2");
    expect(state.phase).toBe("main");
    expect(state.result).toBeNull();
  });

  it("keys the two sides by the player they belong to", () => {
    const state = viewDerivedState(view);
    expect(state.players.p1).toBe(view.you);
    expect(state.players.p2).toBe(view.opponent);
  });

  it("reports an open prompt the way GameStateLike expects it", () => {
    expect(viewDerivedState(view).pending).toEqual({ player: "p2" });
    const mine = baseView({
      pending: {
        forYou: true,
        choiceId: "c9",
        kind: "mode",
        options: [],
        min: 1,
        max: 1,
        prompt: "Choose one",
      },
    });
    expect(viewDerivedState(mine).pending).toEqual({ choiceId: "c9", kind: "mode", player: "p1" });
  });
});

describe("awaitsYou (#1792)", () => {
  it("#1792 follows an open prompt over the turn, and never flags a finished game", () => {
    expect(awaitsYou(baseView())).toBe(true);
    expect(awaitsYou(baseView({ active: "p2" }))).toBe(false);
    expect(awaitsYou(baseView({ active: "p2", pending: pendingFor("discover", []) }))).toBe(true);
    expect(awaitsYou(baseView({ pending: { forYou: false, pendingFor: "p2" } }))).toBe(false);
    expect(awaitsYou(baseView({ result: { winner: "p1", reason: "hero-death" } }))).toBe(false);
  });

  it("#1792 takes the caller's turn when it names one, but a prompt still decides first", () => {
    expect(awaitsYou(baseView(), false)).toBe(false);
    expect(awaitsYou(baseView({ active: "p2" }), true)).toBe(true);
    expect(awaitsYou(baseView({ pending: pendingFor("discover", []) }), false)).toBe(true);
  });
});

describe("R4691001 pollWhileVisible on an idle tab", () => {
  const PERIOD = 1000;

  afterEach(() => {
    vi.useRealTimers();
    resetVisibility();
  });

  it("R4691001 skips its ticks once IDLE_QUIET_MS pass with no input, and reads once at the first input", () => {
    vi.useFakeTimers();
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD);
    try {
      vi.advanceTimersByTime(IDLE_QUIET_MS - 1);
      const idleAt = read.mock.calls.length;
      expect(idleAt, "every tick before it goes idle").toBe(IDLE_QUIET_MS / PERIOD - 1);
      vi.advanceTimersByTime(10 * PERIOD + 1);
      expect(read, "idle: nothing sent").toHaveBeenCalledTimes(idleAt);

      window.dispatchEvent(new Event("pointerdown"));
      expect(read, "used again: one read at once").toHaveBeenCalledTimes(idleAt + 1);
      vi.advanceTimersByTime(PERIOD - 1);
      expect(read).toHaveBeenCalledTimes(idleAt + 1);
      vi.advanceTimersByTime(1);
      expect(read, "and the pace starts over").toHaveBeenCalledTimes(idleAt + 2);
    } finally {
      stop();
    }
  });

  it("R4691001 a poll that may run hidden runs idle too", () => {
    vi.useFakeTimers();
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD, () => true);
    try {
      vi.advanceTimersByTime(IDLE_QUIET_MS + 10 * PERIOD);
      expect(read).toHaveBeenCalledTimes(IDLE_QUIET_MS / PERIOD + 10);
    } finally {
      stop();
    }
  });
});

describe("R3205000 pollWhileVisible", () => {
  const PERIOD = 1000;

  afterEach(() => {
    vi.useRealTimers();
    resetVisibility();
  });

  it("R3205000 reads every period while the page is visible", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD);
    vi.advanceTimersByTime(3 * PERIOD);
    expect(read).toHaveBeenCalledTimes(3);
    stop();
  });

  it("R3205000 a hidden page's timer sends nothing, showing it reads once at once and the cadence resumes a full period later", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD);
    setVisibility("hidden");
    vi.advanceTimersByTime(5 * PERIOD);
    expect(read).not.toHaveBeenCalled();

    setVisibility("visible");
    expect(read).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(PERIOD - 1);
    expect(read).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1);
    expect(read).toHaveBeenCalledTimes(2);
    stop();
  });

  it("R3205000 a page that starts hidden reads nothing until it shows", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    setVisibility("hidden");
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD);
    vi.advanceTimersByTime(3 * PERIOD);
    expect(read).not.toHaveBeenCalled();
    setVisibility("visible");
    expect(read).toHaveBeenCalledTimes(1);
    stop();
  });

  it("R3205000 the network coming back reads once, hidden or not", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD);
    setVisibility("hidden");
    window.dispatchEvent(new Event("online"));
    expect(read).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(PERIOD - 1);
    expect(read).toHaveBeenCalledTimes(1);
    stop();
  });

  it("R3205000 keepRunning keeps a hidden page polling", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const read = vi.fn();
    let keep = true;
    const stop = pollWhileVisible(read, PERIOD, () => keep);
    setVisibility("hidden");
    vi.advanceTimersByTime(2 * PERIOD);
    expect(read).toHaveBeenCalledTimes(2);

    keep = false;
    vi.advanceTimersByTime(3 * PERIOD);
    expect(read).toHaveBeenCalledTimes(2);
    stop();
  });

  it("R3205000 the returned stop ends the timer and the wakes", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const read = vi.fn();
    const stop = pollWhileVisible(read, PERIOD);
    stop();
    vi.advanceTimersByTime(3 * PERIOD);
    setVisibility("hidden");
    setVisibility("visible");
    window.dispatchEvent(new Event("online"));
    expect(read).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("R6914000 1v1 action sent as the socket drops", () => {
  const MAY_NOT_HAVE_GONE_THROUGH = ACTION_UNCONFIRMED_ERROR;

  it("R6914000 a drop after a send with no answer says the move may not have gone through", () => {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView() });
    h.client.send({ type: "endTurn" });
    h.socket().drop(1006);

    expect(h.client.snapshot().connection).toBe("reconnecting");
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    // "transport" keeps `net/abandon.ts` from reading a dropped socket as the server refusing a concede.
    expect(h.client.snapshot().errorCode).toBe("transport");
  });

  it("R6914000 a 4401 answered with a renewed token forgets the pending send, so a later drop sets no error", () => {
    const h = connected();
    h.client.setToken("new");
    h.client.send({ type: "endTurn" });
    h.socket().drop(4401, "sign in first");
    expect(h.sockets).toHaveLength(2);
    h.socket().open();
    h.socket().drop(1006);
    expect(h.client.snapshot()).toMatchObject({ connection: "reconnecting", error: null });
  });

  it("R6914000 an ack clears the pending send, so a later drop sets no error", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    const nonce = (h.socket().frames().at(-1)?.action as { nonce: string }).nonce;
    h.socket().deliver({ type: "ack", nonce, seq: 1 });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an ack for the first of two rapid sends leaves the second pending, so a drop warns", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.client.send({ type: "endTurn" });
    const [first] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame.action as { nonce: string }).nonce);
    h.socket().deliver({ type: "ack", nonce: first, seq: 1 });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");
  });

  it("R6914000 an ack for the second of two rapid sends clears the pending send, so a drop sets no error", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.client.send({ type: "endTurn" });
    const [, second] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame.action as { nonce: string }).nonce);
    h.socket().deliver({ type: "ack", nonce: second, seq: 2 });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an error frame clears the pending send, so a later drop keeps that error", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn" });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe("not your turn");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
  });

  it("R6914000 an error naming the first of two rapid sends leaves the second pending, so a drop warns", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.client.send({ type: "endTurn" });
    const [first] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame.action as { nonce: string }).nonce);
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn", nonce: first });
    expect(h.client.snapshot().error).toBe("not your turn");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");
  });

  it("R6914000 an error naming the pending send clears it, so a later drop keeps the rejection", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.client.send({ type: "endTurn" });
    const [, second] = h
      .socket()
      .frames()
      .slice(-2)
      .map((frame) => (frame.action as { nonce: string }).nonce);
    h.socket().deliver({ type: "error", code: "illegal_action", message: "not your turn", nonce: second });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe("not your turn");
    expect(h.client.snapshot().errorCode).toBe("illegal_action");
  });

  it("R6914000 the error survives the reconnect's first view and clears on the next send or ack", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.socket().drop(1006);
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);

    // A later view of the same socket leaves it too, until an answer or a send does.
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().error).toBeNull();

    // And an ack clears it as well.
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "ack", nonce: "n", seq: 2 });
    expect(h.client.snapshot().error).toBeNull();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 a drop with nothing pending, a deliberate close and a refusal set no such error", () => {
    const idle = connected();
    idle.socket().drop(1006);
    expect(idle.client.snapshot().error).toBeNull();

    const closed = connected();
    closed.client.send({ type: "endTurn" });
    closed.client.close();
    expect(closed.client.snapshot().error).toBeNull();
    // The pending send does not leak into the next connection.
    closed.client.connect();
    closed.socket().open();
    closed.socket().drop(1006);
    expect(closed.client.snapshot().error).toBeNull();

    const refused = connected();
    refused.client.send({ type: "endTurn" });
    refused.socket().drop(4403, "not your match");
    expect(refused.client.snapshot().error).toBe("not your match");
    expect(refused.client.snapshot().errorCode).toBe("forbidden");

    const over = connected();
    over.client.send({ type: "endTurn" });
    over.socket().drop(MATCH_OVER_CLOSE_CODE, "the match is over");
    expect(over.client.snapshot().error).toBeNull();
  });

  // docs/implicit-states.md N22: a voided match (4410) and a seat another socket took (4412) end the connection
  // for good, so an action still unanswered is not reported, and none leaks into a later connection.
  it("R6914000 R679 R3767000 a voided match's or a taken seat's close leaves no such error", () => {
    for (const [code, connection] of [
      [4410, "closed"],
      [SEAT_TAKEN_CLOSE_CODE, "elsewhere"],
    ] as const) {
      const h = connected();
      h.client.send({ type: "endTurn" });
      h.socket().drop(code, "gone");
      expect(h.client.snapshot().connection, String(code)).toBe(connection);
      expect(h.client.snapshot().error, String(code)).toBeNull();
      h.client.connect();
      h.socket().open();
      h.socket().drop(1006);
      expect(h.client.snapshot().error, `${String(code)}: nothing pending carried over`).toBeNull();
    }
  });

  it("R6914000 the error does not repeat on a second failed reconnect", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.socket().drop(1006);
    h.runTimers();
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
  });

  it("R6914000 a send that throws says the move may not have gone through", async () => {
    const h = connected();
    h.socket().refuseSends = true;
    h.client.send({ type: "endTurn" });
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
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().errorCode).toBe("offline");
    h.runTimers();
    h.socket().open();
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(NOT_CONNECTED_ERROR);
  });

  it("R6914000 an offline tap after a drop keeps the may-not-have-gone-through warning through the reconnect", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);

    // A tap while the socket is down neither replaces the warning nor drops the transport code.
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.client.snapshot().errorCode).toBe("transport");

    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    expect(h.socket().frames().filter((frame) => frame["type"] === "action")).toEqual([]);

    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an ack after an offline tap that kept the warning clears it", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.socket().drop(1006);
    h.client.send({ type: "endTurn" });
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.socket().deliver({ type: "ack", nonce: "n", seq: 2 });
    expect(h.client.snapshot().error).toBeNull();
  });

  it("R6914000 an offline tap while the socket is closing but not yet reported keeps the pending send", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    // The socket reads as closed before its `onclose` has fired.
    h.socket().readyState = 3;
    h.client.send({ type: "endTurn" });
    expect(h.client.snapshot().error).toBeNull();
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
  });

  it("R6914000 a later error replacing it is wiped by the next socket's first view as any other is", () => {
    const h = connected();
    h.client.send({ type: "endTurn" });
    h.socket().drop(1006);
    expect(h.client.snapshot().error).toBe(MAY_NOT_HAVE_GONE_THROUGH);
    h.runTimers();
    h.socket().drop(4401, "sign in first");
    expect(h.client.snapshot().error).toBe("sign in first");

    h.client.setToken("new");
    h.socket().open();
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.client.snapshot().error).toBeNull();
    expect(h.client.snapshot().errorCode).toBeNull();
  });
});

describe("R9561000 a move nothing answers", () => {
  /** An open socket that has delivered a view and just sent `concede`. */
  function moved(): Harness {
    const h = connected();
    h.socket().deliver({ type: "view", view: baseView() });
    h.client.send({ type: "concede" });
    return h;
  }

  const hellos = (socket: FakeSocket): number => socket.frames().filter((frame) => frame["type"] === "hello").length;

  it("R9561000 a move nothing answers sends one hello, then replaces the socket and says it may not have gone through", () => {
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
    h.socket().deliver({ type: "view", view: baseView() });
    expect(h.socket().frames().map((frame) => frame["type"])).toEqual(["hello"]);
    expect(h.client.snapshot()).toMatchObject({ connection: "open", error: ACTION_UNCONFIRMED_ERROR });
    expect(h.pending()).toBe(0);
  });

  it("R9561000 an ack, an error or any other frame in time sends no probe", () => {
    const answers = [
      (nonce: string): unknown => ({ type: "ack", nonce, seq: 1 }),
      (nonce: string): unknown => ({ type: "error", code: "illegal_action", message: "not your turn", nonce }),
      (): unknown => ({ type: "view", view: baseView() }),
      (): unknown => ({ type: "clock", now: 1, clocks: { turnDeadline: null, promptDeadline: null, graceDeadline: { p1: null, p2: null }, ceilingAt: 9 } }),
      (): unknown => ({ type: "a frame this client does not know" }),
    ];
    for (const answer of answers) {
      const h = moved();
      const nonce = (h.socket().frames().at(-1) as { nonce?: string; action?: { nonce: string } }).action?.nonce;
      h.socket().deliver(answer(nonce ?? ""));
      expect(h.pending()).toBe(0);
      h.runTimers();
      expect(hellos(h.socket())).toBe(1);
      expect(h.sockets).toHaveLength(1);
    }
  });

  it("R9561000 an answer after the probe but before its deadline keeps the socket", () => {
    const h = moved();
    h.runTimers();
    expect(h.pending()).toBe(1);
    h.socket().deliver({ type: "view", view: baseView() });

    expect(h.pending()).toBe(0);
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(h.socket().closedWith).toBeNull();
    expect(h.client.snapshot()).toMatchObject({ connection: "open", error: null });
  });

  it("R9561000 a second move does not restart the wait, and one made during the probe arms nothing", () => {
    const h = moved();
    h.client.send({ type: "concede" });
    expect(h.delays()).toEqual([WAKE_PROBE_MS]);
    expect(h.pending()).toBe(1);

    h.runTimers();
    h.client.send({ type: "concede" });
    expect(h.delays()).toEqual([WAKE_PROBE_MS, WAKE_PROBE_MS]);
    expect(h.pending()).toBe(1);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
  });

  it("R9561000 a page wake past the silence probes at once while a move waits", () => {
    const h = moved();
    h.wake();
    expect(hellos(h.socket())).toBe(1);
    expect(h.pending()).toBe(1);

    h.now(SILENCE_MS + 1);
    h.wake();
    expect(hellos(h.socket())).toBe(2);
    expect(h.pending()).toBe(1);
    h.wake();
    expect(hellos(h.socket())).toBe(2);

    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(h.client.snapshot().error).toBe(ACTION_UNCONFIRMED_ERROR);
  });

  it("R9561000 a close, a voided or finished match, a taken seat and a refusal leave no timer", () => {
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

  it("R9561000 a move that threw or was made offline arms nothing", () => {
    const threw = connected();
    threw.socket().refuseSends = true;
    threw.client.send({ type: "concede" });
    expect(threw.pending()).toBe(0);

    const offline = connected();
    offline.socket().readyState = 3;
    offline.client.send({ type: "concede" });
    expect(offline.pending()).toBe(0);
  });

  it("R9561000 a socket already closing when the wait ends is replaced at once", () => {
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

describe("pageWake", () => {
  it("#1969 letting go once the page is gone reaches for nothing, as when a test file's jsdom goes first", () => {
    const release = pageWake(() => undefined);
    try {
      vi.stubGlobal("window", undefined);
      vi.stubGlobal("document", undefined);
      expect(release).not.toThrow();
    } finally {
      vi.unstubAllGlobals();
    }
    release();
  });
});
