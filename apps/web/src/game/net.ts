// CLAUDE.md rule 7 / SPEC §9.1: this client sends intent and renders server views; it never computes legality (BUILD M5-T2).
// `MatchClocks` is structural across the deployable boundary (§9.2); view frames carry legal actions (BUILD §1, M6-T4).

import { useEffect, useMemo, useState, useSyncExternalStore } from "react";

import type { ActionBody, Aim, CombatForecast, EmojiEmoteId, EmoteId, FormatPick, PlayerId, PlayerView, PortraitId, PromptKind } from "@jackioh/shared";
import { FORMAT_ALL, isEmoteId, isFormat, isPortraitId, parseAim } from "@jackioh/shared";
import {
  MATCH_OVER_CLOSE_CODE,
  MATCH_VOIDED_CLOSE_CODE,
  POST_GAME_FRAME_VERSION,
  SEAT_TAKEN_CLOSE_CODE,
  WS_CLOSE_ACCOUNT_FULL,
  WS_CLOSE_ADDRESS_FULL,
  WS_CLOSE_FORBIDDEN,
  WS_CLOSE_NOT_FOUND,
  WS_CLOSE_UNAUTHORIZED,
  WS_PING_INTERVAL_SECONDS,
} from "@jackioh/server-config";

import { parseAutomated, type AutomatedSeats } from "../bots/automated.ts";
import type { CardCosmetics } from "../cards/cosmetics.ts";
import { createLoadoutsHolder, parseCardLoadouts, parseSeatPicks, type CardLoadouts, type SeatLoadouts } from "../cards/loadouts.ts";
import { economyField, type GameEconomy } from "../economy/xp.ts";
import { isEmoteHand } from "../emotes/hand.ts";
import { getMe, matchSocketUrl, type RematchStakes, type RematchStatusResponse, type SeriesView } from "../net/api.ts";
import { socketProtocols } from "../net/socketProtocols.ts";
import { isSpectatorHand, spectatorEmoteOf } from "../sideline/wire.ts";
import type { PostGameFrame } from "../wire/generated/PostGameFrame.ts";
import { isRecord } from "../wire/json.ts";
import { messageOf } from "../net/errors.ts";
import { MATCH_JOIN_RETRIES } from "./config.ts";
import { forecastField } from "./forecastField.ts";
import { tabIdle, watchIdle } from "./idle.ts";

/** BUILD M5-T3: the dev handle exists only outside a production build. */
const DEV_ONLY = import.meta.env.MODE !== "production";

// The wire, restated structurally

export type MatchClocks = {
  /** Epoch ms the active player's turn clock expires, or null while it is paused. */
  turnDeadline: number | null;
  /** Epoch ms the open prompt's own clock expires (R79), or null. */
  promptDeadline: number | null;
  /** Per-player disconnect grace deadlines (§9.5). */
  graceDeadline: { p1: number | null; p2: number | null };
  /** Epoch ms the hard ceiling is reached (R79). */
  ceilingAt: number;
};

/** `PromptMessage`, split on `forYou` exactly as §10.6 splits it. */
export type PromptFrame =
  | { forYou: true; pendingFor: PlayerId; choiceId: string; kind: PromptKind; deadline: number | null }
  | { forYou: false; pendingFor: PlayerId; deadline: number | null };

/** A `clock` frame plus the monotonic reading when it landed; deadline calculations never use wall time. */
export type ClockReading = { now: number; clocks: MatchClocks; receivedAt: number };

export function remainingMs(
  deadline: number | null | undefined,
  clock: Pick<ClockReading, "now" | "receivedAt"> | null,
  monotonic: () => number = defaultMonotonic,
): number | null {
  if (deadline === null || deadline === undefined) return null;
  if (clock === null) return null;
  const elapsed = Math.max(0, monotonic() - clock.receivedAt);
  return Math.max(0, deadline - clock.now - elapsed);
}

export function defaultMonotonic(): number {
  if (typeof performance !== "undefined" && typeof performance.now === "function") {
    return performance.now();
  }
  return Date.now();
}

// The socket seam

/** The WebSocket subset used here, for frame-level tests. */
export type SocketLike = {
  readonly readyState: number;
  send: (data: string) => void;
  close: (code?: number, reason?: string) => void;
  onopen: ((event: unknown) => void) | null;
  onmessage: ((event: { data: unknown }) => void) | null;
  onclose: ((event: { code: number; reason: string; wasClean: boolean }) => void) | null;
  onerror: ((event: unknown) => void) | null;
};

export type SocketFactory = (url: string, protocols: string[]) => SocketLike;

/** `WebSocket.OPEN`, spelled out so this module needs no DOM constant at runtime. Shared with `duos/socket.ts`. */
export const OPEN = 1;

export function browserSocket(url: string, protocols: string[]): SocketLike {
  return new WebSocket(url, protocols) as unknown as SocketLike;
}

/** Refusal close codes: settled answers, but for a match just paired (R9575000). */
export const REFUSAL_CLOSE_CODES: readonly number[] = [WS_CLOSE_UNAUTHORIZED, WS_CLOSE_FORBIDDEN, WS_CLOSE_NOT_FOUND];

/** R9577001: whose sockets are too many for the server to take one more: the account's, or its network's. */
export type SocketsFull = "account" | "address";

/** R9577001: what a close code says is full. Room comes back as tabs close, so the client says so and keeps trying. */
export function socketsFull(code: number): SocketsFull | null {
  if (code === WS_CLOSE_ACCOUNT_FULL) return "account";
  return code === WS_CLOSE_ADDRESS_FULL ? "address" : null;
}

/** R679: a voided match has no socket to reconnect to. */
export const VOIDED_CLOSE_CODE = MATCH_VOIDED_CLOSE_CODE;

/** R1115000: the refusal the server sends when the handshake's token does not verify (R148). */
export const UNAUTHORIZED_CLOSE_CODE = WS_CLOSE_UNAUTHORIZED;

/** A short backoff; the last entry repeats. Spec 05 reloads the page, so a resume is a fresh boot. */
export const RECONNECT_DELAYS_MS: readonly number[] = [250, 500, 1000, 2000, 5000];

/**
 * R1441: each backoff gains up to this fraction of itself, drawn at random, so every client a
 * server restart or a network blip dropped at once does not come back on the same beat. It only
 * adds time, so the first retry never comes before its 250 ms.
 */
export const RECONNECT_JITTER = 0.25;

/**
 * R1441: how long a socket may have said nothing before a woken page doubts it: the server's ping
 * interval, since the server pings that often and the browser answers without telling the page. A
 * socket that is still there but quiet (a long turn) is no reason to drop it.
 */
export const SILENT_SOCKET_MS = WS_PING_INTERVAL_SECONDS * 1000;

/**
 * R1441: how long a page waits for the answer to its probe (a `hello`, which the actor answers with a
 * full view) before it replaces the socket. R9561000: also how long a sent action may hear nothing
 * before that probe goes out.
 */
export const WAKE_PROBE_MS = 5000;

export type Timers = {
  setTimeout: (handler: () => void, ms: number) => unknown;
  clearTimeout: (handle: unknown) => void;
};

