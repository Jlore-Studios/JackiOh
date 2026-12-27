// The `/ws/duos` client (#936 SPEC S6), one socket per co-op match. Rule 7: it sends intent and keeps the
// server's `DuosView` and `legal`, never computed here. The connection is `game/gameSocket.ts`'s: its token, `hello`,
// backoff, close codes and pending action. Handshake as `/ws/match`'s: the match id in the query string. Pings past
// the server's limit are not sent (B39), and the seat's own is kept so the board marks it for the sender.

import { useEffect, useMemo, useSyncExternalStore } from "react";

import type { CombatForecast, EmojiEmoteId } from "@jackioh/shared";
import { PING_RATE_LIMIT, PING_RATE_WINDOW_MS, PING_SHOW_MS } from "@jackioh/server-config";

import { economyField, type GameEconomy } from "../economy/xp.ts";
import { forecastField } from "../game/forecastField.ts";
import type { DuosActionBody } from "../wire/generated/DuosActionBody.ts";
import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import { INITIAL_SOCKET_STATE, createGameSocket, type GameConnection, type SocketSeams, type SocketState } from "../game/gameSocket.ts";
import { defaultMonotonic, isNumberOrNull, parseAckErrorFrame, parseLegalList, socketUrlFor } from "../game/net.ts";
import { matchSocketUrl, serverSocketUrl } from "../net/api.ts";
import type { PingKind, PingTarget, ReceivedPing } from "../net/duos.ts";
import { isSpectatorHand, spectatorEmoteOf } from "../sideline/wire.ts";
import { isRecord } from "../wire/json.ts";
import { DUOS_PINGS_KEPT } from "./config.ts";
import { isDuosSeat, isPingKind, parsePingTarget } from "./pings.ts";

const DUOS_PATH = "/ws/duos";

/** `/ws/match`'s URL with its path swapped, so one variable names the server. */
export function duosSocketUrl(base: string = matchSocketUrl()): string {
  return serverSocketUrl(DUOS_PATH, base);
}

// Frames (S6), parsed shallowly: the server shapes the view, the client only checks it is there.

/** Round clock and human seats' graces (epoch ms); team B's only while one runs (R3731002). */
export type DuosClockFrame = {
  now: number;
  roundDeadline: number | null;
  graceDeadlines: { a1: number | null; a2: number | null; b1: number | null; b2: number | null };
};

/** A clock frame and the local monotonic reading it landed at, so countdowns never read wall time. */
export type DuosClockReading = DuosClockFrame & { receivedAt: number };

export type DuosServerFrame =
  /** `jloreCapped`, `economy` and `forecast` (R3477000) are left off when none; a watcher's frame never carries a forecast. */
  | {
      type: "view";
      view: DuosView;
      legal: readonly DuosActionBody[] | null;
      jloreCapped: boolean;
      economy?: GameEconomy;
      forecast?: CombatForecast;
    }
  | { type: "ack"; nonce: string; seq: number }
  | { type: "error"; code: string; message: string; nonce?: string }
  | ({ type: "clock" } & DuosClockFrame)
  | { type: "teammate"; connected: boolean; aiPlaying: boolean }
  | { type: "ping"; from: DuosSeat; ping: PingKind; target: PingTarget }
  /** R2881000: how many friends watch (B51). */
  | { type: "watchers"; count: number }
  /** R2990001: a co-op watch socket's own emote hand; a seat is dealt none. */
  | { type: "spectatorHand"; emotes: readonly EmojiEmoteId[] }
  /** R2990000: a watcher's emote, relayed live. */
  | { type: "spectatorEmote"; watcher: string; emote: EmojiEmoteId };

