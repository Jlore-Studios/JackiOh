// R3214000: the tab's `/ws/social` client through a fake WebSocket, with manual timers, a manual clock
// and a manual page wake, as `game/net.test.ts` drives the match socket.

import { describe, expect, it } from "vitest";
import { WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL } from "@jackioh/server-config";

import { RECONNECT_DELAYS_MS, SILENT_SOCKET_MS, type SocketFactory, type Timers } from "../game/net.ts";
import { serverSocketUrl } from "../net/api.ts";
import { socketProtocols, tokenFromProtocols } from "../net/socketProtocols.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { SOCIAL_SOCKET_PATH, openSocialSocket, parseSocialPush, type SocialPush, type SocialSocket } from "./socialSocket.ts";

const SOCIAL = { type: "social", incoming: [], outgoing: [], unread: { "f-ann": 2 } };

type Harness = {
  client: SocialSocket;
  sockets: FakeSocket[];
  socket: () => FakeSocket;
  pushes: SocialPush[];
  lives: boolean[];
  setToken: (token: string | null) => void;
  runTimers: () => void;
  pending: () => number;
  delays: () => number[];
  now: (value: number) => void;
  /** R1441: the page wakes (its tab turns visible, the network comes back). */
  wake: () => void;
};

/**
 * `retryOnDown`: `onLive(false)` asks the socket to retry, as `socialPoll.ts`'s poll does through its tick.
 * `failOpens`: how many of the first opens the browser refuses to construct, as `game/net.test.ts`'s does.
 */
function harness(token: string | null = "tok-a", { retryOnDown = false, failOpens = 0 }: { retryOnDown?: boolean; failOpens?: number } = {}): Harness {
  const { factory: fakeFactory, sockets } = fakeSockets();
  let refusals = failOpens;
  const factory: SocketFactory = (url, protocols) => {
    if (refusals > 0) {
      refusals -= 1;
      throw new Error("the browser refused to construct the socket");
    }
    return fakeFactory(url, protocols);
  };
  let scheduled: { id: number; run: () => void }[] = [];
  const delays: number[] = [];
  let nextId = 1;
  let clock = 0;
  let current = token;
  let onWake: (() => void) | null = null;
  const pushes: SocialPush[] = [];
  const lives: boolean[] = [];
  let retrying: SocialSocket | null = null;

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

  const client = openSocialSocket({
    token: () => current,
    onPush: (push) => pushes.push(push),
    onLive: (live) => {
      lives.push(live);
      if (!live && retryOnDown) retrying?.retry();
    },
    socketFactory: factory,
    url: serverSocketUrl(SOCIAL_SOCKET_PATH, "ws://server.test/ws/match"),
    timers,
    random: () => 0,
    monotonic: () => clock,
    now: () => clock,
    wake: (handler) => {
      onWake = handler;
      return () => {
        onWake = null;
      };
    },
  });
  retrying = client;

  return {
    client,
    sockets,
    socket: () => {
      const last = sockets.at(-1);
      if (last === undefined) throw new Error("no socket was opened");
      return last;
    },
    pushes,
    lives,
    setToken: (next) => {
      current = next;
    },
    runTimers: () => {
      const due = scheduled;
      scheduled = [];
      for (const entry of due) entry.run();
    },
    pending: () => scheduled.length,
    delays: () => [...delays],
    now: (value) => {
      clock = value;
    },
    wake: () => {
      onWake?.();
    },
  };
}

function live(token = "tok-a", options: { retryOnDown?: boolean } = {}): Harness {
  const h = harness(token, options);
  h.socket().open();
  h.socket().deliver(SOCIAL);
  return h;
}