export const defaultTimers: Timers = {
  setTimeout: (handler, ms) => setTimeout(handler, ms),
  clearTimeout: (handle) => {
    clearTimeout(handle as ReturnType<typeof setTimeout>);
  },
};

/**
 * R1441: calls `handler` when the page may have been asleep or offline: its tab turns visible or the
 * network comes back (as `settings/accountSync.ts` listens for).
 */
export function pageWake(handler: () => void): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") return () => undefined;
  const onVisibility = (): void => {
    if (document.visibilityState === "visible") handler();
  };
  document.addEventListener("visibilitychange", onVisibility);
  window.addEventListener("online", handler);
  return () => {
    // A page gone by then has no listener left to remove: a test file's jsdom can go before a late timer (#1969).
    if (typeof window === "undefined" || typeof document === "undefined") return;
    document.removeEventListener("visibilitychange", onVisibility);
    window.removeEventListener("online", handler);
  };
}

/**
 * R8942000: calls `handler` when the network comes back (`online`), and not when a tab turns visible.
 * Unlike `pageWake`, the event says why, so a client may cut a waiting retry short on it.
 */
function onNetworkBack(handler: () => void): () => void {
  if (typeof window === "undefined") return () => undefined;
  window.addEventListener("online", handler);
  return () => {
    window.removeEventListener("online", handler);
  };
}

/**
 * R3205000: runs `read` every `everyMs`, except that a tick while the tab is hidden sends nothing. When
 * the tab shows again (or the network comes back, as `pageWake` has it) it reads once at once and the
 * pace starts over, so the next read is a full period later. R4691001: a tick while the tab is idle
 * (`watchIdle`: no input for `IDLE_QUIET_MS`) sends nothing either, and the first input reads at once and
 * starts the pace over. A poll that holds a place the server expires (the queue's ticket, R897000, a
 * pick, a room) must not use this: it keeps its own interval, or says through `keepRunning` when its tick
 * may run hidden or idle. Presentation only (CLAUDE.md rule 7). It returns what stops the timer and the
 * wakes.
 */
export function pollWhileVisible(
  read: () => void,
  everyMs: number,
  keepRunning: () => boolean = () => false,
): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") return () => undefined;
  let timer: ReturnType<typeof setInterval> | null = null;
  let idle = tabIdle();
  const start = (): void => {
    if (timer !== null) clearInterval(timer);
    timer = setInterval(() => {
      if ((document.visibilityState !== "hidden" && !idle) || keepRunning()) read();
    }, everyMs);
  };
  const wake = (): void => {
    read();
    start();
  };
  const stopWake = pageWake(wake);
  // A tab turning visible is `pageWake`'s to read for, so only input wakes the poll here.
  const stopIdle = watchIdle((next, cause) => {
    idle = next;
    if (!next && cause === "input" && document.visibilityState !== "hidden") wake();
  });
  start();
  return () => {
    stopWake();
    stopIdle();
    if (timer !== null) clearInterval(timer);
    timer = null;
  };
}

/**
 * R3576000: calls `onQuiet(true)` once the tab has stayed hidden for `afterMs`, and `onQuiet(false)` when
 * it shows again after that; a tab that shows sooner calls nothing. A page that starts hidden counts
 * from the call. R4691001: a tab idle for `IDLE_QUIET_MS` (`watchIdle`) is quiet too, until its next input
 * or until it turns visible. What holds the server awake for a tab nobody looks at or uses (its social
 * socket, its presence beat) lets go on the first and comes back on the second. Presentation only
 * (CLAUDE.md rule 7). It returns what stops the timer and the listeners.
 */
export function quietWhileAway(onQuiet: (quiet: boolean) => void, afterMs: number): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") return () => undefined;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let hiddenQuiet = false;
  let idle = tabIdle();
  let quiet = false;
  const update = (): void => {
    const next = hiddenQuiet || idle;
    if (next === quiet) return;
    quiet = next;
    onQuiet(next);
  };
  const arm = (): void => {
    if (timer !== null || hiddenQuiet) return;
    timer = setTimeout(() => {
      timer = null;
      hiddenQuiet = true;
      update();
    }, afterMs);
  };
  const onVisibility = (): void => {
    if (document.visibilityState === "hidden") {
      arm();
      return;
    }
    if (timer !== null) clearTimeout(timer);
    timer = null;
    hiddenQuiet = false;
    update();
  };
  document.addEventListener("visibilitychange", onVisibility);
  const stopIdle = watchIdle((next) => {
    idle = next;
    update();
  });
  if (document.visibilityState === "hidden") arm();
  update();
  return () => {
    document.removeEventListener("visibilitychange", onVisibility);
    stopIdle();
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };
}

export type WakeProbeTarget = {
  readonly readyState: number;
};

export type WakeProbeOptions<S extends WakeProbeTarget> = {
  socket: () => S | null;
  sendProbe: (socket: S) => void;
  replace: (socket: S) => void;
  disabled?: () => boolean;
  silentMs?: number;
  probeMs?: number;
  timers?: Timers;
  monotonic?: () => number;
  now?: () => number;
  wake?: (handler: () => void) => () => void;
  /** R8942000: what the client does when the network comes back, run after the probe's own wake. */
  networkBack?: () => void;
};

export type WakeProbe = {
  hear: () => void;
  cancel: () => void;
  /** R9561000: an action just went out; probe if nothing is heard within `probeMs`. */
  expectAnswer: () => void;
  listen: () => void;
  onWake: () => void;
  dispose: () => void;
};

/**
 * R1441: if the socket has been quiet past `silentMs` when the page wakes, sends a probe (`hello`).
 * If it does not answer within `probeMs`, replaces it. R9561000: so does an action nothing was heard
 * after for `probeMs`, however lately the socket spoke before it. The client calls `cancel` for every
 * frame, which ends either wait.
 */
export function createWakeProbe<S extends WakeProbeTarget>(options: WakeProbeOptions<S>): WakeProbe {
  const {
    socket,
    sendProbe,
    replace,
    disabled = () => false,
    silentMs = SILENT_SOCKET_MS,
    probeMs = WAKE_PROBE_MS,
    timers = defaultTimers,
    monotonic = defaultMonotonic,
    now = () => Date.now(),
    wake = pageWake,
    networkBack,
  } = options;

  let heardAt = 0;
  let heardWall = 0;
  let probe: unknown = null;
  /** R9561000: the timer in `probe` is the wait after an action; no probe has gone out yet. */
  let awaiting = false;
  let unwake: (() => void) | null = null;
  let unwatchNetwork: (() => void) | null = null;

  function hear(): void {
    heardAt = monotonic();
    heardWall = now();
  }

  function silentFor(): number {
    return Math.max(monotonic() - heardAt, now() - heardWall);
  }

  function cancel(): void {
    awaiting = false;
    if (probe === null) return;
    timers.clearTimeout(probe);
    probe = null;
  }

  function sendOrReplace(live: S): void {
    if (live.readyState !== OPEN) {
      replace(live);
      return;
    }
    try {
      sendProbe(live);
    } catch {
      replace(live);
      return;
    }
    probe = timers.setTimeout(() => {
      probe = null;
      if (socket() === live) replace(live);
    }, probeMs);
  }

  function onWake(): void {
    const live = socket();
    // R9561000: a waiting action does not hold the wake's probe back.
    if (disabled() || live === null || (probe !== null && !awaiting)) return;
    if (silentFor() <= silentMs) return;
    cancel();
    sendOrReplace(live);
  }

  function expectAnswer(): void {
    const live = socket();
    // R9561000: a wait or a probe already running is left as it is, so more taps never put it off.
    if (disabled() || live === null || probe !== null) return;
    awaiting = true;
    probe = timers.setTimeout(() => {
      cancel();
      if (socket() === live) sendOrReplace(live);
    }, probeMs);
  }

  function listen(): void {
    unwake ??= wake(onWake);
    // R8942000: added after `wake`, so for one `online` event `onWake` has already had its say.
    if (networkBack !== undefined) unwatchNetwork ??= onNetworkBack(networkBack);
  }

  function dispose(): void {
    cancel();
    unwake?.();
    unwake = null;
    unwatchNetwork?.();
    unwatchNetwork = null;
  }

  return { hear, cancel, expectAnswer, listen, onWake, dispose };
}