/** Null for anything this client does not understand (it must not take the board down). */
export function parseDuosFrame(text: string): DuosServerFrame | null {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isRecord(parsed) || typeof parsed.type !== "string") return null;
  switch (parsed.type) {
    case "view":
      if (!isRecord(parsed.view)) return null;
      // R1483000: absent is false; a value that is not a boolean is no frame this client knows.
      if (parsed.jloreCapped !== undefined && typeof parsed.jloreCapped !== "boolean") return null;
      return {
        type: "view",
        view: parsed.view as unknown as DuosView,
        legal: parseLegalList<DuosActionBody>(parsed.legal, "kind"),
        jloreCapped: parsed.jloreCapped === true,
        ...economyField(parsed.economy),
        ...forecastField(parsed.forecast),
      };
    case "ack":
    case "error":
      return parseAckErrorFrame(parsed);
    case "clock": {
      const grace = parsed.graceDeadlines;
      if (typeof parsed.now !== "number" || !isNumberOrNull(parsed.roundDeadline) || !isRecord(grace)) return null;
      if (!isNumberOrNull(grace.a1) || !isNumberOrNull(grace.a2)) return null;
      // R3731002: team B's graces are there only while one runs; absent is none.
      const b1 = grace.b1 ?? null;
      const b2 = grace.b2 ?? null;
      if (!isNumberOrNull(b1) || !isNumberOrNull(b2)) return null;
      return {
        type: "clock",
        now: parsed.now,
        roundDeadline: parsed.roundDeadline,
        graceDeadlines: { a1: grace.a1, a2: grace.a2, b1, b2 },
      };
    }
    case "teammate":
      if (typeof parsed.connected !== "boolean" || typeof parsed.aiPlaying !== "boolean") return null;
      return { type: "teammate", connected: parsed.connected, aiPlaying: parsed.aiPlaying };
    case "ping": {
      const target = parsePingTarget(parsed.target);
      if (!isDuosSeat(parsed.from) || !isPingKind(parsed.ping) || target === null) return null;
      return { type: "ping", from: parsed.from, ping: parsed.ping, target };
    }
    case "watchers": {
      const count = parsed.count;
      if (typeof count !== "number" || !Number.isInteger(count) || count < 0) return null;
      return { type: "watchers", count };
    }
    case "spectatorHand":
      return isSpectatorHand(parsed.emotes) ? { type: "spectatorHand", emotes: parsed.emotes } : null;
    case "spectatorEmote": {
      const relayed = spectatorEmoteOf(parsed);
      return relayed === null ? null : { type: "spectatorEmote", ...relayed };
    }
    default:
      return null;
  }
}

export type DuosConnection = GameConnection;

export type DuosSnapshot = SocketState & {
  view: DuosView | null;
  /** The seat's legal actions as the server last listed them; never computed here (rule 7). */
  legal: readonly DuosActionBody[];
  /** R1483000: the daily Jlore cap held back this seat's Jlore; never worked out here. */
  jloreCapped: boolean;
  /** #1664: what the match paid this seat's person, or null. */
  economy: GameEconomy | null;
  /** R3477000: the engine's forecast of the offered attacks, or null; never computed here (rule 7). */
  forecast: CombatForecast | null;
  clock: DuosClockReading | null;
  /** B37: whether the teammate's socket is up, and whether the AI is playing their seat meanwhile. */
  teammate: { connected: boolean; aiPlaying: boolean } | null;
  /** The seat's own and the teammate's, newest last (B64). */
  pings: readonly ReceivedPing[];
  watchers: number;
  /** R2990000: `seq` makes repeats notify. */
  spectatorEmote: { watcher: string; emote: EmojiEmoteId; seq: number } | null;
};

export type DuosClient = {
  subscribe: (listener: () => void) => () => void;
  snapshot: () => DuosSnapshot;
  connect: () => void;
  send: (body: DuosActionBody) => void;
  /** One ping to the teammate (B39); dropped while the socket is down or past the rate limit. */
  sendPing: (ping: PingKind, target: PingTarget) => void;
  close: () => void;
  url: () => string;
  /** R1115000: the gate's token for the next handshake; after a 4401, a token other than the refused one opens one more socket. */
  setToken: (token: string) => void;
};

export type DuosClientOptions = SocketSeams & {
  matchId: string;
  baseUrl?: string;
};

const INITIAL: DuosSnapshot = {
  ...INITIAL_SOCKET_STATE,
  view: null,
  legal: [],
  jloreCapped: false,
  economy: null,
  forecast: null,
  clock: null,
  teammate: null,
  pings: [],
  watchers: 0,
  spectatorEmote: null,
};