describe("R3214000 the social socket", () => {
  it("R3214000 offers the session's token on /ws/social and is live from its first social frame", () => {
    const h = harness("tok-a");
    expect(h.sockets).toHaveLength(1);
    const url = new URL(h.socket().url);
    expect(url.pathname).toBe("/ws/social");
    expect(h.socket().url).not.toContain("tok-a");
    expect(h.socket().protocols).toEqual(socketProtocols("tok-a"));
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-a");

    h.socket().open();
    h.socket().deliver({ type: "error", code: "forbidden", message: "sign in first" });
    expect(h.client.live(), "an open socket is not live before its read").toBe(false);
    expect(h.lives).toEqual([]);
    expect(h.pushes).toEqual([]);

    h.socket().deliver(SOCIAL);
    expect(h.client.live()).toBe(true);
    expect(h.lives).toEqual([true]);
    expect(h.pushes).toEqual([{ kind: "social", read: { incoming: [], outgoing: [], unread: { "f-ann": 2 } } }]);
    h.socket().deliver(SOCIAL);
    expect(h.lives, "live once, however many reads come").toEqual([true]);
    expect(h.socket().sent, "the tab says nothing unasked").toEqual([]);

    const { factory, sockets } = fakeSockets();
    const plain = openSocialSocket({ token: () => "tok-a", onPush: () => undefined, onLive: () => undefined, socketFactory: factory, wake: () => () => undefined });
    expect(new URL(sockets[0]?.url ?? "").pathname).toBe("/ws/social");
    plain.close();
  });

  it("R3214000 a dropped socket reopens on the match socket's backoff", () => {
    const h = live();
    const steps = RECONNECT_DELAYS_MS.length + 2;
    for (let drop = 0; drop < steps; drop += 1) {
      h.socket().drop(1006);
      expect(h.pending(), `drop ${String(drop)} waits one step`).toBe(1);
      h.runTimers();
      expect(h.sockets).toHaveLength(drop + 2);
    }
    const last = RECONNECT_DELAYS_MS.at(-1) ?? 0;
    expect(h.delays()).toEqual([...RECONNECT_DELAYS_MS, ...Array.from({ length: steps - RECONNECT_DELAYS_MS.length }, () => last)]);
    expect(h.lives, "the live socket's drop said so once").toEqual([true, false]);

    h.socket().open();
    h.socket().deliver(SOCIAL);
    h.socket().drop(1006);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);
    expect(h.lives).toEqual([true, false, true, false]);

    h.client.close();
    h.runTimers();
    expect(h.sockets).toHaveLength(steps + 1);
    expect(h.lives).toEqual([true, false, true, false]);
  });

  it("R3214000 a drop waits its backoff step even when the poll retries as the socket goes down", () => {
    const h = live("tok-a", { retryOnDown: true });
    h.socket().drop(1006);
    expect(h.lives).toEqual([true, false]);
    expect(h.sockets, "no socket before the step runs").toHaveLength(1);
    expect(h.pending()).toBe(1);
    h.client.retry();
    expect(h.sockets, "nor on a later retry while the step waits").toHaveLength(1);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(h.delays()).toEqual([RECONNECT_DELAYS_MS[0]]);

    // A refusal for the same token, then a retry as it goes down: nothing opens.
    h.socket().open();
    h.socket().deliver(SOCIAL);
    h.socket().drop(4403, "too many open tabs");
    expect(h.sockets).toHaveLength(2);
    expect(h.pending()).toBe(0);
  });

  it("R3214000 a 4401 reopens at once with a renewed token, and a refusal for the same token waits for another", () => {
    const h = live("tok-a");
    h.setToken("tok-b");
    h.socket().drop(4401, "sign in first");
    expect(h.sockets, "renewed before the close came: a new socket at once").toHaveLength(2);
    expect(h.pending()).toBe(0);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-b");
    expect(h.lives).toEqual([true, false]);

    h.socket().open();
    h.socket().drop(4401, "sign in first");
    expect(h.sockets, "the same token: nothing opens").toHaveLength(2);
    expect(h.pending()).toBe(0);
    h.client.retry();
    expect(h.sockets, "nor on a retry while the session holds that token").toHaveLength(2);

    h.setToken("tok-c");
    h.client.retry();
    expect(h.sockets).toHaveLength(3);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-c");
    h.client.retry();
    expect(h.sockets, "a retry with a socket open opens no second").toHaveLength(3);
  });

  it("R3214000 4429 is a drop and 4403 is final for its token", () => {
    const h = live("tok-a");
    h.socket().drop(4429, "too many requests; slow down");
    expect(h.pending(), "past the account's budget: the backoff").toBe(1);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-a");

    h.socket().open();
    h.socket().drop(4403, "too many open tabs");
    expect(h.pending()).toBe(0);
    h.client.retry();
    expect(h.sockets).toHaveLength(2);

    h.setToken("tok-b");
    h.client.retry();
    expect(h.sockets).toHaveLength(3);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-b");

    h.socket().open();
    h.setToken(null);
    h.socket().drop(1006);
    h.runTimers();
    h.client.retry();
    expect(h.sockets).toHaveLength(3);
  });

  it.each([
    ["the account", WS_CLOSE_ACCOUNT_FULL],
    ["the address", WS_CLOSE_ADDRESS_FULL],
  ])("a close for %s having no room for one more socket is a drop, retried with the same token", (_whose, code) => {
    const h = live("tok-a");
    h.socket().drop(code, "no room");
    expect(h.pending()).toBe(1);
    expect(h.lives.at(-1)).toBe(false);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-a");
  });

  it("R3214000 a frame after the session's token changed is never shown, and the socket opens again for the new one", () => {
    const h = live("tok-a");
    const first = h.socket();
    h.setToken("tok-b");
    first.deliver({ type: "chat", friendId: "f-ann" });
    expect(h.pushes, "a frame of the session the tab no longer holds is dropped").toHaveLength(1);
    expect(first.closedWith).toEqual({ code: 1000, reason: "session changed" });
    expect(h.sockets).toHaveLength(2);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-b");
    expect(h.lives).toEqual([true, false]);

    // A quiet socket is replaced by the poll's retry once the session holds another token.
    h.socket().open();
    h.socket().deliver(SOCIAL);
    h.setToken("tok-c");
    h.client.retry();
    expect(h.sockets).toHaveLength(3);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-c");
    expect(h.lives).toEqual([true, false, true, false]);

    h.socket().open();
    h.setToken(null);
    h.client.retry();
    expect(h.sockets).toHaveLength(3);
    expect(h.socket().closedWith).toEqual({ code: 1000, reason: "session changed" });
  });

  it("R3214000 a woken page probes a quiet socket with hello and replaces it if nothing answers", () => {
    const h = live();
    h.now(SILENT_SOCKET_MS);
    h.wake();
    expect(h.socket().sent, "heard from within the silence: no probe").toEqual([]);

    h.now(2 * SILENT_SOCKET_MS + 1);
    h.wake();
    expect(h.socket().frames()).toEqual([{ type: "hello" }]);
    expect(h.pending()).toBe(1);
    h.socket().deliver(SOCIAL);
    expect(h.pending(), "an answer keeps the socket").toBe(0);
    expect(h.sockets).toHaveLength(1);

    h.now(4 * SILENT_SOCKET_MS);
    h.wake();
    expect(h.socket().frames()).toEqual([{ type: "hello" }, { type: "hello" }]);
    const quiet = h.socket();
    h.runTimers();
    expect(quiet.closedWith).toEqual({ code: 1000, reason: "no answer" });
    expect(h.sockets, "replaced at once").toHaveLength(2);
    expect(h.lives).toEqual([true, false]);
    quiet.drop(1006);
    expect(h.pending(), "the stale socket's close is not heard").toBe(0);
  });

  it("R3214000 a restart's drain (1001) and a server fault (1011) are drops", () => {
    const h = live("tok-a");
    h.socket().drop(1001, "server restarting");
    expect(h.pending(), "the drain's close: the backoff").toBe(1);
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    expect(tokenFromProtocols(h.socket().protocols)).toBe("tok-a");

    h.socket().open();
    h.socket().drop(1011, "internal error");
    expect(h.pending(), "a server fault: the backoff too").toBe(1);
    h.runTimers();
    expect(h.sockets).toHaveLength(3);
    expect(h.lives).toEqual([true, false]);
  });

  it("R3214000 a drop while the wake probe waits cancels it, and a wake while the drop's step waits opens nothing before the step", () => {
    const h = live("tok-a");
    h.now(2 * SILENT_SOCKET_MS + 1);
    h.wake();
    expect(h.socket().frames()).toEqual([{ type: "hello" }]);
    expect(h.pending(), "the probe waits").toBe(1);

    h.socket().drop(1006);
    expect(h.pending(), "the probe is cancelled; only the drop's step waits").toBe(1);
    expect(h.delays().at(-1)).toBe(RECONNECT_DELAYS_MS[0]);

    h.now(4 * SILENT_SOCKET_MS);
    h.wake();
    expect(h.sockets, "a wake with no socket opens nothing").toHaveLength(1);
    expect(h.pending()).toBe(1);
    h.runTimers();
    expect(h.sockets, "the step opens the next one").toHaveLength(2);
    expect(h.pending()).toBe(0);
  });

  it("R3214000 a socket that never opened, or is already closing, is replaced at once when the page wakes (R1441)", () => {
    const h = harness("tok-a");
    const connecting = h.socket();
    h.now(SILENT_SOCKET_MS + 1);
    h.wake();
    expect(connecting.closedWith).toEqual({ code: 1000, reason: "no answer" });
    expect(connecting.sent, "no probe for a socket that never opened").toEqual([]);
    expect(h.sockets).toHaveLength(2);

    h.socket().open();
    h.socket().deliver(SOCIAL);
    const closing = h.socket();
    closing.readyState = 2;
    h.now(3 * SILENT_SOCKET_MS);
    h.wake();
    expect(closing.closedWith).toEqual({ code: 1000, reason: "no answer" });
    expect(closing.sent, "nor for one the browser is closing").toEqual([]);
    expect(h.sockets).toHaveLength(3);
    expect(h.pending()).toBe(0);
    expect(h.lives).toEqual([true, false]);
  });

  it("R3214000 a socket the browser cannot construct is retried on the backoff", () => {
    const h = harness("tok-a", { failOpens: 2 });
    expect(h.sockets, "the first open threw").toHaveLength(0);
    expect(h.pending()).toBe(1);
    h.client.retry();
    expect(h.sockets, "a retry waits for the step").toHaveLength(0);
    h.runTimers();
    expect(h.sockets, "so did the second").toHaveLength(0);
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(h.delays()).toEqual([RECONNECT_DELAYS_MS[0], RECONNECT_DELAYS_MS[1]]);
    expect(h.lives, "never live, so never said down").toEqual([]);
  });

  it("a frame with proto keys does not pollute (#4015)", () => {
    expect(parseSocialPush('{"type":"friends","__proto__":{"polluted":true}}')).toEqual({ kind: "friends" });
    expect(parseSocialPush('{"type":"nope","constructor":{"prototype":{"polluted":true}}}')).toBeNull();
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });

  it("R3214000 reads social, chat and friends frames and nothing else", () => {
    expect(parseSocialPush(JSON.stringify(SOCIAL))).toEqual({ kind: "social", read: { incoming: [], outgoing: [], unread: { "f-ann": 2 } } });
    expect(parseSocialPush(JSON.stringify({ type: "chat", friendId: "f-ann" }))).toEqual({ kind: "chat", friendId: "f-ann" });
    expect(parseSocialPush(JSON.stringify({ type: "friends" }))).toEqual({ kind: "friends" });
    for (const other of [
      JSON.stringify({ type: "chat" }),
      JSON.stringify({ type: "chat", friendId: 7 }),
      JSON.stringify({ type: "social", incoming: [], outgoing: [] }),
      JSON.stringify({ type: "social", incoming: {}, outgoing: [], unread: {} }),
      JSON.stringify({ type: "error", code: "forbidden", message: "sign in first" }),
      JSON.stringify({ type: "view" }),
      JSON.stringify([{ type: "friends" }]),
      "not json",
      42,
      null,
    ]) {
      expect(parseSocialPush(other), String(other)).toBeNull();
    }
  });

  it("R3730000 R3730005 reads a lobby's word and a friend's lobby invite, and nothing malformed", () => {
    expect(parseSocialPush(JSON.stringify({ type: "lobby", code: "K7Q2XM" }))).toEqual({ kind: "lobby", code: "K7Q2XM" });
    const from = { profileId: "f-ann", username: "Ann#1" };
    expect(parseSocialPush(JSON.stringify({ type: "lobbyInvite", code: "K7Q2XM", format: "coop", from }))).toEqual({
      kind: "lobbyInvite",
      code: "K7Q2XM",
      format: "coop",
      from,
    });
    for (const other of [
      JSON.stringify({ type: "lobby" }),
      JSON.stringify({ type: "lobbyInvite", code: "K7Q2XM", format: "trio", from }),
      JSON.stringify({ type: "lobbyInvite", code: "K7Q2XM", format: "duel", from: { profileId: "f-ann" } }),
      JSON.stringify({ type: "lobbyInvite", format: "duel", from }),
    ]) {
      expect(parseSocialPush(other), other).toBeNull();
    }
  });

  it("R5476000 a lobbyInviteGone frame parses, and one without a string code is null", () => {
    expect(parseSocialPush(JSON.stringify({ type: "lobbyInviteGone", code: "K7Q2XM" }))).toEqual({
      kind: "lobbyInviteGone",
      code: "K7Q2XM",
    });
    for (const other of [
      JSON.stringify({ type: "lobbyInviteGone" }),
      JSON.stringify({ type: "lobbyInviteGone", code: 7 }),
      JSON.stringify({ type: "lobbyInviteGone", code: null }),
    ]) {
      expect(parseSocialPush(other), other).toBeNull();
    }
  });

  it("R5535000 a notificationGone frame parses for a friend request or a daily challenge, and anything else is null", () => {
    for (const kind of ["friendRequest", "dailyChallenge"] as const) {
      expect(parseSocialPush(JSON.stringify({ type: "notificationGone", kind, subject: "req-1" }))).toEqual({
        kind: "notificationGone",
        notificationKind: kind,
        subject: "req-1",
      });
    }
    for (const other of [
      JSON.stringify({ type: "notificationGone", subject: "req-1" }),
      JSON.stringify({ type: "notificationGone", kind: "lobbyInvite", subject: "K7Q2XM" }),
      JSON.stringify({ type: "notificationGone", kind: "weather", subject: "req-1" }),
      JSON.stringify({ type: "notificationGone", kind: "friendRequest" }),
      JSON.stringify({ type: "notificationGone", kind: "friendRequest", subject: 7 }),
      JSON.stringify({ type: "notificationGone", kind: "dailyChallenge", subject: null }),
    ]) {
      expect(parseSocialPush(other), other).toBeNull();
    }
  });

  it("R5604000 a notificationGone frame parses for a replay share, and a missing subject is still null", () => {
    expect(parseSocialPush(JSON.stringify({ type: "notificationGone", kind: "replayShared", subject: "m-1" }))).toEqual({
      kind: "notificationGone",
      notificationKind: "replayShared",
      subject: "m-1",
    });
    for (const other of [
      JSON.stringify({ type: "notificationGone", kind: "replayShared" }),
      JSON.stringify({ type: "notificationGone", kind: "replayShared", subject: 7 }),
      JSON.stringify({ type: "notificationGone", kind: "replayShared", subject: null }),
    ]) {
      expect(parseSocialPush(other), other).toBeNull();
    }
  });

  it("R3731000 an invite to a 2v2 lobby parses", () => {
    const from = { profileId: "f-ann", username: "Ann#1" };
    expect(parseSocialPush(JSON.stringify({ type: "lobbyInvite", code: "K7Q2XM", format: "2v2", from }))).toEqual({
      kind: "lobbyInvite",
      code: "K7Q2XM",
      format: "2v2",
      from,
    });
  });

  it("R4039000 a notification frame parses, and the social frame keeps the feed's unread count", () => {
    const notification = {
      id: 42,
      kind: "dailyMove",
      actor: { profileId: "f-ann", username: "Ann#1" },
      subject: "m-1",
      payload: {},
      createdAt: 1_700_000_000_000,
      read: false,
    };
    expect(parseSocialPush(JSON.stringify({ type: "notification", notification }))).toEqual({ kind: "notification", notification });
    const gone = { ...notification, id: 43, kind: "replayShared", actor: null, subject: null };
    expect(parseSocialPush(JSON.stringify({ type: "notification", notification: gone }))).toEqual({ kind: "notification", notification: gone });
    expect(parseSocialPush(JSON.stringify({ ...SOCIAL, dailyWaiting: 1, notificationsUnread: 3 }))).toEqual({
      kind: "social",
      read: { incoming: [], outgoing: [], unread: { "f-ann": 2 }, dailyWaiting: 1, notificationsUnread: 3 },
    });
    for (const other of [
      JSON.stringify({ type: "notification" }),
      JSON.stringify({ type: "notification", notification: { ...notification, kind: "weather" } }),
      JSON.stringify({ type: "notification", notification: { ...notification, id: "42" } }),
      JSON.stringify({ type: "notification", notification: { ...notification, actor: { profileId: "f-ann" } } }),
      JSON.stringify({ type: "notification", notification: { ...notification, payload: null } }),
      JSON.stringify({ type: "notification", notification: { ...notification, read: "no" } }),
    ]) {
      expect(parseSocialPush(other), other).toBeNull();
    }
  });
});