/**
 * R1441: a socket client's reconnect backoff: `RECONNECT_DELAYS_MS`, the last step repeating, each
 * step plus up to `RECONNECT_JITTER` of itself.
 */
export type Backoff = {
  /** Calls `open` after the next step, unless `disabled` holds or a step already waits. */
  schedule: () => void;
  /** Drops a waiting step. */
  cancel: () => void;
  /** Starts the steps over, as a socket that delivered a view does (R4250000). */
  reset: () => void;
  /** R8942000: if a step waits, drops it, starts the steps over and calls `open` now; else nothing. */
  retryNow: () => void;
};

export function createBackoff(open: () => void, disabled: () => boolean, timers: Timers, random: () => number): Backoff {
  let retry = 0;
  let pending: unknown = null;
  const cancel = (): void => {
    if (pending === null) return;
    timers.clearTimeout(pending);
    pending = null;
  };
  return {
    schedule: () => {
      if (disabled() || pending !== null) return;
      const step = RECONNECT_DELAYS_MS[Math.min(retry, RECONNECT_DELAYS_MS.length - 1)] ?? 0;
      const delay = Math.floor(step * (1 + RECONNECT_JITTER * random()));
      retry += 1;
      pending = timers.setTimeout(() => {
        pending = null;
        open();
      }, delay);
    },
    cancel,
    reset: () => {
      retry = 0;
    },
    retryNow: () => {
      if (pending === null) return;
      cancel();
      retry = 0;
      open();
    },
  };
}

/**
 * Lets go of `stale` without waiting for it (a dead peer never answers a close): drops its handlers,
 * runs `next`, then closes it with `reason`. R1441: a replace opens the successor in `next`, before
 * the old socket is closed, so the server meets the successor first when both reach it.
 */
export function letGo(stale: SocketLike, reason: string, next?: () => void): void {
  stale.onopen = null;
  stale.onmessage = null;
  stale.onerror = null;
  stale.onclose = null;
  next?.();
  try {
    stale.close(1000, reason);
  } catch {
    // Already gone.
  }
}

// Frame parsing: total and protocol-shaped

const isString = (value: unknown): value is string => typeof value === "string";

export const isNumberOrNull = (value: unknown): value is number | null =>
  value === null || typeof value === "number";

const isStakesOrNull = (value: unknown): value is RematchStakes | null => value === null || value === 1 || value === 2;

/**
 * Reads a view frame's `legal` list shallowly (§9.3, §13): an entry is kept when it carries the
 * client's action key (`type` in 1v1, `kind` in Duos); validation here would duplicate the engine's
 * action union. A list that is no array is null, never `[]`: a view without `legal` keeps the
 * earlier list, it does not blank it. Null never reaches state; it means "keep earlier". Shared
 * with `duos/socket.ts` (SPEC §13 S6).
 */
export function parseLegalList<T>(value: unknown, key: "type" | "kind"): readonly T[] | null {
  if (!Array.isArray(value)) return null;
  const out: T[] = [];
  for (const entry of value) {
    if (isRecord(entry) && isString(entry[key])) out.push(entry as unknown as T);
  }
  return out;
}

/** An `ack` frame: the actor accepted the send with this nonce at the log seq it wrote (SPEC §9.3). */
export type AckFrame = { type: "ack"; nonce: string; seq: number };

/** An `error` frame: the reducer's reason, relayed verbatim; a missing nonce answers no send. */
export type ErrorFrame = { type: "error"; code: string; message: string; nonce?: string };

/**
 * Parses an `ack` or `error` frame from an already-checked record (SPEC §9.3, R6914000): `nonce`
 * a string, `seq` a number; `code`/`message` strings with an optional string `nonce`. Anything
 * else is null, an unknown frame that must not take the board down. Fields are picked, never
 * spread, so `__proto__`/`constructor` keys stay dropped. Shared with `duos/socket.ts`.
 */
export function parseAckErrorFrame(value: Record<string, unknown>): AckFrame | ErrorFrame | null {
  switch (value.type) {
    case "ack":
      if (!isString(value.nonce) || typeof value.seq !== "number") return null;
      return { type: "ack", nonce: value.nonce, seq: value.seq };
    case "error":
      if (!isString(value.code) || !isString(value.message)) return null;
      return {
        type: "error",
        code: value.code,
        message: value.message,
        ...(isString(value.nonce) ? { nonce: value.nonce } : {}),
      };
    default:
      return null;
  }
}

function parseClocks(value: unknown): MatchClocks | null {
  if (!isRecord(value)) return null;
  const grace = value.graceDeadline;
  if (!isRecord(grace)) return null;
  if (!isNumberOrNull(value.turnDeadline) || !isNumberOrNull(value.promptDeadline)) return null;
  if (!isNumberOrNull(grace.p1) || !isNumberOrNull(grace.p2)) return null;
  if (typeof value.ceilingAt !== "number") return null;
  return {
    turnDeadline: value.turnDeadline,
    promptDeadline: value.promptDeadline,
    graceDeadline: { p1: grace.p1, p2: grace.p2 },
    ceilingAt: value.ceilingAt,
  };
}