export function createDuosClient(options: DuosClientOptions): DuosClient {
  const monotonic = options.monotonic ?? defaultMonotonic;
  const now = options.now ?? Date.now;
  const url = socketUrlFor(options.baseUrl ?? duosSocketUrl(), options.matchId);

  const listeners = new Set<() => void>();
  let snapshot: DuosSnapshot = INITIAL;
  const socket = createGameSocket({
    ...options,
    url,
    hello: { matchId: options.matchId },
    onText: (text) => {
      const frame = parseDuosFrame(text);
      if (frame !== null) handle(frame);
    },
    state: () => snapshot,
    patch,
    words: { signedOut: "Sign in again to play together.", refused: "the server refused this co-op socket" },
  });
  /** When this seat's last pings went out, for the server's own limit (B39). */
  let pingTimes: number[] = [];
  /** R2990000: repeated watcher emotes still notify. */
  let spectatorSeq = 0;

  function patch(next: Partial<DuosSnapshot>): void {
    snapshot = { ...snapshot, ...next };
    for (const listener of [...listeners]) listener();
  }

  function withPing(ping: ReceivedPing): readonly ReceivedPing[] {
    const live = snapshot.pings.filter((kept) => ping.at - kept.at < PING_SHOW_MS);
    return [...live, ping].slice(-DUOS_PINGS_KEPT);
  }

  function handle(frame: DuosServerFrame): void {
    switch (frame.type) {
      case "view": {
        patch({
          ...socket.viewed(),
          view: frame.view,
          // A view without `legal` does not blank an earlier legal-action list.
          ...(frame.legal === null ? {} : { legal: frame.legal }),
          jloreCapped: frame.jloreCapped,
          economy: frame.economy ?? null,
          forecast: frame.forecast ?? null,
        });
        return;
      }
      case "ack":
        socket.acked(frame.nonce);
        return;
      case "error":
        socket.refused(frame);
        return;
      case "clock":
        patch({
          clock: {
            now: frame.now,
            roundDeadline: frame.roundDeadline,
            graceDeadlines: frame.graceDeadlines,
            receivedAt: monotonic(),
          },
        });
        return;
      case "teammate":
        patch({ teammate: { connected: frame.connected, aiPlaying: frame.aiPlaying } });
        return;
      case "ping":
        patch({ pings: withPing({ from: frame.from, ping: frame.ping, target: frame.target, at: now() }) });
        return;
      case "watchers":
        patch({ watchers: frame.count });
        return;
      case "spectatorEmote":
        spectatorSeq += 1;
        patch({ spectatorEmote: { watcher: frame.watcher, emote: frame.emote, seq: spectatorSeq } });
        return;
      case "spectatorHand":
        // R2990001: a watch socket's alone; a seat is dealt none.
        return;
    }
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    snapshot: () => snapshot,
    connect: socket.connect,
    send: (body) => {
      socket.sendAction({ body });
    },
    sendPing: (ping, target) => {
      const current = socket.live();
      const seat = snapshot.view?.seat;
      if (current === null || seat === undefined) return;
      const at = now();
      pingTimes = pingTimes.filter((sent) => at - sent < PING_RATE_WINDOW_MS);
      if (pingTimes.length >= PING_RATE_LIMIT) return;
      pingTimes.push(at);
      try {
        current.send(JSON.stringify({ type: "ping", ping, target }));
      } catch {
        // Cosmetic: a ping lost with its socket is simply not seen.
        return;
      }
      patch({ pings: withPing({ from: seat, ping, target, at }) });
    },
    close: socket.close,
    url: () => url,
    setToken: socket.setToken,
  };
}

export type UseDuosMatchOptions = Omit<DuosClientOptions, "token" | "monotonic" | "now" | "timers" | "wake" | "random"> & {
  /** The bearer the gate resolved (R194), handed to the client as `useMatch` hands its own. */
  token: string;
};

export type UseDuosMatchResult = DuosSnapshot & {
  connect: () => void;
  send: (body: DuosActionBody) => void;
  sendPing: (ping: PingKind, target: PingTarget) => void;
  url: string;
};

export function useDuosMatch(options: UseDuosMatchOptions): UseDuosMatchResult {
  const { matchId, token, baseUrl, socketFactory } = options;
  const client = useMemo(
    () =>
      createDuosClient({
        matchId,
        ...(baseUrl === undefined ? {} : { baseUrl }),
        ...(socketFactory === undefined ? {} : { socketFactory }),
      }),
    [matchId, baseUrl, socketFactory],
  );
  // Before connect, so the first socket carries the gate's token; later ones reach it here (R1115000).
  useEffect(() => {
    client.setToken(token);
  }, [client, token]);
  useEffect(() => {
    client.connect();
    return () => {
      client.close();
    };
  }, [client]);
  const snapshot = useSyncExternalStore(client.subscribe, client.snapshot, client.snapshot);
  return { ...snapshot, connect: client.connect, send: client.send, sendPing: client.sendPing, url: client.url() };
}