export type ServerFrame =
  | {
      type: "view";
      view: PlayerView;
      legal: readonly ActionBody[] | null;
      jloreCapped: boolean;
      economy?: GameEconomy;
      /** R3477000: the engine's forecast of this seat's attacks; a watcher's frame has none. */
      forecast?: CombatForecast;
    }
  | { type: "ack"; nonce: string; seq: number }
  | { type: "error"; code: string; message: string; nonce?: string }
  | { type: "prompt"; prompt: PromptFrame }
  | { type: "clock"; now: number; clocks: MatchClocks }
  /** R642: both portraits. R1342: the account's dealt emote hand, if any. */
  | { type: "portraits"; p1: PortraitId; p2: PortraitId; emotes: EmoteId[] | null; format: FormatPick; automated: AutomatedSeats | null }
  /** R643: an emote the opponent sent, relayed by the actor. */
  | { type: "emote"; from: PlayerId; emote: EmoteId }
  /** R738: what the opponent is aiming at now, or null when its aim has ended. */
  | { type: "aim"; from: PlayerId; aim: Aim | null }
  /** R2739001: the option of the opponent's card picker under its pointer or focus, or null when none is. */
  | { type: "choiceHover"; from: PlayerId; index: number | null }
  /** #936 B51: how many friends are watching this match, sent when the count changes. */
  | { type: "watchers"; count: number }
  /** R1834003: both seats' frozen picks (R1834002), on every join and hello, before the view. */
  | { type: "loadouts"; seats: Record<PlayerId, CardCosmetics>; automated: AutomatedSeats | null }
  /** R1834003: the picks of one seat's cards the view before it newly showed. */
  | { type: "cardLoadouts"; cards: CardLoadouts }
  /** R2990001: a watch socket's own emote hand, sent to that watcher alone. */
  | { type: "spectatorHand"; emotes: readonly EmojiEmoteId[] }
  /** R2990000: a watcher's emote, relayed live to both seats and to the match's other watchers. */
  | { type: "spectatorEmote"; watcher: string; emote: EmojiEmoteId }
  /** R3213000: this seat's rematch status, as its `GET /api/matches/:id/rematch` answers it. */
  | (Extract<PostGameFrame, { type: "rematch" }> & Pick<RematchStatusResponse, "youOffered" | "opponentOffer">)
  /** R3213000: this seat's view of the game's series, as its `GET /api/matches/:id/series` answers it. */
  | (Omit<Extract<PostGameFrame, { type: "series" }>, "series"> & { series: SeriesView });

export type { AutomatedSeats };

/** Parse one text frame; unknown frames must not take the board down. */
export function parseServerFrame(text: string): ServerFrame | null {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isRecord(parsed) || !isString(parsed.type)) return null;

  switch (parsed.type) {
    case "view": {
      // §10.8: the server shapes PlayerView; the client only checks its presence.
      if (!isRecord(parsed.view)) return null;
      // R1483000: absent is false; a value that is not a boolean is no frame this client knows.
      if (parsed.jloreCapped !== undefined && typeof parsed.jloreCapped !== "boolean") return null;
      return {
        type: "view",
        view: parsed.view as unknown as PlayerView,
        legal: parsed.legal === undefined ? null : parseLegalList<ActionBody>(parsed.legal, "type"),
        jloreCapped: parsed.jloreCapped === true,
        ...economyField(parsed.economy),
        ...forecastField(parsed.forecast),
      };
    }
    case "ack":
    case "error":
      return parseAckErrorFrame(parsed);
    case "prompt": {
      const pendingFor = parsed.pendingFor;
      if (pendingFor !== "p1" && pendingFor !== "p2") return null;
      const deadline = isNumberOrNull(parsed.deadline) ? parsed.deadline : null;
      if (parsed.forYou === true) {
        if (!isString(parsed.choiceId) || !isString(parsed.kind)) return null;
        return {
          type: "prompt",
          prompt: {
            forYou: true,
            pendingFor,
            choiceId: parsed.choiceId,
            kind: parsed.kind as PromptKind,
            deadline,
          },
        };
      }
      return { type: "prompt", prompt: { forYou: false, pendingFor, deadline } };
    }
    case "clock": {
      const clocks = parseClocks(parsed.clocks);
      if (clocks === null || typeof parsed.now !== "number") return null;
      return { type: "clock", now: parsed.now, clocks };
    }
    case "portraits": {
      if (!isPortraitId(parsed.p1) || !isPortraitId(parsed.p2)) return null;
      // R1342: absent or null means no dealt hand.
      const emotes = parsed.emotes ?? null;
      if (emotes !== null && !isEmoteHand(emotes)) return null;
      // R6371000: the game's format, public, `"all"` when absent; a drawn Random format arrives as the one drawn.
      const format = parsed.format ?? FORMAT_ALL;
      if (format !== FORMAT_ALL && !isFormat(format)) return null;
      return { type: "portraits", p1: parsed.p1, p2: parsed.p2, emotes, format, automated: parseAutomated(parsed.automated) };
    }
    case "emote": {
      if (!isEmoteId(parsed.emote)) return null;
      const from = parsed.from;
      if (from !== "p1" && from !== "p2") return null;
      return { type: "emote", from, emote: parsed.emote };
    }
    case "aim": {
      const aim = parseAim(parsed.aim);
      const from = parsed.from;
      if (aim === undefined || (from !== "p1" && from !== "p2")) return null;
      return { type: "aim", from, aim };
    }
    case "choiceHover": {
      const { from, index } = parsed;
      if (from !== "p1" && from !== "p2") return null;
      if (index !== null && !(typeof index === "number" && Number.isInteger(index) && index >= 0)) return null;
      return { type: "choiceHover", from, index };
    }
    case "watchers": {
      const count = parsed.count;
      if (typeof count !== "number" || !Number.isInteger(count) || count < 0) return null;
      return { type: "watchers", count };
    }
    case "loadouts": {
      const seats = parseSeatPicks(parsed);
      return seats === null ? null : { type: "loadouts", seats, automated: parseAutomated(parsed.automated) };
    }
    case "cardLoadouts": {
      const cards = parseCardLoadouts(parsed);
      return cards === null ? null : { type: "cardLoadouts", cards };
    }
    case "spectatorHand":
      return isSpectatorHand(parsed.emotes) ? { type: "spectatorHand", emotes: parsed.emotes } : null;
    case "spectatorEmote": {
      const relayed = spectatorEmoteOf(parsed);
      return relayed === null ? null : { type: "spectatorEmote", ...relayed };
    }
    // R3213000: a post-game frame of another version, or with a field this client does not know, is no
    // frame, so the screen polls as it would without one.
    case "rematch": {
      const { v, youOffered, opponentOffer, opponentHere, matchId, mode } = parsed;
      if (v !== POST_GAME_FRAME_VERSION || !isStakesOrNull(youOffered) || !isStakesOrNull(opponentOffer)) return null;
      if (typeof opponentHere !== "boolean" || !(matchId === null || isString(matchId))) return null;
      if (mode !== "bo1" && mode !== "random") return null;
      return { type: "rematch", v, youOffered, opponentOffer, opponentHere, matchId, mode };
    }
    case "series": {
      const { v, series } = parsed;
      if (v !== POST_GAME_FRAME_VERSION || !isRecord(series) || !isString(series.id)) return null;
      // The server shapes the view; the client checks its id alone, as `SeriesBanner.tsx`'s read does.
      return { type: "series", v, series: series as unknown as SeriesView };
    }
    default:
      return null;
  }
}

// Nonces (SPEC §9.3)

let nonceCounter = 0;

/**
 * R6914000: the error line when the socket dropped after an action went out with no ack or error
 * frame back: the move may have landed, so it says to check the board, and nothing resends it. Its
 * `errorCode` stays "transport" (`net/abandon.ts` reads any other code as the server refusing).
 */
export const ACTION_UNCONFIRMED_ERROR =
  "Your last move may not have gone through. Check the board and send it again if needed.";

/** The error line when the server closes the match socket with no reason of its own (`routes/match.tsx` shows its own words, not this). */
export const SOCKET_REFUSED_ERROR = "the server refused this match socket";

/**
 * The error line when a tap finds the match socket down: the move was not sent because there is
 * no connection. Its `errorCode` stays "offline". Shared with `duos/socket.ts` so the sentence,
 * its code and its translation stay in step.
 */
export const NOT_CONNECTED_ERROR = "You're not connected to the match, so your move wasn't sent.";

/**
 * R6914000: the nonce of the last action sent that no ack or error frame has answered; null when
 * none. Each client constructs its own: sharing one across matches would leak a pending send from
 * one board into another. The helpers below are the one copy of the say-once rule both boards use.
 */
export type PendingSend = { unanswered: string | null };

/** One client's pending send, empty. */
export function createPendingSend(): PendingSend {
  return { unanswered: null };
}

/** R6914000: what a drop adds to its patch when an action went unanswered; it says so once. */
export function unconfirmedPatch(
  pending: PendingSend,
): { error: string; errorCode: string } | Record<string, never> {
  if (pending.unanswered === null) return {};
  pending.unanswered = null;
  return { error: ACTION_UNCONFIRMED_ERROR, errorCode: "transport" };
}

/**
 * R9862000: whether a tap made while the socket is down keeps the line already on
 * screen instead of writing the not-connected one. A `refused`, `elsewhere` or
 * `closed` connection carries its own wording (R1115000, R3767000, R679, R3694000),
 * so a tap there writes nothing, whatever the error is — R3767000's `elsewhere`
 * shows no error at all. Anywhere else (`connecting`, `reconnecting`, or `open`
 * read in the closing race before `onclose` fires) the tap writes the not-connected
 * line only when no error shows, or the shown code is `transport` or `offline`; any
 * other shown code (a refusal or a just-refused move the next tap would clobber)
 * is kept, since errors stay until a view, an ack, a send or a refusal replaces them.
 * R6914000 is unchanged: a pending unanswered send still swallows the tap silently.
 */
export function shouldKeepSettledError(
  connection: ConnectionState,
  error: string | null,
  errorCode: string | null,
): boolean {
  if (connection === "refused" || connection === "elsewhere" || connection === "closed") return true;
  if (error === null) return false;
  return errorCode !== "transport" && errorCode !== "offline";
}

/**
 * R6914000: only the ack answering the pending send clears it; an ack for an older send leaves
 * the newer one pending, so a later drop still warns.
 */
export function clearPendingSendOnAck(pending: PendingSend, nonce: string): void {
  if (nonce === pending.unanswered) pending.unanswered = null;
}

/**
 * R6914000: as an ack does, an error naming an older send leaves the newer one pending; one with
 * no nonce (no send to answer) or the pending send's clears it.
 */
export function clearPendingSendOnError(pending: PendingSend, nonce: string | undefined): void {
  if (nonce === undefined || nonce === pending.unanswered) pending.unanswered = null;
}

/** Unique within a tab and across reconnects; well under `MAX_NONCE_LENGTH` (128). */
export function nextNonce(): string {
  nonceCounter += 1;
  const random = Math.random().toString(36).slice(2, 10);
  return `c${Date.now().toString(36)}-${String(nonceCounter)}-${random}`;
}

// The client

export type ConnectionState =
  /** A socket is being opened, or a backoff is waiting to open one. */
  | "connecting"
  /** The socket is open and `hello` has been sent. */
  | "open"
  /** The socket dropped and a reconnect is pending. */
  | "reconnecting"
  /** The server refused this socket (4401/4403/4404); no reconnect will be attempted, but a 4401 is final only for the token it refused (R1115000), and a match the account still names is tried again first (R9575000). */
  | "refused"
  /** `close()` was called, or the server closed the socket with VOIDED_CLOSE_CODE (R679) or MATCH_OVER_CLOSE_CODE (R3694000): the match is gone, and nothing reopens it until `connect()`. */
  | "closed"
  /** R3767000: another tab or device took this seat (SEAT_TAKEN_CLOSE_CODE). No reconnect and no backoff, with the last view kept; `connect()` (Play here) opens one socket and takes the seat back. */
  | "elsewhere";

/** `"none"` leaves the board read-only until a server view provides legal actions. */
export type LegalSource = "none" | "view";

export type MatchSnapshot = {
  connection: ConnectionState;
  /** R9577001: why the server last turned this seat's socket away while the client keeps trying; null once a view comes or a socket ends any other way. */
  full: SocketsFull | null;
  view: PlayerView | null;
  /** Empty until a server sends one; never computed here (CLAUDE.md rule 7, BUILD M5-T2). */
  legal: readonly ActionBody[];
  legalSource: LegalSource;
  /**
   * R1483000: whether the last view said the daily Jlore cap held back this account's Jlore for the
   * finished match; the page never works it out.
   */
  jloreCapped: boolean;
  /**
   * #1664: what the finished match paid this account, from the last view that carried it. Null
   * before the result is written, for a seat the server paid nothing and after a view without it.
   */
  economy: GameEconomy | null;
  /**
   * R3477000: the engine's forecast of this seat's attacks, from the last view; null before one and after a
   * view without it. Never computed here (CLAUDE.md rule 7).
   */
  forecast: CombatForecast | null;
  /** The last `error` frame's message, relayed verbatim (§9.3), or null. */
  error: string | null;
  /** The last `error` frame's code, for a caller that wants to branch without parsing prose. */
  errorCode: string | null;
  clock: ClockReading | null;
  /** The last `prompt` frame. The board renders `view.pending`; this carries R79's deadline. */
  prompt: PromptFrame | null;
  /** The last `ack`: the nonce the actor accepted and the log seq it wrote it at. */
  ack: { nonce: string; seq: number } | null;
  /** R642: both seats' portraits, null until the first `portraits` frame arrives. */
  portraits: { p1: PortraitId; p2: PortraitId } | null;
  /** R7859002: the seats a bot token drives, from the last `portraits` or `loadouts` frame; null when none is marked. */
  automated: AutomatedSeats | null;
  /** R6371000: the format this game's random decks were dealt in, from the last `portraits` frame; "all" until one names it. */
  format: FormatPick;
  /** R1342: this account's own emote hand, from the last `portraits` frame; null until one deals it. */
  emoteHand: EmoteId[] | null;
  /** R643: the last opponent emote; `seq` makes repeats notify. */
  emote: { from: PlayerId; emote: EmoteId; seq: number } | null;
  /** R2990000: the last watcher's emote relayed to this seat; `seq` makes repeats notify. */
  spectatorEmote: { watcher: string; emote: EmojiEmoteId; seq: number } | null;
  /** R738: the opponent's aim as last relayed; null when none is up or the socket has dropped. */
  aim: { from: PlayerId; aim: Aim } | null;
  /**
   * R2739001: the option of the opponent's card picker under its pointer as last relayed; null when
   * none is, or the socket has dropped.
   */
  choiceHover: { from: PlayerId; index: number } | null;
  /** #936 B51: the last `watchers` frame's count; 0 until one arrives. */
  watchers: number;
  /**
   * R1834003: both seats' frozen loadouts, the card picks every `cardLoadouts` frame sent merged in;
   * null until the first `loadouts` frame.
   */
  loadouts: SeatLoadouts | null;
  /**
   * R3213000: this seat's rematch status, the open socket's last `rematch` frame; null before one
   * arrives and once the socket drops.
   */
  rematch: RematchStatusResponse | null;
  /**
   * R3213000: this seat's view of the game's series, the open socket's last `series` frame; null before
   * one arrives and once the socket drops.
   */
  series: SeriesView | null;
};

export type MatchClient = {
  subscribe: (listener: () => void) => () => void;
  snapshot: () => MatchSnapshot;
  /** Open the socket now, cutting short a waiting backoff (idempotent while a socket is open or opening). */
  connect: () => void;
  /** Send one action. The nonce is minted here; `playerId` is never sent (the actor stamps it). */
  send: (body: ActionBody) => void;
  /** R643: send one emote without nonce or ack. */
  sendEmote: (emote: EmoteId) => void;
  /** R738: tell the opponent what this seat is aiming at (null: the aim ended). Never answered. */
  sendAim: (aim: Aim | null) => void;
  /** R2739001: tell the opponent which option of this seat's card picker is hovered (null: none). Never answered. */
  sendChoiceHover: (index: number | null) => void;
  /** Close for good: no reconnect until `connect()` is called again. */
  close: () => void;
  /** The URL the next socket will open, for a diagnostic panel. */
  url: () => string;
  /** R194: changes the token for the next handshake without reopening a healthy socket; after a 4401, a token other than the refused one opens one more socket (R1115000). */
  setToken: (token: string) => void;
};

export type MatchClientOptions = {
  matchId: string;
  token: string;
  baseUrl?: string;
  /** Test seam. Defaults to the browser's `WebSocket`. */
  socketFactory?: SocketFactory;
  /** Test seam. Defaults to `setTimeout` / `clearTimeout`. */
  timers?: Timers;
  /** Test seam for the monotonic reading stamped on every `clock` frame. */
  monotonic?: () => number;
  /** Test seam for what wakes a sleeping page (R1441). */
  wake?: (handler: () => void) => () => void;
  /** Test seam for the reconnect jitter (R1441), a draw in [0, 1). Defaults to `Math.random`. */
  random?: () => number;
  /**
   * R9575000: whether the token's account still names this match. A 4403 or 4404 before the first view asks it
   * and is retried while it does; without it, every refusal is final.
   */
  accountNames?: (token: string) => Promise<boolean>;
};

const EMPTY_LEGAL: readonly ActionBody[] = [];

const INITIAL: MatchSnapshot = {
  connection: "connecting",
  full: null,
  view: null,
  legal: EMPTY_LEGAL,
  legalSource: "none",
  jloreCapped: false,
  economy: null,
  forecast: null,
  error: null,
  errorCode: null,
  clock: null,
  prompt: null,
  ack: null,
  portraits: null,
  automated: null,
  format: FORMAT_ALL,
  emoteHand: null,
  emote: null,
  spectatorEmote: null,
  aim: null,
  choiceHover: null,
  watchers: 0,
  loadouts: null,
  rematch: null,
  series: null,
};

/**
 * The address names the match only; the token is offered as a subprotocol (SURFACE §11.3, R1379000),
 * since a browser cannot set a WebSocket's authorization header and an address is kept by logs.
 */
export function socketUrlFor(baseUrl: string, matchId: string): string {
  try {
    const url = new URL(baseUrl);
    url.searchParams.set("matchId", matchId);
    return url.toString();
  } catch {
    // Relative test URLs still need their query string.
    const separator = baseUrl.includes("?") ? "&" : "?";
    return `${baseUrl}${separator}matchId=${encodeURIComponent(matchId)}`;
  }
}

export function createMatchClient(options: MatchClientOptions): MatchClient {
  const factory = options.socketFactory ?? browserSocket;
  const timers = options.timers ?? defaultTimers;
  const monotonic = options.monotonic ?? defaultMonotonic;
  const wake = options.wake ?? pageWake;
  const random = options.random ?? Math.random;
  const base = options.baseUrl ?? matchSocketUrl();
  let token = options.token;

  const listeners = new Set<() => void>();
  let snapshot: MatchSnapshot = INITIAL;
  let socket: SocketLike | null = null;
  /** A deliberate close must not reconnect. */
  let stopped = false;
  const backoff = createBackoff(open, () => stopped, timers, random);
  /** R643: repeated emotes still notify. */
  let emoteSeq = 0;
  /** R2990000: and so do a watcher's. */
  let spectatorSeq = 0;
  /** Set when a socket is created; its first `view` proves the server answered (§9.5), so an error from before it is stale. */
  let awaitingFirstView = false;
  /** R6914000: the nonce of the last action sent that no ack or error frame has answered; null when none. */
  const pending = createPendingSend();
  /** R1115000: the token a 4401 refused while the client stays refused for it; null otherwise. */
  let refusedToken: string | null = null;
  /** R9575000: the sockets still to open for a match refused before its first view. */
  let joinRetries = MATCH_JOIN_RETRIES;
  /** R9575000: the account read a refusal waits on; a socket opened or a close meanwhile drops it. */
  let asking: object | null = null;
  /** R1834003: the frames' loadouts, kept apart so card picks sent before the first `loadouts` are not lost. */
  const loadouts = createLoadoutsHolder();

  const wakeProbe = createWakeProbe({
    socket: () => socket,
    sendProbe: (live) => live.send(JSON.stringify({ type: "hello", token, matchId: options.matchId })),
    replace: (live) => replace(live),
    disabled: () => stopped,
    timers,
    monotonic,
    wake,
    // R8942000: no settled state leaves a step waiting, so this opens nothing once refused, voided,
    // over, elsewhere or closed.
    networkBack: backoff.retryNow,
  });

  function emit(): void {
    for (const listener of [...listeners]) listener();
  }

  function patch(next: Partial<MatchSnapshot>): void {
    snapshot = { ...snapshot, ...next };
    emit();
  }

  function handleFrame(frame: ServerFrame): void {
    switch (frame.type) {
      case "view": {
        const fresh = awaitingFirstView;
        awaitingFirstView = false;
        // R4250000: only a delivered view proves the server answered, so only it starts the
        // backoff over; a socket refused after the upgrade climbs the steps, as one that never
        // opened does. The device's `online` alone also starts it over (R8942000).
        if (fresh) backoff.reset();
        patch({
          view: frame.view,
          full: null,
          jloreCapped: frame.jloreCapped,
          economy: frame.economy ?? null,
          forecast: frame.forecast ?? null,
          // A view without `legal` does not blank an earlier legal-action array.
          ...(frame.legal === null ? {} : { legal: frame.legal, legalSource: "view" as const }),
          // R6914000: but not the may-not-have-gone-through error while it is still the line, which only an answer or a send clears.
          ...(fresh && snapshot.error !== ACTION_UNCONFIRMED_ERROR ? { error: null, errorCode: null } : {}),
        });
        return;
      }
      case "ack":
        // The patch stays unconditional: an ack clears the refusal on screen even with nothing pending.
        clearPendingSendOnAck(pending, frame.nonce);
        patch({ ack: { nonce: frame.nonce, seq: frame.seq }, error: null, errorCode: null });
        return;
      case "error":
        // The message shows either way.
        clearPendingSendOnError(pending, frame.nonce);
        // §9.3: relay the reducer's reason verbatim.
        patch({ error: frame.message, errorCode: frame.code });
        return;
      case "prompt":
        patch({ prompt: frame.prompt });
        return;
      case "clock":
        patch({ clock: { now: frame.now, clocks: frame.clocks, receivedAt: monotonic() } });
        return;
      case "portraits":
        patch({ portraits: { p1: frame.p1, p2: frame.p2 }, emoteHand: frame.emotes, format: frame.format, automated: frame.automated });
        return;
      case "emote":
        emoteSeq += 1;
        patch({ emote: { from: frame.from, emote: frame.emote, seq: emoteSeq } });
        return;
      case "aim":
        patch({ aim: frame.aim === null ? null : { from: frame.from, aim: frame.aim } });
        return;
      case "choiceHover":
        patch({ choiceHover: frame.index === null ? null : { from: frame.from, index: frame.index } });
        return;
      case "watchers":
        patch({ watchers: frame.count });
        return;
      case "loadouts":
        patch({ loadouts: loadouts.seats(frame.seats), automated: frame.automated });
        return;
      case "cardLoadouts": {
        const next = loadouts.cards(frame.cards);
        if (next !== snapshot.loadouts) patch({ loadouts: next });
        return;
      }
      case "spectatorEmote":
        spectatorSeq += 1;
        patch({ spectatorEmote: { watcher: frame.watcher, emote: frame.emote, seq: spectatorSeq } });
        return;
      case "spectatorHand":
        // R2990001: a watch socket's alone (together/WatchRoute.tsx reads it); a seat is dealt none.
        return;
      case "rematch": {
        const { youOffered, opponentOffer, opponentHere, matchId, mode } = frame;
        patch({ rematch: { youOffered, opponentOffer, opponentHere, matchId, mode } });
        return;
      }
      case "series":
        patch({ series: frame.series });
        return;
    }
  }

  function open(): void {
    if (stopped || socket !== null) return;

    const handshake = token;
    let created: SocketLike;
    try {
      created = factory(socketUrlFor(base, options.matchId), socketProtocols(handshake));
    } catch (cause) {
      patch({
        connection: "reconnecting",
        error: messageOf(cause),
        errorCode: "transport",
      });
      backoff.schedule();
      return;
    }
    socket = created;
    asking = null;
    // R1115000: a refusal is its handshake's; a socket opened since (Reconnect) is answered afresh.
    refusedToken = null;
    awaitingFirstView = true;
    wakeProbe.hear();
    if (snapshot.connection !== "reconnecting") patch({ connection: "connecting" });

    created.onopen = () => {
      if (socket !== created) return;
      wakeProbe.hear();
      patch({ connection: "open" });
      // §9.5: `hello` requests a fresh full view.
      try {
        created.send(JSON.stringify({ type: "hello", token, matchId: options.matchId }));
      } catch {
        // The peer went away between `onopen` and here; `onclose` is about to run.
      }
    };

    created.onmessage = (event) => {
      if (socket !== created) return;
      wakeProbe.hear();
      wakeProbe.cancel();
      if (typeof event.data !== "string") return; // Text frames only (`socketFromWs`).
      const frame = parseServerFrame(event.data);
      if (frame !== null) handleFrame(frame);
    };

    created.onerror = () => {
    };

    created.onclose = (event) => {
      if (socket !== created) return;
      socket = null;
      wakeProbe.cancel();
      const full = socketsFull(event.code);
      if (full !== snapshot.full) patch({ full });
      // R738, R2739001: clear an aim and a hovered option from before the drop. R3213000: and the
      // post-game frames, which only an open socket keeps up to date.
      if (snapshot.aim !== null || snapshot.choiceHover !== null || snapshot.rematch !== null || snapshot.series !== null) {
        patch({ aim: null, choiceHover: null, rematch: null, series: null });
      }
      // R6914000: a close that ends the connection for good leaves no action pending to report.
      if (stopped) {
        pending.unanswered = null;
        patch({ connection: "closed" });
        return;
      }
      // R679: a voided match is gone. R3694000: so is a finished one past its rematch window, whose
      // last view stays up; neither is reconnected to.
      if (event.code === VOIDED_CLOSE_CODE || event.code === MATCH_OVER_CLOSE_CODE) {
        pending.unanswered = null;
        patch({ connection: "closed" });
        return;
      }
      // R3767000: another tab or device holds the seat now; reconnecting would take it back, and the two
      // would take it from each other for as long as both stayed open.
      if (event.code === SEAT_TAKEN_CLOSE_CODE) {
        pending.unanswered = null;
        patch({ connection: "elsewhere" });
        return;
      }
      if (REFUSAL_CLOSE_CODES.includes(event.code)) {
        // R1115000: a 4401 refuses this handshake's token, not the match. A token renewed before
        // the close arrived opens one more socket now; one `setToken` brings later opens it then.
        // R6914000: a refused handshake forgets the pending action, whichever token opens next.
        pending.unanswered = null;
        if (event.code === UNAUTHORIZED_CLOSE_CODE && token !== handshake) {
          open();
          return;
        }
        refusedToken = event.code === UNAUTHORIZED_CLOSE_CODE ? handshake : null;
        const refused = (): void => {
          patch({
            connection: "refused",
            error: event.reason.length > 0 ? event.reason : SOCKET_REFUSED_ERROR,
            errorCode: "forbidden",
          });
        };
        if (event.code === UNAUTHORIZED_CLOSE_CODE || !retryJoin(refused)) refused();
        return;
      }
      // R6914000: a drop with an action unanswered says it may not have gone through.
      patch({ connection: "reconnecting", ...unconfirmedPatch(pending) });
      backoff.schedule();
    };
  }

  /**
   * R9575000: a match refused before its first view may still be starting, so while the account names it the
   * socket is opened again after the backoff; `refused` runs once it does not. A read that fails says nothing
   * either way, so it costs a retry. Answers false when there is nothing to ask or no retry left.
   */
  function retryJoin(refused: () => void): boolean {
    if (options.accountNames === undefined || snapshot.view !== null || joinRetries <= 0) return false;
    joinRetries -= 1;
    const ask = {};
    asking = ask;
    patch({ connection: "connecting", error: null, errorCode: null });
    const settle = (named: boolean): void => {
      if (asking !== ask) return;
      asking = null;
      if (named) backoff.schedule();
      else refused();
    };
    options.accountNames(token).then(settle, () => {
      settle(true);
    });
    return true;
  }

  /** R1441: lets go of `live` and opens its successor, which sends `hello` as any new socket does. */
  function replace(live: SocketLike): void {
    socket = null;
    letGo(live, "replaced", () => {
      wakeProbe.cancel();
      patch({
        connection: "reconnecting",
        ...unconfirmedPatch(pending),
        ...(snapshot.aim === null ? {} : { aim: null }),
        ...(snapshot.choiceHover === null ? {} : { choiceHover: null }),
        ...(snapshot.rematch === null ? {} : { rematch: null }),
        ...(snapshot.series === null ? {} : { series: null }),
      });
      open();
    });
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    snapshot: () => snapshot,
    connect: () => {
      stopped = false;
      // A backoff still waiting is cut short: the socket opens now (the match bar's Reconnect now).
      backoff.cancel();
      wakeProbe.listen();
      open();
    },
    send: (body) => {
      const live = socket;
      if (live === null || live.readyState !== OPEN) {
        // R6914000: a move still unanswered, or the warning a drop made of one, outlives a tap made while
        // down: the first move may have landed, and the warning stays until an answer or a live send.
        if (pending.unanswered !== null || snapshot.error === ACTION_UNCONFIRMED_ERROR) return;
        // R9862000: a settled refusal or a taken seat keeps its own wording; a tap there writes nothing.
        if (shouldKeepSettledError(snapshot.connection, snapshot.error, snapshot.errorCode)) return;
        // Do not replay an intent formed against an older view.
        patch({ error: NOT_CONNECTED_ERROR, errorCode: "offline" });
        return;
      }
      const nonce = nextNonce();
      const frame = JSON.stringify({ type: "action", action: { ...body, nonce } });
      pending.unanswered = null;
      patch({ error: null, errorCode: null });
      try {
        live.send(frame);
        // R6914000: remembered until an ack or an error frame answers it.
        pending.unanswered = nonce;
        wakeProbe.expectAnswer();
      } catch {
        patch({ error: ACTION_UNCONFIRMED_ERROR, errorCode: "transport" });
      }
    },
    sendEmote: (emote) => {
      const live = socket;
      // R643: a dead socket drops cosmetic emotes.
      if (live === null || live.readyState !== OPEN) return;
      try {
        live.send(JSON.stringify({ type: "emote", emote }));
      } catch {
        // Gone between the check and the send; `onclose` reports the connection, not the emote.
      }
    },
    sendAim: (aim) => {
      const live = socket;
      // R738: a dead socket drops cosmetic aim updates.
      if (live === null || live.readyState !== OPEN) return;
      try {
        live.send(JSON.stringify({ type: "aim", aim }));
      } catch {
        // Gone between the check and the send; `onclose` reports the connection.
      }
    },
    sendChoiceHover: (index) => {
      const live = socket;
      // R2739001: cosmetic, as an aim is: a dead socket drops it.
      if (live === null || live.readyState !== OPEN) return;
      try {
        live.send(JSON.stringify({ type: "choiceHover", index }));
      } catch {
        // Gone between the check and the send; `onclose` reports the connection.
      }
    },
    close: () => {
      stopped = true;
      // R6914000: a deliberate close leaves no action pending to report on a later connection.
      pending.unanswered = null;
      asking = null;
      backoff.cancel();
      wakeProbe.dispose();
      const live = socket;
      socket = null;
      if (live !== null) letGo(live, "leaving the match");
      patch({ connection: "closed", rematch: null, series: null });
    },
    url: () => socketUrlFor(base, options.matchId),
    setToken: (next) => {
      token = next;
      if (refusedToken === null || next === refusedToken) return;
      refusedToken = null;
      open();
    },
  };
}

// What waits on the viewer (#1792)

/**
 * #1792: whether the game waits on the viewer, for the tab's title. While a prompt is open, only when
 * it is the viewer's, the mulligan's included (R265, R266: a seat that has answered sees the other
 * seat's as `forYou: false`); otherwise on `yourTurn`, the viewer's own turn unless the caller says
 * what its turn is (the co-op round, §13.3).
 */
export function awaitsYou(view: PlayerView, yourTurn: boolean = view.active === view.viewer): boolean {
  if (view.result !== null) return false;
  if (view.pending !== null) return view.pending.forYou;
  return yourTurn;
}

// The dev handle (BUILD M5-T3, consumed by e2e/support/commands.ts)

/**
 * Networked `window.__jackioh` is a PlayerView-derived shim, never GameState: §9.1 hides its state.
 * `e2e/support/types.ts` cites its `seat`; the empty seed protects §9.3 reconstruction, and log/decks stay absent (ASSUMPTION A2).
 */
export type ViewDerivedState = {
  seed: string;
  turn: number;
  active: PlayerId;
  phase: PlayerView["phase"];
  result: PlayerView["result"];
  pending: { choiceId?: string; kind?: PromptKind; player?: PlayerId } | null;
  players: Record<PlayerId, unknown>;
};

export function viewDerivedState(view: PlayerView): ViewDerivedState {
  const players: Record<PlayerId, unknown> = { p1: null, p2: null };
  players[view.you.player] = view.you;
  players[view.opponent.player] = view.opponent;

  const pending =
    view.pending === null
      ? null
      : view.pending.forYou
        ? { choiceId: view.pending.choiceId, kind: view.pending.kind, player: view.viewer }
        : { player: view.pending.pendingFor };

  return {
    seed: "",
    turn: view.turn,
    active: view.active,
    phase: view.phase,
    result: view.result,
    pending,
    players,
  };
}

export type NetDevHandle = {
  readonly state: ViewDerivedState | null;
  readonly seed: string;
  readonly seat: PlayerId | null;
  dispatch: (action: ActionBody & { playerId?: PlayerId }) => void;
};

type DevWindow = { __jackioh?: unknown };

/** Publish outside production; teardown avoids clobbering the hotseat handle. */
export function installDevHandle(handle: NetDevHandle): () => void {
  if (!DEV_ONLY || typeof window === "undefined") return () => {};
  const host = window as unknown as DevWindow;
  host.__jackioh = handle;
  return () => {
    if (host.__jackioh === handle) delete host.__jackioh;
  };
}

// The hook

export type UseMatchOptions = {
  matchId: string;
  token: string;
  baseUrl?: string;
  socketFactory?: SocketFactory;
  timers?: Timers;
  monotonic?: () => number;
};

export type UseMatchResult = MatchSnapshot & {
  send: (body: ActionBody) => void;
  /** R643: send one emote; the local board shows it at once and the server relays it on. */
  sendEmote: (emote: EmoteId) => void;
  /** R738: send this seat's aim (null: the aim ended); the server relays it to the opponent. */
  sendAim: (aim: Aim | null) => void;
  /** R2739001: send the option of this seat's card picker under its pointer (null: none); relayed to the opponent. */
  sendChoiceHover: (index: number | null) => void;
  connect: () => void;
  /** The handshake URL, for the diagnostic line on the match route. */
  url: string;
};

/** One socket per match; snapshots use `useSyncExternalStore`. R194 tokens apply on the next handshake. */
export function useMatch(options: UseMatchOptions): UseMatchResult {
  const { matchId, token, baseUrl, socketFactory, timers, monotonic } = options;
  // Later tokens reach the client through `setToken`.
  const [firstToken] = useState(token);

  const client = useMemo(
    () =>
      createMatchClient({
        matchId,
        token: firstToken,
        ...(baseUrl === undefined ? {} : { baseUrl }),
        ...(socketFactory === undefined ? {} : { socketFactory }),
        ...(timers === undefined ? {} : { timers }),
        ...(monotonic === undefined ? {} : { monotonic }),
        accountNames: async (asked) => (await getMe(asked)).currentMatchId === matchId,
      }),
    [matchId, firstToken, baseUrl, socketFactory, timers, monotonic],
  );

  // This runs before connect, so a new match uses the current token.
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

  return {
    ...snapshot,
    send: client.send,
    sendEmote: client.sendEmote,
    sendAim: client.sendAim,
    sendChoiceHover: client.sendChoiceHover,
    connect: client.connect,
    url: client.url(),
  };
}
